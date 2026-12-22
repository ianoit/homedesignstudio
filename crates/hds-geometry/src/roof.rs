//! Parametric roofs over a rectangle, in local coordinates.
//!
//! Local frame: x along the roof length (ridge direction), y across it, h up.
//! The rectangle `length × width` is the outer face of the walls and h = 0 is
//! the top of the walls. The *underside* of every roof plane passes through
//! h = 0 at the wall line (the roof rests on the walls), so the eaves (after
//! the overhang) sit slightly lower. The covering is extruded upwards by a
//! uniform vertical drop derived from the main pitch, so adjoining planes
//! (hips, ridges, mansard breaks) meet without steps.
use glam::{DVec2, DVec3};
use serde::{Deserialize, Serialize};

use crate::mesh::Mesh;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RoofShape {
    Flat,
    Shed,
    Gable,
    Hip,
    Pyramid,
    Mansard,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RoofParams {
    pub shape: RoofShape,
    pub length: f64,
    pub width: f64,
    /// Pitch in degrees (ignored for flat roofs).
    pub pitch: f64,
    pub overhang: f64,
    pub thickness: f64,
    /// Thickness of gable-end infill walls.
    pub wall_thickness: f64,
}

/// Generated roof: covering (tiles/sheet) and the gable infill walls.
pub struct RoofMeshes {
    pub cover: Mesh,
    pub gables: Mesh,
    /// Height of the highest point above the wall top.
    pub ridge_height: f64,
}

type Face = Vec<DVec3>;

fn v(x: f64, y: f64, h: f64) -> DVec3 {
    DVec3::new(x, y, h)
}

/// Hip roof faces over eave half-extents (a, b) with a >= b, eaves at `h0`,
/// rising with slope `k` from each eave edge.
fn hip_faces(a: f64, b: f64, h0: f64, k: f64) -> Vec<Face> {
    let r = a - b;
    let top = h0 + k * b;
    vec![
        vec![v(-a, -b, h0), v(a, -b, h0), v(r, 0.0, top), v(-r, 0.0, top)],
        vec![v(a, b, h0), v(-a, b, h0), v(-r, 0.0, top), v(r, 0.0, top)],
        vec![v(a, -b, h0), v(a, b, h0), v(r, 0.0, top)],
        vec![v(-a, b, h0), v(-a, -b, h0), v(-r, 0.0, top)],
    ]
}

/// Swap x/y of faces (used when the roof is wider than long).
fn swap_xy(faces: Vec<Face>) -> Vec<Face> {
    faces.into_iter().map(|f| f.into_iter().map(|p| v(p.y, p.x, p.z)).collect()).collect()
}

pub fn build_roof(p: &RoofParams) -> RoofMeshes {
    let k = p.pitch.clamp(0.0, 80.0).to_radians().tan();
    let (hl, hw) = (p.length * 0.5, p.width * 0.5);
    let (a, b) = (hl + p.overhang, hw + p.overhang);
    let eave = -p.overhang * k;
    let mut cover = Mesh::default();
    let mut gables = Mesh::default();
    if p.shape == RoofShape::Flat {
        let rect = [DVec2::new(-a, -b), DVec2::new(a, -b), DVec2::new(a, b), DVec2::new(-a, b)];
        // add_prism already works in the renderer's (x, h, y) frame.
        let mut m = Mesh::default();
        m.add_prism(&rect, 0.0, p.thickness);
        return RoofMeshes { cover: m, gables, ridge_height: p.thickness };
    }
    let faces: Vec<Face> = match p.shape {
        RoofShape::Shed => vec![vec![v(-a, -b, eave), v(a, -b, eave), v(a, b, eave + 2.0 * b * k), v(-a, b, eave + 2.0 * b * k)]],
        RoofShape::Gable => {
            let top = eave + b * k;
            vec![
                vec![v(-a, -b, eave), v(a, -b, eave), v(a, 0.0, top), v(-a, 0.0, top)],
                vec![v(a, b, eave), v(-a, b, eave), v(-a, 0.0, top), v(a, 0.0, top)],
            ]
        }
        RoofShape::Hip => {
            if a >= b { hip_faces(a, b, eave, k) } else { swap_xy(hip_faces(b, a, eave, k)) }
        }
        RoofShape::Pyramid => {
            let top = eave + a.min(b) * k;
            let c = v(0.0, 0.0, top);
            vec![
                vec![v(-a, -b, eave), v(a, -b, eave), c],
                vec![v(a, -b, eave), v(a, b, eave), c],
                vec![v(a, b, eave), v(-a, b, eave), c],
                vec![v(-a, b, eave), v(-a, -b, eave), c],
            ]
        }
        RoofShape::Mansard => {
            // Steep lower slopes up to a break line, then a hip at `pitch`.
            let ks = 70f64.to_radians().tan();
            let lower_eave = -p.overhang * ks;
            let d = p.overhang + 0.18 * p.length.min(p.width);
            let hb = lower_eave + d * ks;
            let (ia, ib) = (a - d, b - d);
            let mut f = vec![
                vec![v(-a, -b, lower_eave), v(a, -b, lower_eave), v(ia, -ib, hb), v(-ia, -ib, hb)],
                vec![v(a, -b, lower_eave), v(a, b, lower_eave), v(ia, ib, hb), v(ia, -ib, hb)],
                vec![v(a, b, lower_eave), v(-a, b, lower_eave), v(-ia, ib, hb), v(ia, ib, hb)],
                vec![v(-a, b, lower_eave), v(-a, -b, lower_eave), v(-ia, -ib, hb), v(-ia, ib, hb)],
            ];
            f.extend(if ia >= ib { hip_faces(ia, ib, hb, k) } else { swap_xy(hip_faces(ib, ia, hb, k)) });
            f
        }
        RoofShape::Flat => unreachable!(),
    };
    let drop = p.thickness / p.pitch.clamp(0.0, 80.0).to_radians().cos();
    let ridge_height = faces.iter().flatten().map(|p| p.z).fold(f64::MIN, f64::max) + drop;
    for f in &faces {
        add_thick_face(&mut cover, f, drop, a, b);
    }
    // Gable / shed end walls, filling the triangle between the wall top and
    // the underside of the roof (at the wall line).
    let tw = p.wall_thickness.max(0.05);
    match p.shape {
        RoofShape::Gable => {
            let profile = [DVec2::new(-hw, 0.0), DVec2::new(hw, 0.0), DVec2::new(0.0, hw * k)];
            for sx in [-1.0, 1.0] {
                add_end_wall(&mut gables, &profile, hl * sx, -sx * tw, true);
            }
        }
        RoofShape::Shed => {
            let profile = [DVec2::new(-hw, 0.0), DVec2::new(hw, 0.0), DVec2::new(hw, 2.0 * hw * k)];
            for sx in [-1.0, 1.0] {
                add_end_wall(&mut gables, &profile, hl * sx, -sx * tw, true);
            }
            // High side wall along x at y = +hw.
            let high = [DVec2::new(-hl, 0.0), DVec2::new(hl, 0.0), DVec2::new(hl, 2.0 * hw * k), DVec2::new(-hl, 2.0 * hw * k)];
            add_end_wall(&mut gables, &high, hw, -tw, false);
        }
        _ => {}
    }
    swap_yz(&mut cover);
    swap_yz(&mut gables);
    RoofMeshes { cover, gables, ridge_height }
}

/// Convert from the (x, y, h) roof frame to the renderer's (x, h, y) frame.
fn swap_yz(m: &mut Mesh) {
    for p in m.positions.chunks_mut(3) {
        p.swap(1, 2);
    }
    for n in m.normals.chunks_mut(3) {
        n.swap(1, 2);
    }
    // Swapping two axes mirrors the mesh: flip winding to keep fronts outward.
    for t in m.indices.chunks_mut(3) {
        t.swap(1, 2);
    }
}

/// A roof plane with thickness: `under` is the underside; the top face is
/// raised straight up by `drop` so neighbouring planes meet cleanly. Fascia
/// boards close the eave/verge edges.
fn add_thick_face(m: &mut Mesh, under: &[DVec3], drop: f64, a: f64, b: f64) {
    let n = (under[1] - under[0]).cross(under[2] - under[0]).normalize_or_zero();
    let n = if n.z < 0.0 { -n } else { n };
    let top: Vec<DVec3> = under.iter().map(|p| *p + DVec3::Z * drop).collect();
    let bottom = under;
    let top = &top[..];
    // UV: along the eave and up the slope (metres).
    let up_slope = DVec3::new(-n.x, -n.y, 0.0).normalize_or_zero();
    let along = DVec3::Z.cross(up_slope).normalize_or_zero();
    let along = if along == DVec3::ZERO { DVec3::X } else { along };
    let slope_dir = n.cross(along).normalize_or_zero();
    let uv: Vec<DVec2> = top.iter().map(|p| DVec2::new(p.dot(along), p.dot(slope_dir))).collect();
    m.add_polygon_3d(top, n, &uv);
    m.add_polygon_3d(bottom, -n, &uv);
    let on_edge = |p: DVec3, q: DVec3| {
        let ex = (p.x.abs() - a).abs() < 1e-9 && (q.x.abs() - a).abs() < 1e-9 && p.x * q.x > 0.0;
        let ey = (p.y.abs() - b).abs() < 1e-9 && (q.y.abs() - b).abs() < 1e-9 && p.y * q.y > 0.0;
        ex || ey
    };
    for i in 0..top.len() {
        let (p, q) = (top[i], top[(i + 1) % top.len()]);
        if !on_edge(p, q) {
            continue;
        }
        let mid = (p + q) * 0.5;
        let outward = DVec3::new(if (mid.x.abs() - a).abs() < 1e-9 { mid.x.signum() } else { 0.0 }, if (mid.y.abs() - b).abs() < 1e-9 { mid.y.signum() } else { 0.0 }, 0.0);
        let len = p.distance(q);
        m.add_quad([p, q, q - DVec3::Z * drop, p - DVec3::Z * drop], outward, [DVec2::ZERO, DVec2::new(len, 0.0), DVec2::new(len, drop), DVec2::new(0.0, drop)]);
    }
}

/// Vertical wall with a convex `profile` (s, h). `across_x` = true places the
/// wall in the plane x = `at` with s along y; otherwise in y = `at` with s
/// along x. `depth` extrudes it (signed) perpendicular to its plane.
fn add_end_wall(m: &mut Mesh, profile: &[DVec2], at: f64, depth: f64, across_x: bool) {
    let pt = |s: f64, h: f64, o: f64| if across_x { v(at + o, s, h) } else { v(s, at + o, h) };
    let axis = if across_x { DVec3::X } else { DVec3::Y };
    let outward = -axis * depth.signum();
    let front: Vec<DVec3> = profile.iter().map(|q| pt(q.x, q.y, 0.0)).collect();
    let back: Vec<DVec3> = profile.iter().map(|q| pt(q.x, q.y, depth)).collect();
    let uv: Vec<DVec2> = profile.to_vec();
    m.add_polygon_3d(&front, outward, &uv);
    m.add_polygon_3d(&back, -outward, &uv);
    let c = profile.iter().copied().sum::<DVec2>() / profile.len() as f64;
    for i in 0..profile.len() {
        let j = (i + 1) % profile.len();
        let e = profile[j] - profile[i];
        let mut n2 = DVec2::new(e.y, -e.x).normalize_or_zero();
        if n2.dot((profile[i] + profile[j]) * 0.5 - c) < 0.0 {
            n2 = -n2;
        }
        let n3 = if across_x { DVec3::new(0.0, n2.x, n2.y) } else { DVec3::new(n2.x, 0.0, n2.y) };
        let len = e.length();
        m.add_quad([front[i], front[j], back[j], back[i]], n3, [DVec2::ZERO, DVec2::new(len, 0.0), DVec2::new(len, depth.abs()), DVec2::new(0.0, depth.abs())]);
    }
}

/// Signed volume of a closed mesh (for tests).
pub fn mesh_volume(m: &Mesh) -> f64 {
    let p = |i: u32| {
        let i = i as usize * 3;
        DVec3::new(m.positions[i] as f64, m.positions[i + 1] as f64, m.positions[i + 2] as f64)
    };
    m.indices.chunks(3).map(|t| p(t[0]).dot(p(t[1]).cross(p(t[2]))) / 6.0).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(shape: RoofShape) -> RoofParams {
        RoofParams { shape, length: 10.0, width: 6.0, pitch: 30.0, overhang: 0.5, thickness: 0.1, wall_thickness: 0.15 }
    }

    #[test]
    fn gable_ridge_height_and_closed_volumes() {
        let r = build_roof(&params(RoofShape::Gable));
        let k = 30f64.to_radians().tan();
        // Ridge = half width * tan(pitch) above the wall top (+ vertical thickness).
        let drop = 0.1 / 30f64.to_radians().cos();
        assert!((r.ridge_height - (3.0 * k + drop)).abs() < 1e-9);
        assert!(mesh_volume(&r.cover) > 0.0, "{}", mesh_volume(&r.cover));
        // Two triangular gables: 2 * (0.5 * 6 * 3k) * 0.15
        assert!((mesh_volume(&r.gables) - 2.0 * 0.5 * 6.0 * 3.0 * k * 0.15).abs() < 1e-4, "{}", mesh_volume(&r.gables));
    }

    #[test]
    fn every_shape_builds_outward_facing_volume() {
        for s in [RoofShape::Flat, RoofShape::Shed, RoofShape::Gable, RoofShape::Hip, RoofShape::Pyramid, RoofShape::Mansard] {
            let r = build_roof(&params(s));
            assert!(!r.cover.is_empty(), "{s:?}");
            assert!(mesh_volume(&r.cover) > 0.0, "{s:?} volume {}", mesh_volume(&r.cover));
            if !r.gables.is_empty() {
                assert!(mesh_volume(&r.gables) > 0.0, "{s:?} gables");
            }
        }
    }

    #[test]
    fn hip_on_wide_rectangle_swaps_axes() {
        let mut p = params(RoofShape::Hip);
        std::mem::swap(&mut p.length, &mut p.width);
        let r = build_roof(&p);
        let k = 30f64.to_radians().tan();
        assert!((r.ridge_height - (3.0 * k + 0.1 / 30f64.to_radians().cos())).abs() < 1e-9);
        let (min, max) = r.cover.bounds().unwrap();
        assert!((max.x - min.x - 7.0).abs() < 1e-6 && (max.z - min.z - 11.0).abs() < 1e-6);
    }
}
