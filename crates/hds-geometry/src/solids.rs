//! A small kit of solids (boxes, cylinders, cones, balls, beams) used to build
//! furniture and exterior structures, sorted into material slots.
//!
//! Local frame: plan `(x, y)` with +y towards the front of an object, height
//! `z` upwards; meshes map `(x, y, z)` to 3D `(x, z, y)`. Every solid that is
//! visible from above also records its plan outline, so the 2D symbol of an
//! object is always the top view of its 3D model.
use crate::mesh::Mesh;
use crate::{to3, DVec2, DVec3};

/// Number of segments used for round solids.
pub const ROUND_SEGMENTS: usize = 20;

/// Plan symbol: polylines in the local plan frame (`closed` polygons repeat
/// nothing; the flag says whether to close them).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Symbol {
    pub closed: Vec<Vec<DVec2>>,
    pub open: Vec<Vec<DVec2>>,
}

/// Collision volume of one solid: a convex plan outline between two
/// heights (local frame). Hidden solids have parts too.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    pub hull: Vec<DVec2>,
    pub z0: f64,
    pub z1: f64,
}

/// Meshes per slot plus the plan symbol and the collision parts.
pub struct Kit {
    pub meshes: Vec<Mesh>,
    pub symbol: Symbol,
    pub parts: Vec<Part>,
    /// When false, solids are not added to the plan symbol (legs, parts
    /// hidden under a top, …).
    pub plan: bool,
}

pub fn rect(x0: f64, x1: f64, y0: f64, y1: f64) -> Vec<DVec2> {
    vec![
        DVec2::new(x0, y0),
        DVec2::new(x1, y0),
        DVec2::new(x1, y1),
        DVec2::new(x0, y1),
    ]
}

/// Ellipse polygon (positive signed area).
pub fn ellipse(c: DVec2, rx: f64, ry: f64, n: usize) -> Vec<DVec2> {
    (0..n)
        .map(|i| {
            let t = i as f64 / n as f64 * std::f64::consts::TAU;
            c + DVec2::new(rx * t.cos(), ry * t.sin())
        })
        .collect()
}

impl Kit {
    pub fn new(slots: usize) -> Self {
        Self {
            meshes: (0..slots).map(|_| Mesh::default()).collect(),
            symbol: Symbol::default(),
            parts: Vec::new(),
            plan: true,
        }
    }

    fn part(&mut self, pts: &[DVec2], z0: f64, z1: f64) {
        let hull = convex_hull(pts);
        if hull.len() >= 3 && z1 > z0 {
            self.parts.push(Part { hull, z0, z1 });
        }
    }

    fn record(&mut self, poly: Vec<DVec2>) {
        if self.plan {
            self.symbol.closed.push(poly);
        }
    }

    /// Run `f` without recording plan outlines.
    pub fn hidden(&mut self, f: impl FnOnce(&mut Kit)) {
        let prev = self.plan;
        self.plan = false;
        f(self);
        self.plan = prev;
    }

    /// Add an open polyline to the plan symbol only.
    pub fn line(&mut self, pts: Vec<DVec2>) {
        self.symbol.open.push(pts);
    }

    /// Vertical prism over a plan polygon.
    pub fn prism(&mut self, slot: usize, poly: Vec<DVec2>, z0: f64, z1: f64) {
        if z1 - z0 < 1e-6 || poly.len() < 3 {
            return;
        }
        self.meshes[slot].add_prism(&poly, z0, z1);
        self.part(&poly, z0, z1);
        self.record(poly);
    }

    /// Axis-aligned box.
    #[allow(clippy::too_many_arguments)]
    pub fn bx(&mut self, slot: usize, x0: f64, x1: f64, y0: f64, y1: f64, z0: f64, z1: f64) {
        if x1 - x0 < 1e-6 || y1 - y0 < 1e-6 {
            return;
        }
        self.prism(slot, rect(x0, x1, y0, y1), z0, z1);
    }

    /// Box centred on `c`, oriented along `dir` in plan.
    #[allow(clippy::too_many_arguments)]
    pub fn obox(
        &mut self,
        slot: usize,
        c: DVec2,
        dir: DVec2,
        half_len: f64,
        half_w: f64,
        z0: f64,
        z1: f64,
    ) {
        let d = dir.normalize_or_zero();
        let n = DVec2::new(-d.y, d.x);
        let poly = vec![
            c - d * half_len - n * half_w,
            c + d * half_len - n * half_w,
            c + d * half_len + n * half_w,
            c - d * half_len + n * half_w,
        ];
        // Keep a positive orientation for the symbol.
        let poly = if crate::polygon::signed_area(&poly) < 0.0 {
            poly.into_iter().rev().collect()
        } else {
            poly
        };
        self.prism(slot, poly, z0, z1);
    }

