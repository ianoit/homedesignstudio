//! Stair layout: derives risers, treads, step shapes and the stairwell
//! opening from a parametric [`Stair`] and the floor-to-floor height.
use hds_core::{Document, LevelId, Stair, StairShape, TurnSide};
use hds_geometry::{DVec2, DVec3};
use serde::{Deserialize, Serialize};

/// Maximum comfortable riser height (m).
pub const MAX_RISER: f64 = 0.18;
/// Minimum comfortable tread depth (m).
pub const MIN_TREAD: f64 = 0.25;
/// Recommended tread depth used for suggestions (m).
pub const GOOD_TREAD: f64 = 0.28;
/// Handrail height above the step nosing line (m).
pub const RAIL_HEIGHT: f64 = 0.9;
/// Maximum spacing between railing posts (m).
const POST_SPACING: f64 = 1.2;
/// Inset of the railing from the stair edge (m).
const RAIL_INSET: f64 = 0.04;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    #[ts(as = "Vec<[f64; 2]>")]
    pub poly: Vec<DVec2>,
    /// Top of this step above the stair's floor level.
    pub top: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct StairInfo {
    pub id: hds_core::StairId,
    pub level: LevelId,
    /// Floor the stair arrives at (None on the top floor).
    pub top_level: Option<LevelId>,
    pub rise: f64,
    pub risers: usize,
    pub riser_height: f64,
    /// Tread depth of the first flight (and second, for L-shapes).
    pub tread_depth: f64,
    pub second_tread_depth: Option<f64>,
    pub steps: Vec<Step>,
    /// Plan outline of the whole stair (used for the stairwell opening).
    #[ts(as = "Vec<[f64; 2]>")]
    pub outline: Vec<DVec2>,
    /// Arrow from the first step towards the top, for plan symbols.
    #[ts(as = "Vec<[f64; 2]>")]
    pub path: Vec<DVec2>,
    pub warnings: Vec<String>,
    /// Railing bars (handrails and posts) as 3D segments; heights are
    /// relative to the stair's floor level.
    #[ts(as = "Vec<([f64; 3], [f64; 3])>")]
    pub rails: Vec<(DVec3, DVec3)>,
}

/// One straight run of handrail in stair-local coordinates: plan points
/// `a`→`b` with the nosing-line height at each end, and the step top
/// function used to stand posts on the steps.
struct RailRun {
    a: DVec2,
    b: DVec2,
    ha: f64,
    hb: f64,
}

fn rail_bars(runs: &[RailRun], step_top: &dyn Fn(DVec2) -> f64) -> Vec<(DVec3, DVec3)> {
    let mut bars = Vec::new();
    for r in runs {
        let len = r.a.distance(r.b);
        if len < 1e-6 {
            continue;
        }
        let p3 = |p: DVec2, h: f64| DVec3::new(p.x, h, p.y);
        bars.push((p3(r.a, r.ha + RAIL_HEIGHT), p3(r.b, r.hb + RAIL_HEIGHT)));
        let posts = (len / POST_SPACING).ceil().max(1.0) as usize;
        for i in 0..=posts {
            let t = i as f64 / posts as f64;
            // Keep posts slightly inside the run so they stand on a step.
            let t = t.clamp(0.03, 0.97);
            let p = r.a + (r.b - r.a) * t;
            let rail_h = r.ha + (r.hb - r.ha) * t + RAIL_HEIGHT;
            bars.push((p3(p, step_top(p)), p3(p, rail_h)));
        }
    }
    bars
}

pub fn stair_rise(doc: &Document, s: &Stair) -> (f64, Option<LevelId>) {
    let idx = doc.levels.iter().position(|l| l.id == s.level);
    match idx {
        Some(i) if i + 1 < doc.levels.len() => {
            let (a, b) = (&doc.levels[i], &doc.levels[i + 1]);
            (b.elevation - a.elevation, Some(b.id))
        }
        Some(i) => (doc.levels[i].height, None),
        None => (3.0, None),
    }
}

