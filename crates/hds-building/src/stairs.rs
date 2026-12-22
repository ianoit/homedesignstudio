//! Stair layout: derives risers, treads, step shapes and the stairwell
//! opening from a parametric [`Stair`] and the floor-to-floor height.
use hds_core::{Document, LevelId, Stair, StairShape, TurnSide};
use hds_geometry::DVec2;
use serde::{Deserialize, Serialize};

/// Maximum comfortable riser height (m).
pub const MAX_RISER: f64 = 0.18;
/// Minimum comfortable tread depth (m).
pub const MIN_TREAD: f64 = 0.25;
/// Recommended tread depth used for suggestions (m).
pub const GOOD_TREAD: f64 = 0.28;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    pub poly: Vec<DVec2>,
    /// Top of this step above the stair's floor level.
    pub top: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
    pub outline: Vec<DVec2>,
    /// Arrow from the first step towards the top, for plan symbols.
    pub path: Vec<DVec2>,
    pub warnings: Vec<String>,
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
    let rect = |x0: f64, x1: f64, y0: f64, y1: f64| vec![at(x0, y0), at(x1, y0), at(x1, y1), at(x0, y1)];
    let hw = s.width * 0.5;
    let mut steps = Vec::new();
    let mut warnings = Vec::new();
    let (tread, second, outline, path);
    match s.shape {
        StairShape::Straight => {
            let k = n - 1;
            let t = s.run / k as f64;
            for i in 0..k {
                steps.push(Step { poly: rect(i as f64 * t, (i + 1) as f64 * t, -hw, hw), top: (i + 1) as f64 * r });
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
            let k1 = ((total as f64 * s.run / (s.run + s.second_run)).round() as usize).clamp(1, total - 1);
            let k2 = total - k1;
            let t1 = s.run / k1 as f64;
            let t2 = s.second_run / k2 as f64;
            for i in 0..k1 {
                steps.push(Step { poly: rect(i as f64 * t1, (i + 1) as f64 * t1, -hw, hw), top: (i + 1) as f64 * r });
            }
            steps.push(Step { poly: rect(s.run, s.run + s.width, -hw, hw), top: (k1 + 1) as f64 * r });
            for j in 0..k2 {
                let y0 = hw + j as f64 * t2;
                steps.push(Step { poly: rect(s.run, s.run + s.width, y0, y0 + t2), top: (k1 + 2 + j) as f64 * r });
            }
            tread = t1;
            second = Some(t2);
            outline = vec![
                at(0.0, -hw), at(s.run + s.width, -hw), at(s.run + s.width, hw + s.second_run),
                at(s.run, hw + s.second_run), at(s.run, hw), at(0.0, hw),
            ];
            path = vec![at(0.0, 0.0), at(s.run + hw, 0.0), at(s.run + hw, hw + s.second_run)];
            if t1.min(t2) < MIN_TREAD - 1e-9 {
                warnings.push(format!(
                    "Steps are shallow ({:.0} cm). Make the flights longer: about {:.2} m in total.",
                    t1.min(t2) * 100.0, (k1 + k2) as f64 * GOOD_TREAD
                ));
            }
        }
    }
    if top_level.is_none() {
        warnings.push("This is the top floor, so the stair has no floor to reach. Add a floor above it.".into());
    }
    StairInfo {
        id: s.id, level: s.level, top_level, rise, risers: n, riser_height: r,
        tread_depth: tread, second_tread_depth: second, steps, outline, path, warnings,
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
        execute(&mut d, Command::AddLevel { name: None, copy_from: None }).unwrap();
        (d, l)
    }

    #[test]
    fn straight_stair_risers_follow_floor_to_floor_height() {
        let (mut d, l) = doc_two_levels();
        execute(&mut d, Command::AddStair { level: l, position: DVec2::ZERO, direction: 0.0, run: 4.5, width: None }).unwrap();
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
    fn short_stair_warns() {
        let (mut d, l) = doc_two_levels();
        execute(&mut d, Command::AddStair { level: l, position: DVec2::ZERO, direction: 90.0, run: 2.0, width: None }).unwrap();
        let info = layout(&d, d.stairs.values().next().unwrap());
        assert_eq!(info.warnings.len(), 1);
    }

    #[test]
    fn l_shape_has_landing_and_all_risers() {
        let (mut d, l) = doc_two_levels();
        execute(&mut d, Command::AddStair { level: l, position: DVec2::ZERO, direction: 0.0, run: 2.5, width: None }).unwrap();
        let id = *d.stairs.keys().next().unwrap();
        execute(&mut d, Command::UpdateStair { id, patch: hds_core::commands::StairPatch { shape: Some(StairShape::LShape), second_run: Some(2.0), ..Default::default() } }).unwrap();
        let info = layout(&d, &d.stairs[&id]);
        assert_eq!(info.steps.len(), info.risers - 1);
        assert_eq!(info.outline.len(), 6);
        // Heights strictly increase by one riser per step.
        for (i, s) in info.steps.iter().enumerate() {
            assert!((s.top - (i + 1) as f64 * info.riser_height).abs() < 1e-9);
        }
    }
}
