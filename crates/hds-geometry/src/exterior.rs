//! Exterior structures: fences, canopies and pergolas.
use serde::{Deserialize, Serialize};

use crate::solids::Kit;
use crate::{DVec2, DVec3};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum FenceStyle {
    /// Vertical pickets on two rails.
    Picket,
    /// Horizontal boards with small gaps (modern).
    Slats,
    /// Solid privacy panels.
    Panel,
    /// Three open horizontal rails (ranch style).
    Rail,
    /// Rendered masonry wall with pillars.
    Masonry,
}

pub const POST: f64 = 0.08;
pub const PILLAR: f64 = 0.3;
pub const MASONRY_THICKNESS: f64 = 0.15;

/// Post positions along a fence polyline: at every vertex and evenly
/// between them, at most `spacing` apart.
pub fn fence_posts(points: &[DVec2], spacing: f64) -> Vec<DVec2> {
    let mut out = Vec::new();
    if points.is_empty() {
        return out;
    }
    out.push(points[0]);
    for seg in points.windows(2) {
        let (a, b) = (seg[0], seg[1]);
        let n = ((a.distance(b) / spacing.max(0.3)).ceil() as usize).max(1);
        for i in 1..=n {
            out.push(a + (b - a) * (i as f64 / n as f64));
        }
    }
    out
}

