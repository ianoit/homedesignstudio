//! Indexed triangle mesh builder producing GPU-ready flat arrays.
use glam::{DVec2, DVec3};
use serde::{Deserialize, Serialize};

use crate::to3;
use crate::triangulate::triangulate;

/// Flat, renderer-agnostic mesh buffers (Three.js `BufferGeometry` friendly).
///
/// Serialises as plain arrays, except inside [`encode_binary`], where the
/// buffers are appended to a binary section and only their location is
/// written (the frontend turns them into typed-array views without copying
/// or parsing numbers).
#[derive(Debug, Clone, Default, PartialEq, Deserialize, ts_rs::TS)]
pub struct Mesh {
    #[ts(type = "Float32Array")]
    pub positions: Vec<f32>,
    #[ts(type = "Float32Array")]
    pub normals: Vec<f32>,
    #[ts(type = "Float32Array")]
    pub uvs: Vec<f32>,
    #[ts(type = "Uint32Array")]
    pub indices: Vec<u32>,
}

thread_local! {
    static BINARY_SINK: std::cell::RefCell<Option<Vec<u8>>> = const { std::cell::RefCell::new(None) };
}

impl Serialize for Mesh {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let desc = BINARY_SINK.with(|sink| {
            sink.borrow_mut().as_mut().map(|buf| {
                let offset = buf.len();
                for v in self.positions.iter().chain(&self.normals).chain(&self.uvs) {
                    buf.extend_from_slice(&v.to_le_bytes());
                }
                for v in &self.indices {
                    buf.extend_from_slice(&v.to_le_bytes());
                }
                [
                    offset,
                    self.positions.len(),
                    self.normals.len(),
                    self.uvs.len(),
                    self.indices.len(),
                ]
            })
        });
        match desc {
            Some(d) => {
                let mut st = s.serialize_struct("Mesh", 1)?;
                st.serialize_field("$bin", &d)?;
                st.end()
            }
            None => {
                let mut st = s.serialize_struct("Mesh", 4)?;
                st.serialize_field("positions", &self.positions)?;
                st.serialize_field("normals", &self.normals)?;
                st.serialize_field("uvs", &self.uvs)?;
                st.serialize_field("indices", &self.indices)?;
                st.end()
            }
        }
    }
}