    /// Vertical cylinder.
    pub fn cyl(&mut self, slot: usize, c: DVec2, r: f64, z0: f64, z1: f64) {
        self.prism(slot, ellipse(c, r, r, ROUND_SEGMENTS), z0, z1);
    }

    /// Elliptic cylinder.
    pub fn ecyl(&mut self, slot: usize, c: DVec2, rx: f64, ry: f64, z0: f64, z1: f64) {
        self.prism(slot, ellipse(c, rx, ry, ROUND_SEGMENTS), z0, z1);
    }

    /// Truncated cone between radius `r0` at `z0` and `r1` at `z1`, with caps.
    pub fn frustum(&mut self, slot: usize, c: DVec2, r0: f64, r1: f64, z0: f64, z1: f64) {
        self.frustum_raw(slot, c, r0, r1, z0, z1, true);
        let outline = ellipse(c, r0.max(r1), r0.max(r1), ROUND_SEGMENTS);
        self.part(&outline, z0, z1);
        self.record(outline);
    }

    #[allow(clippy::too_many_arguments)]
    fn frustum_raw(
        &mut self,
        slot: usize,
        c: DVec2,
        r0: f64,
        r1: f64,
        z0: f64,
        z1: f64,
        caps: bool,
    ) {
        let n = ROUND_SEGMENTS;
        let m = &mut self.meshes[slot];
        let dz = z1 - z0;
        if dz <= 1e-9 {
            return;
        }
        for i in 0..n {
            let (t0, t1) = (
                i as f64 / n as f64 * std::f64::consts::TAU,
                (i + 1) as f64 / n as f64 * std::f64::consts::TAU,
            );
            let dir = |t: f64| DVec2::new(t.cos(), t.sin());
            let tm = (t0 + t1) * 0.5;
            let normal = DVec3::new(tm.cos() * dz, r0 - r1, tm.sin() * dz);
            let q = [
                to3(c + dir(t0) * r0, z0),
                to3(c + dir(t1) * r0, z0),
                to3(c + dir(t1) * r1, z1),
                to3(c + dir(t0) * r1, z1),
            ];
            let uv = [
                DVec2::new(t0 * r0, z0),
                DVec2::new(t1 * r0, z0),
                DVec2::new(t1 * r1, z1),
                DVec2::new(t0 * r1, z1),
            ];
            if r1 < 1e-9 || r0 < 1e-9 {
                // Cone tip: one triangle (a degenerate quad would be skipped).
                let pts = if r1 < 1e-9 {
                    [q[0], q[1], q[2]]
                } else {
                    [q[0], q[1], q[3]]
                };
                m.add_polygon_3d(&pts, normal, &uv[..3]);
            } else {
                m.add_quad(q, normal, uv);
            }
        }
        if caps {
            if r1 > 1e-9 {
                m.add_horizontal_polygon(&ellipse(c, r1, r1, n), z1, true);
            }
            if r0 > 1e-9 {
                m.add_horizontal_polygon(&ellipse(c, r0, r0, n), z0, false);
            }
        }
    }

    /// Low-poly ball with centre `(c, z)` and radius `r`.
    pub fn ball(&mut self, slot: usize, c: DVec2, z: f64, r: f64) {
        let bands = 8;
        for i in 0..bands {
            let a0 = -std::f64::consts::FRAC_PI_2 + std::f64::consts::PI * i as f64 / bands as f64;
            let a1 =
                -std::f64::consts::FRAC_PI_2 + std::f64::consts::PI * (i + 1) as f64 / bands as f64;
            self.frustum_raw(
                slot,
                c,
                r * a0.cos(),
                r * a1.cos(),
                z + r * a0.sin(),
                z + r * a1.sin(),
                false,
            );
        }
        let outline = ellipse(c, r, r, ROUND_SEGMENTS);
        self.part(&outline, z - r, z + r);
        self.record(outline);
    }