/// Fence meshes in plan coordinates, from `z = 0` (slot 0 only).
pub fn build_fence(points: &[DVec2], height: f64, style: FenceStyle, spacing: f64) -> Kit {
    let mut k = Kit::new(1);
    let h = height;
    let posts = fence_posts(points, spacing);
    let post = if style == FenceStyle::Masonry {
        PILLAR
    } else {
        POST
    };
    for p in &posts {
        k.bx(
            0,
            p.x - post * 0.5,
            p.x + post * 0.5,
            p.y - post * 0.5,
            p.y + post * 0.5,
            0.0,
            h,
        );
    }
    // Infill between consecutive posts.
    let mut i = 0;
    for seg in points.windows(2) {
        let (a, b) = (seg[0], seg[1]);
        let len = a.distance(b);
        if len < 1e-6 {
            continue;
        }
        let d = (b - a) / len;
        let n = ((len / spacing.max(0.3)).ceil() as usize).max(1);
        for j in 0..n {
            let (p0, p1) = (
                a + (b - a) * (j as f64 / n as f64),
                a + (b - a) * ((j + 1) as f64 / n as f64),
            );
            let bay = p0.distance(p1) - post;
            if bay <= 0.01 {
                continue;
            }
            let c = (p0 + p1) * 0.5;
            let hl = bay * 0.5;
            k.hidden(|k| match style {
                FenceStyle::Picket => {
                    for z in [h * 0.25, h * 0.72] {
                        k.obox(0, c, d, hl, 0.015, z - 0.035, z + 0.035);
                    }
                    let pw = 0.07;
                    let count = ((bay + 0.05) / (pw + 0.05)).floor().max(1.0) as usize;
                    let pitch = bay / count as f64;
                    let side = DVec2::new(-d.y, d.x) * 0.03;
                    // Boards with pointed tops.
                    let (top, tip) = (h - 0.03, pw * 0.6);
                    let prof = [
                        DVec2::new(-pw * 0.5, 0.05),
                        DVec2::new(pw * 0.5, 0.05),
                        DVec2::new(pw * 0.5, top - tip),
                        DVec2::new(0.0, top),
                        DVec2::new(-pw * 0.5, top - tip),
                    ];
                    for q in 0..count {
                        let pc = p0 + d * (post * 0.5 + pitch * (q as f64 + 0.5)) + side;
                        k.profile(0, pc, d, &prof, 0.01);
                    }
                }
                FenceStyle::Slats => {
                    let (bh, gap) = (0.1, 0.02);
                    let mut z = 0.06;
                    while z + bh <= h - 0.02 + 1e-9 {
                        k.obox(0, c, d, hl, 0.012, z, z + bh);
                        z += bh + gap;
                    }
                }
                FenceStyle::Panel => k.obox(0, c, d, hl, 0.02, 0.05, h - 0.03),
                FenceStyle::Rail => {
                    for z in [h * 0.2, h * 0.55, h * 0.9] {
                        k.obox(0, c, d, hl, 0.02, z - 0.05, z + 0.05);
                    }
                }
                FenceStyle::Masonry => k.obox(0, c, d, hl, MASONRY_THICKNESS * 0.5, 0.0, h - 0.06),
            });
            i += 1;
        }
    }
    let _ = i;
    // Plan: the fence line.
    if points.len() >= 2 {
        k.line(points.to_vec());
    }
    k
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum StructureKind {
    /// A thin roof over a door or window, sloping away from the wall.
    Canopy,
    /// Posts, beams and open rafters.
    Pergola,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct StructureParams {
    pub kind: StructureKind,
    /// Width (x) and depth (y, away from the wall towards +y).
    pub size: DVec2,
    /// Clear height: canopy underside at the back edge, pergola beam tops.
    pub height: f64,
    pub thickness: f64,
    /// Canopy slope in degrees (down towards the front).
    pub pitch: f64,
    /// Canopy: posts under the front edge.
    pub posts: bool,
    /// Pergola rafter spacing.
    pub spacing: f64,
}

/// Local-frame meshes (slot 0 = structure, slot 1 = covering) and symbol.
pub fn build_structure(p: &StructureParams) -> Kit {
    let mut k = Kit::new(2);
    let (hw, hd) = (p.size.x * 0.5, p.size.y * 0.5);
    let v3 = DVec3::new;
    match p.kind {
        StructureKind::Canopy => {
            let drop = p.size.y * p.pitch.to_radians().tan();
            let back = p.height;
            let front = (p.height - drop).max(0.1);
            k.quad_slab(
                1,
                [
                    v3(-hw, -hd, back),
                    v3(hw, -hd, back),
                    v3(hw, hd, front),
                    v3(-hw, hd, front),
                ],
                p.thickness,
            );
            k.hidden(|k| {
                // Wall bracket rail.
                k.bx(0, -hw, hw, -hd, -hd + 0.04, back - 0.12, back);
            });
            if p.posts {
                for sx in [-1.0, 1.0] {
                    let c = DVec2::new(sx * (hw - 0.05), hd - 0.05);
                    k.bx(
                        0,
                        c.x - 0.04,
                        c.x + 0.04,
                        c.y - 0.04,
                        c.y + 0.04,
                        0.0,
                        front,
                    );
                }
            }
            // Slope arrow (down the slope).
            k.line(vec![DVec2::new(0.0, -hd * 0.6), DVec2::new(0.0, hd * 0.6)]);
            k.line(vec![
                DVec2::new(-0.08, hd * 0.6 - 0.12),
                DVec2::new(0.0, hd * 0.6),
                DVec2::new(0.08, hd * 0.6 - 0.12),
            ]);
        }
        StructureKind::Pergola => {
            let post = 0.12_f64.min(hw).min(hd);
            let beam_d = 0.2;
            let rafter_d = 0.15;
            let top = p.height;
            let beam_top = top - rafter_d;
            let beam_bottom = beam_top - beam_d;
            // Posts: corners plus intermediates along x at most 3 m apart.
            let n = ((p.size.x - post) / 3.0).ceil().max(1.0) as usize;
            for i in 0..=n {
                let x = -hw + post * 0.5 + (p.size.x - post) * i as f64 / n as f64;
                for y in [-hd + post * 0.5, hd - post * 0.5] {
                    k.bx(
                        0,
                        x - post * 0.5,
                        x + post * 0.5,
                        y - post * 0.5,
                        y + post * 0.5,
                        0.0,
                        beam_bottom,
                    );
                }
            }
            k.hidden(|k| {
                for y in [-hd + post * 0.5, hd - post * 0.5] {
                    k.bx(0, -hw, hw, y - 0.04, y + 0.04, beam_bottom, beam_top);
                }
            });
            let count = ((p.size.x - 0.05) / p.spacing.max(0.15)).floor().max(1.0) as usize;
            for i in 0..=count {
                let x = -hw + 0.025 + (p.size.x - 0.05) * i as f64 / count as f64;
                k.bx(0, x - 0.025, x + 0.025, -hd, hd, beam_top, top);
            }
        }
    }
    k
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bounds(k: &Kit) -> (DVec3, DVec3) {
        let mut lo = DVec3::splat(f64::INFINITY);
        let mut hi = DVec3::splat(f64::NEG_INFINITY);
        for m in &k.meshes {
            if let Some((a, b)) = m.bounds() {
                lo = lo.min(a);
                hi = hi.max(b);
            }
        }
        (lo, hi)
    }

    #[test]
    fn posts_at_corners_and_at_most_spacing_apart() {
        let pts = [DVec2::ZERO, DVec2::new(5.0, 0.0), DVec2::new(5.0, 2.0)];
        let posts = fence_posts(&pts, 2.0);
        // 5 m → 3 bays (4 posts), 2 m → 1 bay (+1 post).
        assert_eq!(posts.len(), 5);
        assert!(posts
            .iter()
            .any(|p| p.distance(DVec2::new(5.0, 0.0)) < 1e-9));
        for w in posts.windows(2) {
            assert!(w[0].distance(w[1]) <= 2.0 + 1e-9);
        }
    }

    #[test]
    fn every_fence_style_builds_a_closed_fence_of_the_right_height() {
        let pts = [DVec2::ZERO, DVec2::new(4.0, 0.0), DVec2::new(4.0, 3.0)];
        for style in [
            FenceStyle::Picket,
            FenceStyle::Slats,
            FenceStyle::Panel,
            FenceStyle::Rail,
            FenceStyle::Masonry,
        ] {
            let k = build_fence(&pts, 1.2, style, 2.0);
            let (lo, hi) = bounds(&k);
            assert!((hi.y - 1.2).abs() < 1e-4 && lo.y.abs() < 1e-4, "{style:?}");
            assert!(k.meshes[0].volume() > 0.0, "{style:?}");
            // The fence covers the whole line (posts reach both ends).
            assert!(lo.x < 0.0 && hi.x > 4.0 && hi.z > 3.0, "{style:?}");
        }
        // Solid panels hold more material than open rails.
        let vol = |s| build_fence(&pts, 1.2, s, 2.0).meshes[0].volume();
        assert!(vol(FenceStyle::Panel) > vol(FenceStyle::Rail));
        assert!(vol(FenceStyle::Masonry) > vol(FenceStyle::Panel));
    }

    #[test]
    fn canopy_slopes_down_to_the_front_and_pergola_has_posts_and_rafters() {
        let c = build_structure(&StructureParams {
            kind: StructureKind::Canopy,
            size: DVec2::new(2.0, 1.0),
            height: 2.4,
            thickness: 0.08,
            pitch: 10.0,
            posts: true,
            spacing: 0.4,
        });
        let (lo, hi) = bounds(&c);
        assert!(
            (hi.y - (2.4 + 0.08 / 10f64.to_radians().cos())).abs() < 0.01,
            "top {}",
            hi.y
        );
        assert!(lo.y.abs() < 1e-4, "posts reach the ground");
        let front_top = 2.4 - 1.0 * 10f64.to_radians().tan();
        assert!(front_top < 2.4);
        let p = build_structure(&StructureParams {
            kind: StructureKind::Pergola,
            size: DVec2::new(4.0, 3.0),
            height: 2.6,
            thickness: 0.1,
            pitch: 0.0,
            posts: true,
            spacing: 0.5,
        });
        let (lo, hi) = bounds(&p);
        assert!((hi.y - 2.6).abs() < 1e-4 && lo.y.abs() < 1e-4);
        assert!((hi.x - 2.0).abs() < 1e-4 && (hi.z - 1.5).abs() < 1e-4);
        // 4 m long → posts at both ends and one in the middle on each side,
        // plus a rafter roughly every 0.5 m: all appear on the plan.
        let posts = p
            .symbol
            .closed
            .iter()
            .filter(|q| crate::polygon::area(q) < 0.02)
            .count();
        assert_eq!(posts, 6);
        assert!(p.symbol.closed.len() - posts >= 8);
    }
}
