//! Floor plan drawing of one level, built from the same derived data the
//! editor shows (rooms, stairs, plan symbols, roofs) plus exact wall
//! outlines: mitred footprints with the openings cut out, outlined as one
//! union so joints between walls draw no lines.
use std::f64::consts::PI;

use glam::DVec2;
use hds_building::scene::{column_outline, rect_outline};
use hds_building::{PlanItemKind, Snapshot};
use hds_core::{AnnotationKind, BalconyKind, LengthUnit, LevelId, OpeningKind, RoomKind, WallKind};
use hds_geometry::polygon::{contains_point, subtract_convex};
use hds_geometry::wall::{compute_footprints, WallSeg};
use serde::{Deserialize, Serialize};

use crate::drawing::{Drawing, HAlign, Layer, Pen, Rgb, Shape, VAlign};
use crate::union::union_outline;

/// What a plan drawing shows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase", default)]
pub struct PlanOptions {
    pub furniture: bool,
    pub room_names: bool,
    pub room_areas: bool,
    /// Wall lengths and overall dimensions.
    pub dimensions: bool,
    /// Texts and dimensions drawn by the user.
    pub annotations: bool,
    /// Roof outlines (dashed) on the floor they sit on.
    pub roofs: bool,
    /// Fences, canopies and pergolas.
    pub site: bool,
    /// Room colours and coloured symbols (off: black and white).
    pub colour: bool,
}

impl Default for PlanOptions {
    fn default() -> Self {
        PlanOptions {
            furniture: true,
            room_names: true,
            room_areas: true,
            dimensions: true,
            annotations: true,
            roofs: true,
            site: true,
            colour: true,
        }
    }
}

struct Palette {
    ink: Rgb,
    wall_ext: Rgb,
    wall_int: Rgb,
    symbol: Rgb,
    dim: Rgb,
    roof: Rgb,
    site: Rgb,
    text: Rgb,
    muted: Rgb,
    colour: bool,
}

impl Palette {
    fn new(colour: bool) -> Self {
        if colour {
            Palette {
                ink: Rgb(0x1f, 0x1d, 0x1a),
                wall_ext: Rgb(0x3b, 0x38, 0x33),
                wall_int: Rgb(0x6e, 0x69, 0x61),
                symbol: Rgb(0x3b, 0x38, 0x33),
                dim: Rgb(0x8a, 0x6d, 0x3b),
                roof: Rgb(0xb4, 0x55, 0x2f),
                site: Rgb(0x8a, 0x6a, 0x45),
                text: Rgb(0x23, 0x21, 0x1e),
                muted: Rgb(0x6b, 0x66, 0x5e),
                colour,
            }
        } else {
            Palette {
                ink: Rgb::BLACK,
                wall_ext: Rgb(0x1a, 0x1a, 0x1a),
                wall_int: Rgb(0x60, 0x60, 0x60),
                symbol: Rgb::BLACK,
                dim: Rgb::BLACK,
                roof: Rgb::BLACK,
                site: Rgb::BLACK,
                text: Rgb::BLACK,
                muted: Rgb(0x40, 0x40, 0x40),
                colour,
            }
        }
    }
    fn room(&self, kind: RoomKind) -> Option<Rgb> {
        if !self.colour {
            return None;
        }
        Some(match kind {
            RoomKind::Generic => Rgb(0xef, 0xe9, 0xdf),
            RoomKind::LivingRoom => Rgb(0xf3, 0xe6, 0xcf),
            RoomKind::Bedroom => Rgb(0xe3, 0xe9, 0xf3),
            RoomKind::Bathroom => Rgb(0xdc, 0xef, 0xee),
            RoomKind::Kitchen => Rgb(0xf4, 0xe1, 0xd6),
            RoomKind::DiningRoom => Rgb(0xf1, 0xe8, 0xd3),
            RoomKind::Garage => Rgb(0xe6, 0xe6, 0xe6),
            RoomKind::Laundry => Rgb(0xe0, 0xec, 0xf0),
            RoomKind::Office => Rgb(0xe9, 0xe4, 0xf1),
            RoomKind::Storage => Rgb(0xeb, 0xe7, 0xe1),
            RoomKind::Balcony => Rgb(0xe4, 0xef, 0xdc),
        })
    }
}