pub fn layout(doc: &Document, s: &Stair) -> StairInfo {
    let (rise, top_level) = stair_rise(doc, s);
    let rise = rise.max(0.3);
    let min_risers = if s.shape == StairShape::LShape { 4 } else { 2 };
    let n = ((rise / MAX_RISER) - 1e-9).ceil().max(min_risers as f64) as usize;
    let r = rise / n as f64;
    let a = s.direction.to_radians();
    let d = DVec2::new(a.cos(), a.sin());
    let perp = DVec2::new(-d.y, d.x);
    // "Left" as seen on screen (y down) is the negative math perpendicular.
    let side = match s.turn {
        TurnSide::Left => -perp,
        TurnSide::Right => perp,
    };
    let at = |x: f64, y: f64| s.position + d * x + side * y;
    let rect =
        |x0: f64, x1: f64, y0: f64, y1: f64| vec![at(x0, y0), at(x1, y0), at(x1, y1), at(x0, y1)];
    let hw = s.width * 0.5;
    let mut steps = Vec::new();
    let mut warnings = Vec::new();
    let (tread, second, outline, path);
    match s.shape {
        StairShape::Straight => {
            let k = n - 1;
            let t = s.run / k as f64;
            for i in 0..k {
                steps.push(Step {
                    poly: rect(i as f64 * t, (i + 1) as f64 * t, -hw, hw),
                    top: (i + 1) as f64 * r,
                });
            }
            tread = t;
            second = None;
            outline = rect(0.0, s.run, -hw, hw);
            path = vec![at(0.0, 0.0), at(s.run, 0.0)];
            if t < MIN_TREAD - 1e-9 {
                warnings.push(format!(
                    "Steps are shallow ({:.0} cm). Make the stair about {:.2} m long for comfortable {:.0} cm treads.",
                    t * 100.0, k as f64 * GOOD_TREAD, GOOD_TREAD * 100.0
                ));
            }
        }
        StairShape::LShape => {
            // k1 steps, landing (one riser), k2 steps, final riser onto the floor.
            let total = n - 2;
            let k1 = ((total as f64 * s.run / (s.run + s.second_run)).round() as usize)
                .clamp(1, total - 1);
            let k2 = total - k1;
            let t1 = s.run / k1 as f64;
            let t2 = s.second_run / k2 as f64;
            for i in 0..k1 {
                steps.push(Step {
                    poly: rect(i as f64 * t1, (i + 1) as f64 * t1, -hw, hw),
                    top: (i + 1) as f64 * r,
                });
            }
            steps.push(Step {
                poly: rect(s.run, s.run + s.width, -hw, hw),
                top: (k1 + 1) as f64 * r,
            });
            for j in 0..k2 {
                let y0 = hw + j as f64 * t2;
                steps.push(Step {
                    poly: rect(s.run, s.run + s.width, y0, y0 + t2),
                    top: (k1 + 2 + j) as f64 * r,
                });
            }
            tread = t1;
            second = Some(t2);
            outline = vec![
                at(0.0, -hw),
                at(s.run + s.width, -hw),
                at(s.run + s.width, hw + s.second_run),
                at(s.run, hw + s.second_run),
                at(s.run, hw),
                at(0.0, hw),
            ];
            path = vec![
                at(0.0, 0.0),
                at(s.run + hw, 0.0),
                at(s.run + hw, hw + s.second_run),
            ];
            if t1.min(t2) < MIN_TREAD - 1e-9 {
                warnings.push(format!(
                    "Steps are shallow ({:.0} cm). Make the flights longer: about {:.2} m in total.",
                    t1.min(t2) * 100.0, (k1 + k2) as f64 * GOOD_TREAD
                ));
            }
        }
    }
    let rails = if s.railing {
        let ri = hw - RAIL_INSET;
        let runs: Vec<RailRun> = match s.shape {
            StairShape::Straight => {
                let t = tread;
                // Nosing line: (x, R + x * R / T).
                let h = |x: f64| r + x * r / t;
                [-ri, ri]
                    .iter()
                    .map(|&y| RailRun {
                        a: at(0.0, y),
                        b: at(s.run, y),
                        ha: h(0.0),
                        hb: h(s.run),
                    })
                    .collect()
            }
            StairShape::LShape => {
                let t1 = tread;
                let t2 = second.unwrap_or(tread);
                // The landing is the step that starts at the end of the first flight.
                let landing = steps
                    .iter()
                    .find(|st| st.poly[0].distance(at(s.run, -hw)) < 1e-9)
                    .map(|st| st.top)
                    .expect("L-shaped layout always has a landing");
                let h1 = |x: f64| r + x * r / t1;
                let h2 = |y: f64| landing + r + (y - hw) * r / t2;
                let (x0, x1, y_end) = (s.run, s.run + s.width, hw + s.second_run);
                vec![
                    // Inner side.
                    RailRun {
                        a: at(0.0, ri),
                        b: at(x0 + RAIL_INSET, ri),
                        ha: h1(0.0),
                        hb: landing,
                    },
                    RailRun {
                        a: at(x0 + RAIL_INSET, ri),
                        b: at(x0 + RAIL_INSET, y_end),
                        ha: landing,
                        hb: h2(y_end),
                    },
                    // Outer side, around the landing.
                    RailRun {
                        a: at(0.0, -ri),
                        b: at(x0, -ri),
                        ha: h1(0.0),
                        hb: landing,
                    },
                    RailRun {
                        a: at(x0, -ri),
                        b: at(x1 - RAIL_INSET, -ri),
                        ha: landing,
                        hb: landing,
                    },
                    RailRun {
                        a: at(x1 - RAIL_INSET, -ri),
                        b: at(x1 - RAIL_INSET, hw),
                        ha: landing,
                        hb: landing,
                    },
                    RailRun {
                        a: at(x1 - RAIL_INSET, hw),
                        b: at(x1 - RAIL_INSET, y_end),
                        ha: landing,
                        hb: h2(y_end),
                    },
                ]
            }
        };
        let top_at = |p: DVec2| {
            steps
                .iter()
                .filter(|st| hds_geometry::polygon::contains_point(&st.poly, p))
                .map(|st| st.top)
                .fold(0.0, f64::max)
        };
        rail_bars(&runs, &top_at)
    } else {
        Vec::new()
    };
    if top_level.is_none() {
        warnings.push(
            "This is the top floor, so the stair has no floor to reach. Add a floor above it."
                .into(),
        );
    }
    StairInfo {
        id: s.id,
        level: s.level,
        top_level,
        rise,
        risers: n,
        riser_height: r,
        tread_depth: tread,
        second_tread_depth: second,
        steps,
        outline,
        path,
        warnings,
        rails,
    }
}

