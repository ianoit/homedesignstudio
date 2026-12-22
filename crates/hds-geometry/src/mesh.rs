//! Indexed triangle mesh builder producing GPU-ready flat arrays.
use glam::{DVec2, DVec3};
use serde::{Deserialize, Serialize};

use crate::triangulate::triangulate;
use crate::to3;

/// Flat, renderer-agnostic mesh buffers (Three.js `BufferGeometry` friendly).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Mesh {
    pub positions: Vec<f32>,
    pub normals: Vec<f32>,
    pub uvs: Vec<f32>,
    pub indices: Vec<u32>,
}

impl Mesh {
    pub fn vertex_count(&self) -> usize {
        self.positions.len() / 3
    }
    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }
    /// Append another mesh's triangles.
    pub fn append(&mut self, other: &Mesh) {
        let base = self.vertex_count() as u32;
        self.positions.extend_from_slice(&other.positions);
        self.normals.extend_from_slice(&other.normals);
        self.uvs.extend_from_slice(&other.uvs);
        self.indices.extend(other.indices.iter().map(|i| i + base));
    }

    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    fn push_vertex(&mut self, p: DVec3, n: DVec3, uv: DVec2) -> u32 {
        let i = self.vertex_count() as u32;
        self.positions.extend_from_slice(&[p.x as f32, p.y as f32, p.z as f32]);
        self.normals.extend_from_slice(&[n.x as f32, n.y as f32, n.z as f32]);
        self.uvs.extend_from_slice(&[uv.x as f32, uv.y as f32]);
        i
    }

    /// Add a planar quad `a b c d` (in order around the boundary). Winding is
    /// corrected automatically so the front face points along `normal`.
    pub fn add_quad(&mut self, q: [DVec3; 4], normal: DVec3, uv: [DVec2; 4]) {
        let area = (q[1] - q[0]).cross(q[2] - q[0]).length() + (q[2] - q[0]).cross(q[3] - q[0]).length();
        if area < 1e-12 {
            return;
        }
        let n = normal.normalize_or_zero();
        let base: Vec<u32> = (0..4).map(|i| self.push_vertex(q[i], n, uv[i])).collect();
        let facing = (q[1] - q[0]).cross(q[2] - q[0]).dot(n) + (q[2] - q[0]).cross(q[3] - q[0]).dot(n);
        if facing >= 0.0 {
            self.indices.extend_from_slice(&[base[0], base[1], base[2], base[0], base[2], base[3]]);
        } else {
            self.indices.extend_from_slice(&[base[0], base[2], base[1], base[0], base[3], base[2]]);
        }
    }

    /// Add a horizontal plan polygon at height `h`, facing up or down.
    pub fn add_horizontal_polygon(&mut self, poly: &[DVec2], h: f64, up: bool) {
        let tris = triangulate(poly);
        if tris.is_empty() {
            return;
        }
        let n = if up { DVec3::Y } else { DVec3::NEG_Y };
        let base = self.vertex_count() as u32;
        for p in poly {
            self.push_vertex(to3(*p, h), n, *p);
        }
        // Triangles are CCW in plan (x, y). Mapping (x, y) -> (x, h, y) flips
        // handedness, so a plan-CCW triangle faces -Y in 3D.
        for t in tris.chunks(3) {
            if up {
                self.indices.extend_from_slice(&[base + t[0], base + t[2], base + t[1]]);
            } else {
                self.indices.extend_from_slice(&[base + t[0], base + t[1], base + t[2]]);
            }
        }
    }

    /// Extrude a plan polygon between `bottom` and `top` (closed prism).
    pub fn add_prism(&mut self, poly: &[DVec2], bottom: f64, top: f64) {
        if poly.len() < 3 || top - bottom < 1e-9 {
            return;
        }
        self.add_horizontal_polygon(poly, top, true);
        self.add_horizontal_polygon(poly, bottom, false);
        let ccw = crate::polygon::signed_area(poly) > 0.0;
        let n = poly.len();
        let mut u = 0.0;
        for i in 0..n {
            let a = poly[i];
            let b = poly[(i + 1) % n];
            let d = b - a;
            let len = d.length();
            if len < 1e-9 {
                continue;
            }
            // Outward normal of a CCW polygon is the right perpendicular.
            let out = if ccw { DVec2::new(d.y, -d.x) } else { DVec2::new(-d.y, d.x) } / len;
            self.add_quad(
                [to3(a, bottom), to3(b, bottom), to3(b, top), to3(a, top)],
                DVec3::new(out.x, 0.0, out.y),
                [DVec2::new(u, bottom), DVec2::new(u + len, bottom), DVec2::new(u + len, top), DVec2::new(u, top)],
            );
            u += len;
        }
    }

    /// Extrude a polygon with holes (e.g. a slab with a stairwell).
    pub fn add_prism_with_holes(&mut self, outer: &[DVec2], holes: &[Vec<DVec2>], bottom: f64, top: f64) {
        if holes.is_empty() {
            return self.add_prism(outer, bottom, top);
        }
        if outer.len() < 3 || top - bottom < 1e-9 {
            return;
        }
        let merged = crate::triangulate::bridge_holes(outer, holes);
        self.add_horizontal_polygon(&merged, top, true);
        self.add_horizontal_polygon(&merged, bottom, false);
        self.add_side_walls(outer, bottom, top, false);
        for h in holes {
            self.add_side_walls(h, bottom, top, true);
        }
    }

    /// Vertical faces along a closed loop, facing outward (or inward for holes).
    fn add_side_walls(&mut self, poly: &[DVec2], bottom: f64, top: f64, inward: bool) {
        let ccw = crate::polygon::signed_area(poly) > 0.0;
        let n = poly.len();
        let mut u = 0.0;
        for i in 0..n {
            let a = poly[i];
            let b = poly[(i + 1) % n];
            let d = b - a;
            let len = d.length();
            if len < 1e-9 {
                continue;
            }
            let mut out = if ccw { DVec2::new(d.y, -d.x) } else { DVec2::new(-d.y, d.x) } / len;
            if inward {
                out = -out;
            }
            self.add_quad(
                [to3(a, bottom), to3(b, bottom), to3(b, top), to3(a, top)],
                DVec3::new(out.x, 0.0, out.y),
                [DVec2::new(u, bottom), DVec2::new(u + len, bottom), DVec2::new(u + len, top), DVec2::new(u, top)],
            );
            u += len;
        }
    }

    /// Axis-aligned-in-wall-space box: centred at plan point `c`, extending
    /// `half_len` along `dir`, `half_depth` across it, from `bottom` to `top`.
    pub fn add_oriented_box(&mut self, c: DVec2, dir: DVec2, half_len: f64, half_depth: f64, bottom: f64, top: f64) {
        let d = dir.normalize_or_zero();
        let n = DVec2::new(-d.y, d.x);
        let poly = [
            c - d * half_len - n * half_depth,
            c + d * half_len - n * half_depth,
            c + d * half_len + n * half_depth,
            c - d * half_len + n * half_depth,
        ];
        self.add_prism(&poly, bottom, top);
    }

    /// Axis-aligned bounds `(min, max)` of the vertex positions.
    pub fn bounds(&self) -> Option<(DVec3, DVec3)> {
        if self.positions.is_empty() {
            return None;
        }
        let mut min = DVec3::splat(f64::INFINITY);
        let mut max = DVec3::splat(f64::NEG_INFINITY);
        for p in self.positions.chunks(3) {
            let v = DVec3::new(p[0] as f64, p[1] as f64, p[2] as f64);
            min = min.min(v);
            max = max.max(v);
        }
        Some((min, max))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Signed volume via divergence theorem: positive iff the mesh is closed
    /// and consistently wound outward.
    pub fn signed_volume(m: &Mesh) -> f64 {
        let p = |i: u32| {
            let i = i as usize * 3;
            DVec3::new(m.positions[i] as f64, m.positions[i + 1] as f64, m.positions[i + 2] as f64)
        };
        m.indices.chunks(3).map(|t| p(t[0]).dot(p(t[1]).cross(p(t[2]))) / 6.0).sum()
    }

    #[test]
    fn prism_with_hole_volume() {
        let sq = [DVec2::new(0.0, 0.0), DVec2::new(4.0, 0.0), DVec2::new(4.0, 4.0), DVec2::new(0.0, 4.0)];
        let hole = vec![DVec2::new(1.0, 1.0), DVec2::new(2.0, 1.0), DVec2::new(2.0, 3.0), DVec2::new(1.0, 3.0)];
        let mut m = Mesh::default();
        m.add_prism_with_holes(&sq, &[hole], 0.0, 0.5);
        assert!((signed_volume(&m) - (16.0 - 2.0) * 0.5).abs() < 1e-6, "{}", signed_volume(&m));
    }

    #[test]
    fn prism_volume_is_positive_and_correct() {
        let sq = [DVec2::new(0.0, 0.0), DVec2::new(2.0, 0.0), DVec2::new(2.0, 3.0), DVec2::new(0.0, 3.0)];
        let mut m = Mesh::default();
        m.add_prism(&sq, 0.0, 0.5);
        assert!((signed_volume(&m) - 3.0).abs() < 1e-6, "{}", signed_volume(&m));
        let mut m2 = Mesh::default();
        let mut rev = sq;
        rev.reverse();
        m2.add_prism(&rev, 0.0, 0.5);
        assert!((signed_volume(&m2) - 3.0).abs() < 1e-6);
    }
}