    /// Straight beam from `a` to `b` (local `(x, y, z)` points) with a
    /// rectangular section: `width` across (horizontal), `thick` the other way.
    pub fn beam(&mut self, slot: usize, a: DVec3, b: DVec3, width: f64, thick: f64) {
        let p = |v: DVec3| DVec3::new(v.x, v.z, v.y); // local → mesh
        let (a, b) = (p(a), p(b));
        let axis = (b - a).normalize_or_zero();
        if axis == DVec3::ZERO {
            return;
        }
        let helper = if axis.y.abs() < 0.95 {
            DVec3::Y
        } else {
            DVec3::X
        };
        let u = axis.cross(helper).normalize() * (width * 0.5);
        let v = axis.cross(u).normalize() * (thick * 0.5);
        let ring = |c: DVec3| [c + u + v, c - u + v, c - u - v, c + u - v];
        let (ra, rb) = (ring(a), ring(b));
        let uv = [DVec2::ZERO, DVec2::X, DVec2::ONE, DVec2::Y];
        let m = &mut self.meshes[slot];
        for i in 0..4 {
            let j = (i + 1) % 4;
            let mid = (ra[i] + ra[j]) * 0.5 - a;
            m.add_quad([ra[i], ra[j], rb[j], rb[i]], mid.normalize(), uv);
        }
        m.add_quad([ra[0], ra[1], ra[2], ra[3]], -axis, uv);
        m.add_quad([rb[0], rb[1], rb[2], rb[3]], axis, uv);
        // Plan outline: hull of the projected corners.
        let pts: Vec<DVec2> = ra
            .iter()
            .chain(rb.iter())
            .map(|q| DVec2::new(q.x, q.z))
            .collect();
        let (lo, hi) = ra
            .iter()
            .chain(rb.iter())
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), q| {
                (lo.min(q.y), hi.max(q.y))
            });
        self.part(&pts, lo, hi);
        let hull = convex_hull(&pts);
        if hull.len() >= 3 && crate::polygon::area(&hull) > 1e-6 {
            self.record(hull);
        }
    }

    /// Board cut to a convex profile standing upright: `profile` points are
    /// `(u, z)` with `u` measured along `dir` from `c`; the board is
    /// `2 * half_thick` thick across `dir` (pointed pickets, gables).
    pub fn profile(
        &mut self,
        slot: usize,
        c: DVec2,
        dir: DVec2,
        profile: &[DVec2],
        half_thick: f64,
    ) {
        if profile.len() < 3 {
            return;
        }
        let d = dir.normalize_or_zero();
        let n = DVec2::new(-d.y, d.x);
        // Counter-clockwise in (u, z) so side normals point outwards.
        let prof: Vec<DVec2> = if crate::polygon::signed_area(profile) < 0.0 {
            profile.iter().rev().copied().collect()
        } else {
            profile.to_vec()
        };
        let at = |q: DVec2, s: f64| to3(c + d * q.x + n * (s * half_thick), q.y);
        let front: Vec<DVec3> = prof.iter().map(|q| at(*q, 1.0)).collect();
        let back: Vec<DVec3> = prof.iter().map(|q| at(*q, -1.0)).collect();
        let uvs: Vec<DVec2> = prof.clone();
        let n3 = to3(n, 0.0);
        let m = &mut self.meshes[slot];
        m.add_polygon_3d(&front, n3, &uvs);
        m.add_polygon_3d(&back, -n3, &uvs);
        for i in 0..prof.len() {
            let j = (i + 1) % prof.len();
            let e = prof[j] - prof[i];
            // Outward normal of the edge in (u, z), mapped to 3D.
            let out = DVec2::new(e.y, -e.x);
            let normal = to3(d * out.x, out.y);
            let len = e.length();
            m.add_quad(
                [front[i], front[j], back[j], back[i]],
                normal,
                [
                    DVec2::ZERO,
                    DVec2::new(len, 0.0),
                    DVec2::new(len, 2.0 * half_thick),
                    DVec2::new(0.0, 2.0 * half_thick),
                ],
            );
        }
        let (u0, u1) = prof
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), q| {
                (a.min(q.x), b.max(q.x))
            });
        let (z0, z1) = prof
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), q| {
                (a.min(q.y), b.max(q.y))
            });
        let foot = vec![
            c + d * u0 - n * half_thick,
            c + d * u1 - n * half_thick,
            c + d * u1 + n * half_thick,
            c + d * u0 + n * half_thick,
        ];
        self.part(&foot, z0, z1);
        let foot = if crate::polygon::signed_area(&foot) < 0.0 {
            foot.into_iter().rev().collect()
        } else {
            foot
        };
        self.record(foot);
    }

    /// Thin slab between four 3D corners (sloped canopies, lounger backs).
    pub fn quad_slab(&mut self, slot: usize, corners: [DVec3; 4], thick: f64) {
        let p = |v: DVec3| DVec3::new(v.x, v.z, v.y);
        let c: Vec<DVec3> = corners.iter().map(|v| p(*v)).collect();
        let mut n = (c[1] - c[0]).cross(c[3] - c[0]).normalize_or_zero();
        if n.y < 0.0 {
            n = -n;
        }
        let top: Vec<DVec3> = c.iter().map(|v| *v + n * thick).collect();
        let uv = [DVec2::ZERO, DVec2::X, DVec2::ONE, DVec2::Y];
        let m = &mut self.meshes[slot];
        m.add_quad([top[0], top[1], top[2], top[3]], n, uv);
        m.add_quad([c[0], c[1], c[2], c[3]], -n, uv);
        for i in 0..4 {
            let j = (i + 1) % 4;
            let mid = (c[i] + c[j]) * 0.5 - (c[0] + c[2]) * 0.5;
            let side = mid - n * mid.dot(n);
            m.add_quad([c[i], c[j], top[j], top[i]], side.normalize_or_zero(), uv);
        }
        let pts: Vec<DVec2> = c
            .iter()
            .chain(top.iter())
            .map(|q| DVec2::new(q.x, q.z))
            .collect();
        let (lo, hi) = c
            .iter()
            .chain(top.iter())
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), q| {
                (lo.min(q.y), hi.max(q.y))
            });
        self.part(&pts, lo, hi);
        let hull = convex_hull(&pts);
        if hull.len() >= 3 {
            self.record(hull);
        }
    }
}