pub fn all_stairs(doc: &Document) -> Vec<StairInfo> {
    doc.stairs.values().map(|s| layout(doc, s)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use hds_core::{execute, Command, DVec2};

    fn doc_two_levels() -> (Document, LevelId) {
        let mut d = Document::new("t");
        let l = d.levels[0].id;
        execute(
            &mut d,
            Command::AddLevel {
                name: None,
                copy_from: None,
            },
        )
        .unwrap();
        (d, l)
    }

    #[test]
    fn straight_stair_risers_follow_floor_to_floor_height() {
        let (mut d, l) = doc_two_levels();
        execute(
            &mut d,
            Command::AddStair {
                level: l,
                position: DVec2::ZERO,
                direction: 0.0,
                run: 4.5,
                width: None,
            },
        )
        .unwrap();
        let info = layout(&d, d.stairs.values().next().unwrap());
        // 3.0 + 0.12 slab = 3.12 m -> 18 risers of 17.3 cm, 17 treads of 26.5 cm.
        assert!((info.rise - 3.12).abs() < 1e-9);
        assert_eq!(info.risers, 18);
        assert!(info.riser_height <= MAX_RISER);
        assert_eq!(info.steps.len(), 17);
        assert!((info.tread_depth - 4.5 / 17.0).abs() < 1e-9);
        assert!(info.warnings.is_empty(), "{:?}", info.warnings);
        assert!((info.steps.last().unwrap().top - (info.rise - info.riser_height)).abs() < 1e-9);
    }

    #[test]
    fn railing_is_90cm_above_nosing_and_optional() {
        let (mut d, l) = doc_two_levels();
        execute(
            &mut d,
            Command::AddStair {
                level: l,
                position: DVec2::ZERO,
                direction: 0.0,
                run: 4.5,
                width: None,
            },
        )
        .unwrap();
        let id = *d.stairs.keys().next().unwrap();
        let info = layout(&d, &d.stairs[&id]);
        assert!(!info.rails.is_empty());
        // The first bar is the left handrail: starts at first riser + 0.9 m.
        let (a, b) = info.rails[0];
        assert!((a.y - (info.riser_height + RAIL_HEIGHT)).abs() < 1e-9);
        assert!((b.y - (info.rise + RAIL_HEIGHT)).abs() < 1e-9);
        execute(
            &mut d,
            Command::UpdateStair {
                id,
                patch: hds_core::commands::StairPatch {
                    railing: Some(false),
                    ..Default::default()
                },
            },
        )
        .unwrap();
        assert!(layout(&d, &d.stairs[&id]).rails.is_empty());
    }

    #[test]
    fn short_stair_warns() {
        let (mut d, l) = doc_two_levels();
        execute(
            &mut d,
            Command::AddStair {
                level: l,
                position: DVec2::ZERO,
                direction: 90.0,
                run: 2.0,
                width: None,
            },
        )
        .unwrap();
        let info = layout(&d, d.stairs.values().next().unwrap());
        assert_eq!(info.warnings.len(), 1);
    }

    #[test]
    fn l_shape_has_landing_and_all_risers() {
        let (mut d, l) = doc_two_levels();
        execute(
            &mut d,
            Command::AddStair {
                level: l,
                position: DVec2::ZERO,
                direction: 0.0,
                run: 2.5,
                width: None,
            },
        )
        .unwrap();
        let id = *d.stairs.keys().next().unwrap();
        execute(
            &mut d,
            Command::UpdateStair {
                id,
                patch: hds_core::commands::StairPatch {
                    shape: Some(StairShape::LShape),
                    second_run: Some(2.0),
                    ..Default::default()
                },
            },
        )
        .unwrap();
        let info = layout(&d, &d.stairs[&id]);
        assert_eq!(info.steps.len(), info.risers - 1);
        assert_eq!(info.outline.len(), 6);
        // Landing rail sits 0.9 m above the landing.
        let flat: Vec<_> = info
            .rails
            .iter()
            .filter(|(a, b)| {
                (a.y - b.y).abs() < 1e-9 && (a.x - b.x).abs() + (a.z - b.z).abs() > 0.5
            })
            .collect();
        assert_eq!(flat.len(), 2, "two level rails around the landing");
        // Heights strictly increase by one riser per step.
        for (i, s) in info.steps.iter().enumerate() {
            assert!((s.top - (i + 1) as f64 * info.riser_height).abs() < 1e-9);
        }
    }
}