/// Length as the editor shows it ("3.5 m", "350 cm", "3500 mm").
pub fn format_length(m: f64, unit: LengthUnit) -> String {
    let (f, suffix, decimals) = match unit {
        LengthUnit::Millimeters => (1000.0, "mm", 0),
        LengthUnit::Centimeters => (100.0, "cm", 1),
        LengthUnit::Meters => (1.0, "m", 2),
    };
    let s = format!("{:.*}", decimals, m * f);
    let s = if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        s
    };
    let s = if s == "-0" { "0".to_string() } else { s };
    format!("{s} {suffix}")
}

pub fn format_area(m2: f64) -> String {
    format!("{m2:.2} m²")
}

/// Visual angle (degrees, counter-clockwise on the page) of a plan
/// direction, turned so the text never reads upside down.
fn readable_angle(d: DVec2) -> f64 {
    let mut a = (-d.y).atan2(d.x).to_degrees();
    if a > 90.0 {
        a -= 180.0;
    }
    if a <= -90.0 {
        a += 180.0;
    }
    a
}

fn perp(d: DVec2) -> DVec2 {
    DVec2::new(-d.y, d.x)
}

/// Mitred wall footprints of a level minus their openings, as convex pieces,
/// with the wall kind of each piece.
pub fn wall_pieces(snap: &Snapshot, level: LevelId) -> Vec<(WallKind, Vec<DVec2>)> {
    let doc = &snap.document;
    let walls: Vec<_> = doc.walls_on(level).collect();
    let segs: Vec<WallSeg> = walls
        .iter()
        .map(|w| WallSeg {
            start: w.start,
            end: w.end,
            thickness: w.thickness,
        })
        .collect();
    let fps = compute_footprints(&segs, hds_core::commands::NODE_MERGE_DISTANCE);
    let mut out = Vec::new();
    for (w, fp) in walls.iter().zip(&fps) {
        let mut pieces = vec![fp.polygon().to_vec()];
        let d = w.dir();
        let n = perp(d);
        for o in doc.openings_on_wall(w.id) {
            let c = w.start + d * o.offset;
            let (hw, ht) = (o.width * 0.5, w.thickness);
            let cut = vec![
                c - d * hw - n * ht,
                c + d * hw - n * ht,
                c + d * hw + n * ht,
                c - d * hw + n * ht,
            ];
            pieces = pieces
                .iter()
                .flat_map(|p| subtract_convex(p, &cut))
                .filter(|p| p.len() >= 3 && hds_geometry::polygon::area(p) > 1e-8)
                .collect();
        }
        out.extend(pieces.into_iter().map(|p| (w.kind, p)));
    }
    out
}