/// Encode `value` as `[u32 LE json length][JSON][padding to 4][binary]`.
/// Every [`Mesh`] inside is written to the binary section as little-endian
/// f32 positions, normals, uvs followed by u32 indices; its JSON becomes
/// `{"$bin": [byteOffset, positions, normals, uvs, indices]}` (counts of
/// elements, offset relative to the start of the binary section).
pub fn encode_binary<T: Serialize>(value: &T) -> serde_json::Result<Vec<u8>> {
    BINARY_SINK.with(|s| *s.borrow_mut() = Some(Vec::new()));
    let json = serde_json::to_vec(value);
    let bin = BINARY_SINK
        .with(|s| s.borrow_mut().take())
        .unwrap_or_default();
    let json = json?;
    let mut out = Vec::with_capacity(4 + json.len() + 3 + bin.len());
    out.extend_from_slice(&(json.len() as u32).to_le_bytes());
    out.extend_from_slice(&json);
    while out.len() % 4 != 0 {
        out.push(b' ');
    }
    out.extend_from_slice(&bin);
    Ok(out)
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
        self.positions
            .extend_from_slice(&[p.x as f32, p.y as f32, p.z as f32]);
        self.normals
            .extend_from_slice(&[n.x as f32, n.y as f32, n.z as f32]);
        self.uvs.extend_from_slice(&[uv.x as f32, uv.y as f32]);
        i
    }

    /// Add a planar quad `a b c d` (in order around the boundary). Winding is
    /// corrected automatically so the front face points along `normal`.
    pub fn add_quad(&mut self, q: [DVec3; 4], normal: DVec3, uv: [DVec2; 4]) {
        let area =
            (q[1] - q[0]).cross(q[2] - q[0]).length() + (q[2] - q[0]).cross(q[3] - q[0]).length();
        if area < 1e-12 {
            return;
        }
        let n = normal.normalize_or_zero();
        let base: Vec<u32> = (0..4).map(|i| self.push_vertex(q[i], n, uv[i])).collect();
        let facing =
            (q[1] - q[0]).cross(q[2] - q[0]).dot(n) + (q[2] - q[0]).cross(q[3] - q[0]).dot(n);
        if facing >= 0.0 {
            self.indices
                .extend_from_slice(&[base[0], base[1], base[2], base[0], base[2], base[3]]);
        } else {
            self.indices
                .extend_from_slice(&[base[0], base[2], base[1], base[0], base[3], base[2]]);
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
                self.indices
                    .extend_from_slice(&[base + t[0], base + t[2], base + t[1]]);
            } else {
                self.indices
                    .extend_from_slice(&[base + t[0], base + t[1], base + t[2]]);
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
            let out = if ccw {
                DVec2::new(d.y, -d.x)
            } else {
                DVec2::new(-d.y, d.x)
            } / len;
            self.add_quad(
                [to3(a, bottom), to3(b, bottom), to3(b, top), to3(a, top)],
                DVec3::new(out.x, 0.0, out.y),
                [
                    DVec2::new(u, bottom),
                    DVec2::new(u + len, bottom),
                    DVec2::new(u + len, top),
                    DVec2::new(u, top),
                ],
            );
            u += len;
        }
    }

    /// Extrude `outer` minus `cuts` (stairwells, islands). Cuts may be
    /// concave, may touch the boundary and may extend beyond it.
    pub fn add_prism_minus(&mut self, outer: &[DVec2], cuts: &[Vec<DVec2>], bottom: f64, top: f64) {
        if cuts.is_empty() {
            return self.add_prism(outer, bottom, top);
        }
        if outer.len() < 3 || top - bottom < 1e-9 {
            return;
        }
        let pieces = crate::polygon::subtract_polygons(outer, cuts);
        for p in &pieces {
            self.add_horizontal_convex(p, top, true);
            self.add_horizontal_convex(p, bottom, false);
        }
        let cut_refs: Vec<&[DVec2]> = cuts.iter().map(|c| c.as_slice()).collect();
        let in_cut = |q: DVec2| cuts.iter().any(|c| crate::polygon::contains_point(c, q));
        let outer_ccw = crate::polygon::signed_area(outer) > 0.0;
        // Outer boundary, except where it lies inside a cut.
        for i in 0..outer.len() {
            let (a, b) = (outer[i], outer[(i + 1) % outer.len()]);
            let d = (b - a).normalize_or_zero();
            let inward = if outer_ccw {
                DVec2::new(-d.y, d.x)
            } else {
                DVec2::new(d.y, -d.x)
            };
            for (p, q) in
                crate::polygon::split_segment_by(a, b, &cut_refs, inward * 1e-3, |x| !in_cut(x))
            {
                self.add_side(p, q, -inward, bottom, top);
            }
        }
        // Cut boundaries, where they lie inside the outer polygon.
        for c in cuts {
            let ccw = crate::polygon::signed_area(c) > 0.0;
            for i in 0..c.len() {
                let (a, b) = (c[i], c[(i + 1) % c.len()]);
                let d = (b - a).normalize_or_zero();
                let outward = if ccw {
                    DVec2::new(d.y, -d.x)
                } else {
                    DVec2::new(-d.y, d.x)
                };
                let others: Vec<&[DVec2]> = std::iter::once(outer)
                    .chain(cut_refs.iter().copied())
                    .collect();
                for (p, q) in crate::polygon::split_segment_by(a, b, &others, outward * 1e-3, |x| {
                    crate::polygon::contains_point(outer, x) && !in_cut(x)
                }) {
                    // The face looks into the cut (towards the void).
                    self.add_side(p, q, -outward, bottom, top);
                }
            }
        }
    }

    /// Horizontal `outer - cuts` at height `h`.
    pub fn add_horizontal_minus(&mut self, outer: &[DVec2], cuts: &[Vec<DVec2>], h: f64, up: bool) {
        if cuts.is_empty() {
            return self.add_horizontal_polygon(outer, h, up);
        }
        for p in crate::polygon::subtract_polygons(outer, cuts) {
            self.add_horizontal_convex(&p, h, up);
        }
    }

    /// Horizontal convex polygon, fan-triangulated (exact even with nearly
    /// collinear vertices, which ear clipping may drop).
    pub fn add_horizontal_convex(&mut self, poly: &[DVec2], h: f64, up: bool) {
        if poly.len() < 3 {
            return;
        }
        let ccw = crate::polygon::signed_area(poly) > 0.0;
        let n = if up { DVec3::Y } else { DVec3::NEG_Y };
        let base = self.vertex_count() as u32;
        for p in poly {
            self.push_vertex(to3(*p, h), n, *p);
        }
        // Plan-CCW triangles face -Y in 3D (see add_horizontal_polygon).
        let flip = ccw == up;
        for i in 1..poly.len() as u32 - 1 {
            let (a, b, c) = (base, base + i, base + i + 1);
            if flip {
                self.indices.extend_from_slice(&[a, c, b]);
            } else {
                self.indices.extend_from_slice(&[a, b, c]);
            }
        }
    }

    fn add_side(&mut self, a: DVec2, b: DVec2, normal: DVec2, bottom: f64, top: f64) {
        let len = a.distance(b);
        if len < 1e-9 {
            return;
        }
        self.add_quad(
            [to3(a, bottom), to3(b, bottom), to3(b, top), to3(a, top)],
            DVec3::new(normal.x, 0.0, normal.y),
            [
                DVec2::new(0.0, bottom),
                DVec2::new(len, bottom),
                DVec2::new(len, top),
                DVec2::new(0.0, top),
            ],
        );
    }

    /// Planar convex 3D polygon, fan triangulated, facing `normal`.
    pub fn add_polygon_3d(&mut self, pts: &[DVec3], normal: DVec3, uvs: &[DVec2]) {
        if pts.len() < 3 {
            return;
        }
        let n = normal.normalize_or_zero();
        let base = self.vertex_count() as u32;
        for (i, p) in pts.iter().enumerate() {
            self.push_vertex(*p, n, uvs.get(i).copied().unwrap_or(DVec2::ZERO));
        }
        for i in 1..pts.len() - 1 {
            let (a, b, c) = (pts[0], pts[i], pts[i + 1]);
            let area = (b - a).cross(c - a);
            if area.length() < 1e-14 {
                continue;
            }
            let (i1, i2) = (base + i as u32, base + i as u32 + 1);
            if area.dot(n) >= 0.0 {
                self.indices.extend_from_slice(&[base, i1, i2]);
            } else {
                self.indices.extend_from_slice(&[base, i2, i1]);
            }
        }
    }

    /// Rotate about the vertical axis by `angle` radians (plan rotation,
    /// clockwise on screen) and translate.
    pub fn rotate_translate(&mut self, angle: f64, offset: DVec3) {
        let (s, c) = angle.sin_cos();
        let rot = |x: f32, z: f32| -> (f32, f32) {
            let (x, z) = (x as f64, z as f64);
            ((x * c - z * s) as f32, (x * s + z * c) as f32)
        };
        for p in self.positions.chunks_mut(3) {
            let (x, z) = rot(p[0], p[2]);
            p[0] = x + offset.x as f32;
            p[1] += offset.y as f32;
            p[2] = z + offset.z as f32;
        }
        for n in self.normals.chunks_mut(3) {
            let (x, z) = rot(n[0], n[2]);
            n[0] = x;
            n[2] = z;
        }
    }

    /// A square-section bar between two 3D points (railings, posts).
    pub fn add_bar(&mut self, a: DVec3, b: DVec3, size: f64) {
        let axis = (b - a).normalize_or_zero();
        if axis == DVec3::ZERO {
            return;
        }
        let helper = if axis.y.abs() < 0.9 {
            DVec3::Y
        } else {
            DVec3::X
        };
        let u = axis.cross(helper).normalize() * (size * 0.5);
        let v = axis.cross(u).normalize() * (size * 0.5);
        let ring = |c: DVec3| [c + u + v, c - u + v, c - u - v, c + u - v];
        let (ra, rb) = (ring(a), ring(b));
        let uv = [DVec2::ZERO, DVec2::X, DVec2::ONE, DVec2::Y];
        for i in 0..4 {
            let j = (i + 1) % 4;
            let mid = (ra[i] + ra[j]) * 0.5 - a;
            self.add_quad([ra[i], ra[j], rb[j], rb[i]], mid.normalize(), uv);
        }
        self.add_quad([ra[0], ra[1], ra[2], ra[3]], -axis, uv);
        self.add_quad([rb[0], rb[1], rb[2], rb[3]], axis, uv);
    }

    /// Extrude a polygon with holes (e.g. a slab with a stairwell).
    pub fn add_prism_with_holes(
        &mut self,
        outer: &[DVec2],
        holes: &[Vec<DVec2>],
        bottom: f64,
        top: f64,
    ) {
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
            let mut out = if ccw {
                DVec2::new(d.y, -d.x)
            } else {
                DVec2::new(-d.y, d.x)
            } / len;
            if inward {
                out = -out;
            }
            self.add_quad(
                [to3(a, bottom), to3(b, bottom), to3(b, top), to3(a, top)],
                DVec3::new(out.x, 0.0, out.y),
                [
                    DVec2::new(u, bottom),
                    DVec2::new(u + len, bottom),
                    DVec2::new(u + len, top),
                    DVec2::new(u, top),
                ],
            );
            u += len;
        }
    }

    /// Axis-aligned-in-wall-space box: centred at plan point `c`, extending
    /// `half_len` along `dir`, `half_depth` across it, from `bottom` to `top`.
    pub fn add_oriented_box(
        &mut self,
        c: DVec2,
        dir: DVec2,
        half_len: f64,
        half_depth: f64,
        bottom: f64,
        top: f64,
    ) {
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

    /// Enclosed volume (divergence theorem). Positive iff the mesh is made
    /// of closed, outward-wound solids.
    pub fn volume(&self) -> f64 {
        let p = |i: u32| {
            let i = i as usize * 3;
            DVec3::new(
                self.positions[i] as f64,
                self.positions[i + 1] as f64,
                self.positions[i + 2] as f64,
            )
        };
        self.indices
            .chunks(3)
            .map(|t| p(t[0]).dot(p(t[1]).cross(p(t[2]))) / 6.0)
            .sum()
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

    #[test]
    fn binary_encoding_round_trips_buffers() {
        let mut m = Mesh::default();
        m.add_prism(&[DVec2::ZERO, DVec2::X, DVec2::Y], 0.0, 1.0);
        let wrapped = vec![("a", m.clone()), ("b", Mesh::default())];
        let bytes = encode_binary(&wrapped).unwrap();
        let n = u32::from_le_bytes(bytes[0..4].try_into().unwrap()) as usize;
        let json: serde_json::Value = serde_json::from_slice(&bytes[4..4 + n]).unwrap();
        let base = (4 + n).div_ceil(4) * 4;
        let d = json[0][1]["$bin"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_u64().unwrap() as usize)
            .collect::<Vec<_>>();
        assert_eq!(d[1], m.positions.len());
        let f = |i: usize| {
            f32::from_le_bytes(
                bytes[base + d[0] + i * 4..base + d[0] + i * 4 + 4]
                    .try_into()
                    .unwrap(),
            )
        };
        assert_eq!((0..d[1]).map(f).collect::<Vec<_>>(), m.positions);
        let idx_start = d[0] + (d[1] + d[2] + d[3]) * 4;
        let first = u32::from_le_bytes(
            bytes[base + idx_start..base + idx_start + 4]
                .try_into()
                .unwrap(),
        );
        assert_eq!(first, m.indices[0]);
        // Outside the encoder meshes stay plain JSON.
        assert!(serde_json::to_string(&m).unwrap().contains("\"positions\""));
    }

    /// Signed volume via divergence theorem: positive iff the mesh is closed
    /// and consistently wound outward.
    pub fn signed_volume(m: &Mesh) -> f64 {
        let p = |i: u32| {
            let i = i as usize * 3;
            DVec3::new(
                m.positions[i] as f64,
                m.positions[i + 1] as f64,
                m.positions[i + 2] as f64,
            )
        };
        m.indices
            .chunks(3)
            .map(|t| p(t[0]).dot(p(t[1]).cross(p(t[2]))) / 6.0)
            .sum()
    }

    #[test]
    fn prism_minus_touching_cut_is_closed() {
        let sq = [
            DVec2::new(0.0, 0.0),
            DVec2::new(4.0, 0.0),
            DVec2::new(4.0, 4.0),
            DVec2::new(0.0, 4.0),
        ];
        // Cut flush with the left edge (stair against a wall) and one overhanging it.
        for cut in [
            vec![
                DVec2::new(0.0, 1.0),
                DVec2::new(1.0, 1.0),
                DVec2::new(1.0, 3.0),
                DVec2::new(0.0, 3.0),
            ],
            vec![
                DVec2::new(-0.5, 1.0),
                DVec2::new(1.0, 1.0),
                DVec2::new(1.0, 3.0),
                DVec2::new(-0.5, 3.0),
            ],
        ] {
            let mut m = Mesh::default();
            m.add_prism_minus(&sq, &[cut], 0.0, 0.5);
            assert!(
                (signed_volume(&m) - (16.0 - 2.0) * 0.5).abs() < 1e-6,
                "{}",
                signed_volume(&m)
            );
        }
    }

    #[test]
    fn bar_volume() {
        let mut m = Mesh::default();
        m.add_bar(DVec3::ZERO, DVec3::new(0.0, 0.0, 2.0), 0.1);
        assert!(
            (signed_volume(&m) - 0.02).abs() < 1e-6,
            "{}",
            signed_volume(&m)
        );
    }

    #[test]
    fn prism_with_hole_volume() {
        let sq = [
            DVec2::new(0.0, 0.0),
            DVec2::new(4.0, 0.0),
            DVec2::new(4.0, 4.0),
            DVec2::new(0.0, 4.0),
        ];
        let hole = vec![
            DVec2::new(1.0, 1.0),
            DVec2::new(2.0, 1.0),
            DVec2::new(2.0, 3.0),
            DVec2::new(1.0, 3.0),
        ];
        let mut m = Mesh::default();
        m.add_prism_with_holes(&sq, &[hole], 0.0, 0.5);
        assert!(
            (signed_volume(&m) - (16.0 - 2.0) * 0.5).abs() < 1e-6,
            "{}",
            signed_volume(&m)
        );
    }

    #[test]
    fn prism_volume_is_positive_and_correct() {
        let sq = [
            DVec2::new(0.0, 0.0),
            DVec2::new(2.0, 0.0),
            DVec2::new(2.0, 3.0),
            DVec2::new(0.0, 3.0),
        ];
        let mut m = Mesh::default();
        m.add_prism(&sq, 0.0, 0.5);
        assert!(
            (signed_volume(&m) - 3.0).abs() < 1e-6,
            "{}",
            signed_volume(&m)
        );
        let mut m2 = Mesh::default();
        let mut rev = sq;
        rev.reverse();
        m2.add_prism(&rev, 0.0, 0.5);
        assert!((signed_volume(&m2) - 3.0).abs() < 1e-6);
    }
}