/// Convex hull (positive orientation), monotone chain.
pub fn convex_hull(pts: &[DVec2]) -> Vec<DVec2> {
    let mut p: Vec<DVec2> = pts.to_vec();
    p.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    p.dedup_by(|a, b| a.distance(*b) < 1e-9);
    if p.len() < 3 {
        return p;
    }
    let cross = |o: DVec2, a: DVec2, b: DVec2| (a - o).perp_dot(b - o);
    let mut lower: Vec<DVec2> = Vec::new();
    for &q in &p {
        while lower.len() >= 2 && cross(lower[lower.len() - 2], lower[lower.len() - 1], q) <= 0.0 {
            lower.pop();
        }
        lower.push(q);
    }
    let mut upper: Vec<DVec2> = Vec::new();
    for &q in p.iter().rev() {
        while upper.len() >= 2 && cross(upper[upper.len() - 2], upper[upper.len() - 1], q) <= 0.0 {
            upper.pop();
        }
        upper.push(q);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hull_of_square_with_inner_point() {
        let h = convex_hull(&[
            DVec2::ZERO,
            DVec2::X,
            DVec2::ONE,
            DVec2::Y,
            DVec2::splat(0.5),
        ]);
        assert_eq!(h.len(), 4);
        assert!(crate::polygon::signed_area(&h) > 0.0);
    }

    #[test]
    fn solids_have_expected_bounds_and_symbols() {
        let mut k = Kit::new(1);
        k.cyl(0, DVec2::ZERO, 0.5, 0.0, 1.0);
        k.hidden(|k| k.bx(0, 1.0, 2.0, 0.0, 1.0, 0.0, 0.5));
        k.ball(0, DVec2::new(0.0, 3.0), 1.0, 0.5);
        k.frustum(0, DVec2::new(3.0, 0.0), 0.4, 0.0, 0.0, 1.0);
        let (min, max) = k.meshes[0].bounds().unwrap();
        assert!((min.y - 0.0).abs() < 1e-6 && (max.y - 1.5).abs() < 1e-3);
        assert!((max.x - 3.4).abs() < 1e-3);
        assert_eq!(
            k.symbol.closed.len(),
            3,
            "the hidden box is not on the plan"
        );
        // An upright pointed board is closed and its tip reaches the top.
        let mut b = Kit::new(1);
        let prof = [
            DVec2::new(-0.05, 0.0),
            DVec2::new(0.05, 0.0),
            DVec2::new(0.05, 0.9),
            DVec2::new(0.0, 1.0),
            DVec2::new(-0.05, 0.9),
        ];
        b.profile(0, DVec2::ZERO, DVec2::new(1.0, 1.0), &prof, 0.01);
        let (lo, hi) = b.meshes[0].bounds().unwrap();
        assert!((hi.y - 1.0).abs() < 1e-6 && lo.y.abs() < 1e-6);
        let expected = (0.1 * 0.9 + 0.5 * 0.1 * 0.1) * 0.02;
        assert!(
            (b.meshes[0].volume() - expected).abs() < 1e-6,
            "{}",
            b.meshes[0].volume()
        );
        assert_eq!(b.parts.len(), 1);
        // Every solid, hidden or not, has a collision part.
        assert_eq!(k.parts.len(), 4);
        let hidden = &k.parts[1];
        assert!((hidden.z1 - 0.5).abs() < 1e-9 && hidden.hull.len() == 4);
        let ball = &k.parts[2];
        assert!((ball.z0 - 0.5).abs() < 1e-9 && (ball.z1 - 1.5).abs() < 1e-9);
        // Closed solids enclose positive volume.
        assert!(k.meshes[0].volume() > 0.5);
    }
}