/// Build the plan drawing of `level`. `scale` is paper millimetres per
/// metre; it converts paper offsets (label gaps) and model-sized texts.
pub fn plan_drawing(snap: &Snapshot, level: LevelId, o: &PlanOptions, scale: f64) -> Drawing {
    let doc = &snap.document;
    let unit = doc.settings.display_unit;
    let pal = Palette::new(o.colour);
    let mm = |v: f64| v / scale; // paper millimetres → model metres
    let mut dr = Drawing::default();

    // Rooms: fill, then labels at the end (on top of furniture).
    let rooms: Vec<_> = snap.rooms.iter().filter(|r| r.level == level).collect();
    for r in &rooms {
        let mut rings = vec![r.geometry.inner.clone()];
        rings.extend(r.geometry.inner_holes.iter().cloned());
        if let Some(fill) = pal.room(r.kind) {
            dr.area(Layer::Rooms, rings, Some(fill), None);
        }
    }

    // Balconies and terraces (under the walls they adjoin).
    for b in doc.balconies.values().filter(|b| b.level == level) {
        let pts = rect_outline(b.center, b.size, b.rotation);
        let fill = pal.colour.then(|| {
            if b.kind == BalconyKind::Terrace {
                Rgb(0xe8, 0xe2, 0xd6)
            } else {
                Rgb(0xdf, 0xe6, 0xea)
            }
        });
        let pen = if b.railing {
            Pen::solid(pal.symbol, 0.25)
        } else {
            Pen::dashed(pal.symbol, 0.25, 1.5, 0.9)
        };
        dr.area(Layer::Site, vec![pts], fill, Some(pen));
    }

    // Furniture and site items (floor items under walls; overhead items
    // and structures above).
    let items: Vec<_> = snap
        .items
        .iter()
        .filter(|i| i.level == level)
        .filter(|i| match i.kind {
            PlanItemKind::Furniture => o.furniture,
            _ => o.site,
        })
        .collect();
    let draw_item = |dr: &mut Drawing, it: &hds_building::PlanItem| {
        let structure = matches!(it.kind, PlanItemKind::Canopy | PlanItemKind::Pergola);
        let fence = it.kind == PlanItemKind::Fence;
        let color = if structure || fence {
            pal.site
        } else {
            pal.symbol
        };
        let dashed = it.overhead || structure;
        let pen = if dashed {
            Pen::dashed(color, 0.18, 1.2, 0.8)
        } else {
            Pen::solid(color, 0.18)
        };
        let layer = if it.kind == PlanItemKind::Furniture {
            Layer::Furniture
        } else {
            Layer::Site
        };
        let fill = if dashed {
            None
        } else if fence {
            Some(color)
        } else {
            Some(Rgb::WHITE)
        };
        for s in &it.shapes {
            dr.area(layer, vec![s.clone()], fill, Some(pen));
        }
        for (i, l) in it.lines.iter().enumerate() {
            let pen = if fence && i == 0 {
                Pen::solid(color, 0.5)
            } else if fence {
                Pen::solid(color, 0.18)
            } else {
                Pen::dashed(color, 0.13, 0.8, 0.5)
            };
            dr.line(layer, l.clone(), pen);
        }
    };
    for it in items
        .iter()
        .filter(|i| i.kind == PlanItemKind::Furniture && !i.overhead)
    {
        draw_item(&mut dr, it);
    }

    // Walls: poché pieces (a hairline of the same colour hides seams), then
    // the outline of their union.
    let pieces = wall_pieces(snap, level);
    for (kind, p) in &pieces {
        let fill = if *kind == WallKind::Exterior {
            pal.wall_ext
        } else {
            pal.wall_int
        };
        dr.area(
            Layer::Walls,
            vec![p.clone()],
            Some(fill),
            Some(Pen::solid(fill, 0.05)),
        );
    }
    let polys: Vec<Vec<DVec2>> = pieces.iter().map(|(_, p)| p.clone()).collect();
    for l in union_outline(&polys) {
        dr.line(Layer::Walls, l, Pen::solid(pal.ink, 0.35));
    }

    // Door and window symbols.
    for w in doc.walls_on(level) {
        let d = w.dir();
        let n = perp(d);
        let t = w.thickness;
        for op in doc.openings_on_wall(w.id) {
            let c = w.start + d * op.offset;
            let a = c - d * (op.width * 0.5);
            let b = c + d * (op.width * 0.5);
            match op.kind {
                OpeningKind::Door => {
                    let side = if op.flip { -1.0 } else { 1.0 };
                    let hinge = a + n * (side * t * 0.5);
                    let leaf_end = hinge + n * (side * op.width);
                    let close_end = b + n * (side * t * 0.5);
                    dr.line(
                        Layer::Openings,
                        vec![hinge, leaf_end],
                        Pen::solid(pal.symbol, 0.35),
                    );
                    let a0 = (leaf_end - hinge).y.atan2((leaf_end - hinge).x);
                    let mut a1 = (close_end - hinge).y.atan2((close_end - hinge).x);
                    // The swing is the quarter turn between the two.
                    let mut sweep = a1 - a0;
                    while sweep > PI {
                        sweep -= 2.0 * PI;
                    }
                    while sweep <= -PI {
                        sweep += 2.0 * PI;
                    }
                    a1 = a0 + sweep;
                    let (s0, s1) = if sweep >= 0.0 { (a0, a1) } else { (a1, a0) };
                    dr.push(
                        Layer::Openings,
                        Shape::Arc {
                            center: hinge,
                            radius: op.width,
                            a0: s0,
                            a1: s1,
                            pen: Pen::dashed(pal.symbol, 0.18, 1.0, 0.6),
                        },
                    );
                }
                OpeningKind::Window => {
                    for k in [-0.5, 0.5] {
                        dr.line(
                            Layer::Openings,
                            vec![a + n * (t * k), b + n * (t * k)],
                            Pen::solid(pal.symbol, 0.25),
                        );
                    }
                    for k in [-1.0 / 6.0, 1.0 / 6.0] {
                        dr.line(
                            Layer::Openings,
                            vec![a + n * (t * k), b + n * (t * k)],
                            Pen::solid(pal.symbol, 0.18),
                        );
                    }
                }
                OpeningKind::GarageDoor => {
                    let probe = c + n * (t * 0.5 + 0.3);
                    let s = if rooms
                        .iter()
                        .any(|r| contains_point(&r.geometry.inner, probe))
                    {
                        1.0
                    } else {
                        -1.0
                    };
                    dr.line(Layer::Openings, vec![a, b], Pen::solid(pal.symbol, 0.35));
                    let reach = t * 0.5 + 0.6;
                    dr.line(
                        Layer::Openings,
                        vec![
                            a + n * (s * t * 0.5),
                            a + n * (s * reach),
                            b + n * (s * reach),
                            b + n * (s * t * 0.5),
                        ],
                        Pen::dashed(pal.symbol, 0.18, 1.0, 0.6),
                    );
                }
                OpeningKind::Opening => {
                    for k in [-0.5, 0.5] {
                        dr.line(
                            Layer::Openings,
                            vec![a + n * (t * k), b + n * (t * k)],
                            Pen::dashed(pal.symbol, 0.18, 1.0, 0.6),
                        );
                    }
                }
            }
        }
    }

    // Columns.
    for c in doc.columns.values().filter(|c| c.level == level) {
        dr.area(
            Layer::Columns,
            vec![column_outline(c)],
            Some(pal.wall_ext),
            Some(Pen::solid(pal.ink, 0.35)),
        );
    }

    // Stairs starting here, and the stairwells of stairs arriving from below.
    for s in &snap.stairs {
        if s.level == level {
            dr.area(
                Layer::Stairs,
                vec![s.outline.clone()],
                pal.colour.then_some(Rgb::WHITE),
                Some(Pen::solid(pal.symbol, 0.35)),
            );
            for st in &s.steps {
                dr.area(
                    Layer::Stairs,
                    vec![st.poly.clone()],
                    None,
                    Some(Pen::solid(pal.symbol, 0.18)),
                );
            }
            if s.path.len() >= 2 {
                dr.line(Layer::Stairs, s.path.clone(), Pen::solid(pal.symbol, 0.25));
                let end = s.path[s.path.len() - 1];
                let prev = s.path[s.path.len() - 2];
                let dd = (end - prev).normalize_or_zero();
                let nn = perp(dd);
                dr.line(
                    Layer::Stairs,
                    vec![
                        end - dd * 0.25 + nn * 0.12,
                        end,
                        end - dd * 0.25 - nn * 0.12,
                    ],
                    Pen::solid(pal.symbol, 0.25),
                );
                dr.push(
                    Layer::Stairs,
                    Shape::Circle {
                        center: s.path[0],
                        radius: mm(0.6),
                        fill: Some(pal.symbol),
                        pen: None,
                    },
                );
                dr.text(
                    Layer::Stairs,
                    s.path[0] + DVec2::new(0.0, mm(3.2)),
                    "UP",
                    2.0,
                    0.0,
                    HAlign::Center,
                    VAlign::Top,
                    true,
                    pal.symbol,
                );
            }
        } else if s.top_level == Some(level) {
            dr.area(
                Layer::Stairs,
                vec![s.outline.clone()],
                None,
                Some(Pen::dashed(pal.muted, 0.25, 1.5, 1.0)),
            );
            if s.outline.len() >= 3 {
                dr.line(
                    Layer::Stairs,
                    vec![s.outline[0], s.outline[2]],
                    Pen::solid(pal.muted, 0.18),
                );
            }
            if let Some(end) = s.path.last() {
                dr.text(
                    Layer::Stairs,
                    *end,
                    "DN",
                    2.0,
                    0.0,
                    HAlign::Center,
                    VAlign::Middle,
                    true,
                    pal.muted,
                );
            }
        }
    }

    for it in items.iter().filter(|i| i.kind == PlanItemKind::Fence) {
        draw_item(&mut dr, it);
    }
    for it in items.iter().filter(|i| {
        matches!(i.kind, PlanItemKind::Canopy | PlanItemKind::Pergola)
            || (i.kind == PlanItemKind::Furniture && i.overhead)
    }) {
        draw_item(&mut dr, it);
    }

    // Roofs.
    if o.roofs {
        for r in snap.roofs.iter().filter(|r| r.level == level) {
            dr.area(
                Layer::Roof,
                vec![r.eave.clone()],
                None,
                Some(Pen::dashed(pal.roof, 0.25, 2.0, 1.0)),
            );
            for [a, b] in &r.lines {
                dr.line(
                    Layer::Roof,
                    vec![*a, *b],
                    Pen::dashed(pal.roof, 0.18, 0.8, 0.8),
                );
            }
            if let Some([a, b]) = r.arrow {
                let dd = (b - a).normalize_or_zero();
                let nn = perp(dd);
                let s = mm(2.0);
                dr.line(Layer::Roof, vec![a, b], Pen::solid(pal.roof, 0.18));
                dr.line(
                    Layer::Roof,
                    vec![b - dd * s + nn * (s * 0.6), b, b - dd * s - nn * (s * 0.6)],
                    Pen::solid(pal.roof, 0.18),
                );
            }
        }
    }

    // User annotations.
    if o.annotations {
        for a in doc.annotations.values().filter(|a| a.level == level) {
            match &a.kind {
                AnnotationKind::Text {
                    position,
                    text,
                    size,
                } => {
                    dr.text(
                        Layer::Annotations,
                        *position,
                        text.clone(),
                        size * scale,
                        0.0,
                        HAlign::Center,
                        VAlign::Middle,
                        false,
                        pal.text,
                    );
                }
                AnnotationKind::Dimension { start, end, offset } => {
                    dimension(
                        &mut dr,
                        *start,
                        *end,
                        *offset,
                        unit,
                        &pal,
                        scale,
                        Layer::Annotations,
                    );
                }
            }
        }
    }

    // Wall lengths and overall dimensions.
    if o.dimensions {
        for w in doc.walls_on(level) {
            let len = w.length();
            if len * scale < 12.0 {
                continue;
            }
            let d = w.dir();
            let n = perp(d);
            let p = (w.start + w.end) * 0.5 + n * (w.thickness * 0.5 + mm(1.8));
            dr.text(
                Layer::Dimensions,
                p,
                format_length(len, unit),
                1.8,
                readable_angle(d),
                HAlign::Center,
                VAlign::Middle,
                false,
                pal.dim,
            );
        }
        let pts: Vec<DVec2> = pieces.iter().flat_map(|(_, p)| p.iter().copied()).collect();
        if let Some((lo, hi)) = bbox(&pts) {
            let gap = mm(9.0);
            // Across the top, then down the left side.
            dimension(
                &mut dr,
                DVec2::new(lo.x, lo.y),
                DVec2::new(hi.x, lo.y),
                -gap,
                unit,
                &pal,
                scale,
                Layer::Dimensions,
            );
            dimension(
                &mut dr,
                DVec2::new(lo.x, hi.y),
                DVec2::new(lo.x, lo.y),
                -gap,
                unit,
                &pal,
                scale,
                Layer::Dimensions,
            );
        }
    }

    // Room labels last, so they sit on top.
    for r in &rooms {
        let p = r.geometry.interior_point;
        let mut lines: Vec<(String, f64, bool, Rgb)> = Vec::new();
        if o.room_names && !r.name.trim().is_empty() {
            lines.push((r.name.clone(), 2.6, true, pal.text));
        }
        if o.room_areas {
            lines.push((format_area(r.geometry.net_area), 2.1, false, pal.muted));
        }
        let total: f64 = lines.iter().map(|l| l.1 * 1.25).sum();
        let mut y = -total * 0.5;
        for (text, size, bold, color) in lines {
            y += size * 1.25;
            dr.text(
                Layer::Labels,
                p + DVec2::new(0.0, mm(y - size * 0.3)),
                text,
                size,
                0.0,
                HAlign::Center,
                VAlign::Baseline,
                bold,
                color,
            );
        }
    }
    dr
}

fn bbox(pts: &[DVec2]) -> Option<(DVec2, DVec2)> {
    let first = *pts.first()?;
    Some(
        pts.iter()
            .fold((first, first), |(lo, hi), p| (lo.min(*p), hi.max(*p))),
    )
}

/// A dimension line from `a` to `b`, offset to the left of a→b by `offset`
/// metres, with extension lines, 45° ticks and the length above the line.
#[allow(clippy::too_many_arguments)]
fn dimension(
    dr: &mut Drawing,
    a: DVec2,
    b: DVec2,
    offset: f64,
    unit: LengthUnit,
    pal: &Palette,
    scale: f64,
    layer: Layer,
) {
    let len = a.distance(b);
    if len < 1e-6 {
        return;
    }
    let d = (b - a) / len;
    let n = perp(d);
    let (s, e) = (a + n * offset, b + n * offset);
    let pen = Pen::solid(pal.dim, 0.18);
    let ext = 1.5 / scale * offset.signum();
    // Extension lines run from just off the object to just past the line.
    dr.line(
        layer,
        vec![a + n * (offset.signum() / scale), s + n * ext],
        pen,
    );
    dr.line(
        layer,
        vec![b + n * (offset.signum() / scale), e + n * ext],
        pen,
    );
    dr.line(layer, vec![s, e], pen);
    let tick = 1.2 / scale;
    for p in [s, e] {
        dr.line(
            layer,
            vec![p - (d + n) * tick, p + (d + n) * tick],
            Pen::solid(pal.dim, 0.3),
        );
    }
    // Text on the outer side of the line, reading upright.
    let mid = (s + e) * 0.5;
    let angle = readable_angle(d);
    // "Up" on the page for this text direction, in plan coordinates.
    let up = {
        let r = angle.to_radians();
        DVec2::new(-r.sin(), -r.cos())
    };
    dr.text(
        layer,
        mid + up * (1.0 / scale),
        format_length(len, unit),
        2.0,
        angle,
        HAlign::Center,
        VAlign::Baseline,
        false,
        pal.dim,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths_format_like_the_editor() {
        assert_eq!(format_length(3.5, LengthUnit::Meters), "3.5 m");
        assert_eq!(format_length(3.456, LengthUnit::Meters), "3.46 m");
        assert_eq!(format_length(3.0, LengthUnit::Meters), "3 m");
        assert_eq!(format_length(3.456, LengthUnit::Centimeters), "345.6 cm");
        assert_eq!(format_length(3.4567, LengthUnit::Millimeters), "3457 mm");
        assert_eq!(format_area(12.345), "12.35 m²");
    }

    #[test]
    fn text_angles_stay_readable() {
        assert_eq!(readable_angle(DVec2::new(1.0, 0.0)), 0.0);
        // Down the page (y down) reads bottom-to-top: +90°.
        assert_eq!(readable_angle(DVec2::new(0.0, 1.0)), 90.0);
        assert_eq!(readable_angle(DVec2::new(0.0, -1.0)), 90.0);
        assert_eq!(readable_angle(DVec2::new(-1.0, 0.0)), 0.0);
    }
}
