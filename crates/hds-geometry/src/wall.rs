//! Wall joins (mitred footprints) and wall extrusion with openings.
//!
//! A wall is a centreline segment with a thickness. Where several wall
//! endpoints meet at a node, each pair of angularly adjacent walls shares a
//! corner point computed by intersecting their offset side lines. This yields
//! clean L-, T- (at endpoints), Y- and X-junctions for any number of walls.
use glam::{DVec2, DVec3};
use serde::{Deserialize, Serialize};

use crate::mesh::Mesh;
use crate::segment::{line_intersection, perp};
use crate::to3;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WallSeg {
    pub start: DVec2,
    pub end: DVec2,
    pub thickness: f64,
}

impl WallSeg {
    pub fn length(&self) -> f64 {
        self.start.distance(self.end)
    }
    pub fn dir(&self) -> DVec2 {
        (self.end - self.start).normalize_or_zero()
    }
    /// Left normal (`perp(dir)`).
    pub fn normal(&self) -> DVec2 {
        perp(self.dir())
    }
}

/// The four plan corners of a joined wall.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Footprint {
    pub start_left: DVec2,
    pub end_left: DVec2,
    pub end_right: DVec2,
    pub start_right: DVec2,
}

impl Footprint {
    pub fn polygon(&self) -> [DVec2; 4] {
        [
            self.start_left,
            self.end_left,
            self.end_right,
            self.start_right,
        ]
    }
    fn square(w: &WallSeg) -> Self {
        let h = w.normal() * (w.thickness * 0.5);
        Footprint {
            start_left: w.start + h,
            end_left: w.end + h,
            end_right: w.end - h,
            start_right: w.start - h,
        }
    }
}

/// Compute mitred footprints for all walls. `eps` is the node merge distance.
pub fn compute_footprints(walls: &[WallSeg], eps: f64) -> Vec<Footprint> {
    let mut fps: Vec<Footprint> = walls.iter().map(Footprint::square).collect();
    // Node clustering: (position, [(wall index, is_start)]).
    let mut nodes: Vec<(DVec2, Vec<(usize, bool)>)> = Vec::new();
    for (i, w) in walls.iter().enumerate() {
        if w.length() < eps {
            continue;
        }
        for (p, is_start) in [(w.start, true), (w.end, false)] {
            match nodes.iter_mut().find(|(q, _)| q.distance(p) <= eps) {
                Some((_, v)) => v.push((i, is_start)),
                None => nodes.push((p, vec![(i, is_start)])),
            }
        }
    }
    for (p, incident) in nodes {
        if incident.len() < 2 {
            continue;
        }
        // Outgoing direction of each wall from this node, sorted CCW.
        let mut rays: Vec<(f64, usize, bool, DVec2, f64)> = incident
            .iter()
            .map(|&(i, s)| {
                let u = if s { walls[i].dir() } else { -walls[i].dir() };
                (u.y.atan2(u.x), i, s, u, walls[i].thickness * 0.5)
            })
            .collect();
        rays.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        let m = rays.len();
        let max_t = rays.iter().map(|r| r.4).fold(0.0, f64::max) * 2.0;
        for k in 0..m {
            let (_, i, si, ui, hi) = rays[k];
            let (_, j, sj, uj, hj) = rays[(k + 1) % m];
            // Wall i's left side (w.r.t. its outgoing ray) meets wall j's right side.
            let li = p + perp(ui) * hi;
            let rj = p - perp(uj) * hj;
            let corner = match line_intersection(li, ui, rj, uj) {
                Some(c) if c.distance(p) <= 4.0 * max_t.max(1e-6) => c,
                // Parallel / near-reflex: square-off at the node.
                _ => li,
            };
            let corner_j = if corner == li { rj } else { corner };
            // Map "left of outgoing ray" back to wall left/right sides.
            if si {
                fps[i].start_left = corner
            } else {
                fps[i].end_right = corner
            }
            if sj {
                fps[j].start_right = corner_j
            } else {
                fps[j].end_left = corner_j
            }
        }
    }
    fps
}

/// A rectangular hole through a wall, in wall-local coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct OpeningCut {
    /// Distance of the opening centre from the wall start along the centreline.
    pub center: f64,
    pub width: f64,
    /// Bottom of the hole above the wall base.
    pub sill: f64,
    pub height: f64,
}

impl OpeningCut {
    pub fn u0(&self) -> f64 {
        self.center - self.width * 0.5
    }
    pub fn u1(&self) -> f64 {
        self.center + self.width * 0.5
    }
    pub fn top(&self) -> f64 {
        self.sill + self.height
    }
}

/// Extrude a wall into `mesh` from `base` to `base + height`, cutting openings.
pub fn extrude_wall(
    w: &WallSeg,
    fp: &Footprint,
    base: f64,
    height: f64,
    openings: &[OpeningCut],
    mesh: &mut Mesh,
) {
    let mut left = Mesh::default();
    let mut right = Mesh::default();
    extrude_wall_split(w, fp, base, height, openings, &mut left, &mut right, mesh);
    mesh.append(&left);
    mesh.append(&right);
}

/// Like [`extrude_wall`] but writes the left face, right face and everything
/// else (top, bottom, caps, reveals) into separate meshes so each side of a
/// wall can carry its own finish.
#[allow(clippy::too_many_arguments)]
pub fn extrude_wall_split(
    w: &WallSeg,
    fp: &Footprint,
    base: f64,
    height: f64,
    openings: &[OpeningCut],
    left_mesh: &mut Mesh,
    right_mesh: &mut Mesh,
    mesh: &mut Mesh,
) {
    let len = w.length();
    if len < 1e-6 || height <= 0.0 {
        return;
    }
    let d = w.dir();
    let n = w.normal();
    let half = n * (w.thickness * 0.5);
    let u_of = |p: DVec2| (p - w.start).dot(d);
    let cuts: Vec<OpeningCut> = openings
        .iter()
        .filter_map(|o| {
            let u0 = o.u0().max(0.0);
            let u1 = o.u1().min(len);
            let sill = o.sill.max(0.0);
            let top = o.top().min(height);
            (u1 - u0 > 1e-6 && top - sill > 1e-6).then_some(OpeningCut {
                center: (u0 + u1) * 0.5,
                width: u1 - u0,
                sill,
                height: top - sill,
            })
        })
        .collect();

    let up = |p: DVec2, v: f64| to3(p, base + v);
    for (side_sign, a, b) in [
        (1.0, fp.start_left, fp.end_left),
        (-1.0, fp.start_right, fp.end_right),
    ] {
        let (ua, ub) = (u_of(a), u_of(b));
        let mut breaks = vec![ua, ub];
        for c in &cuts {
            breaks.extend([c.u0(), c.u1()]);
        }
        breaks.retain(|u| *u >= ua - 1e-9 && *u <= ub + 1e-9);
        breaks.sort_by(|x, y| x.partial_cmp(y).unwrap());
        breaks.dedup_by(|x, y| (*x - *y).abs() < 1e-9);
        let normal = DVec3::new(n.x, 0.0, n.y) * side_sign;
        let side_mesh: &mut Mesh = if side_sign > 0.0 {
            &mut *left_mesh
        } else {
            &mut *right_mesh
        };
        let at = |u: f64| w.start + d * u + half * side_sign;
        for win in breaks.windows(2) {
            let (u0, u1) = (win[0], win[1]);
            let mid = (u0 + u1) * 0.5;
            // Solid vertical spans = [0, h] minus holes covering this interval.
            let mut holes: Vec<(f64, f64)> = cuts
                .iter()
                .filter(|c| c.u0() < mid && mid < c.u1())
                .map(|c| (c.sill, c.top()))
                .collect();
            holes.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap());
            let mut v = 0.0;
            let mut spans = Vec::new();
            for (h0, h1) in holes {
                if h0 > v {
                    spans.push((v, h0));
                }
                v = v.max(h1);
            }
            if v < height {
                spans.push((v, height));
            }
            for (v0, v1) in spans {
                let (p0, p1) = (at(u0), at(u1));
                side_mesh.add_quad(
                    [up(p0, v0), up(p1, v0), up(p1, v1), up(p0, v1)],
                    normal,
                    [
                        DVec2::new(u0, v0),
                        DVec2::new(u1, v0),
                        DVec2::new(u1, v1),
                        DVec2::new(u0, v1),
                    ],
                );
            }
        }
    }

    // Reveals (jambs, head, sill) inside each opening.
    for c in &cuts {
        let l = |u: f64| w.start + d * u + half;
        let r = |u: f64| w.start + d * u - half;
        let t = w.thickness;
        let (u0, u1, s, top) = (c.u0(), c.u1(), c.sill, c.top());
        let dn = DVec3::new(d.x, 0.0, d.y);
        mesh.add_quad(
            [up(r(u0), s), up(l(u0), s), up(l(u0), top), up(r(u0), top)],
            dn,
            [
                DVec2::new(0.0, s),
                DVec2::new(t, s),
                DVec2::new(t, top),
                DVec2::new(0.0, top),
            ],
        );
        mesh.add_quad(
            [up(r(u1), s), up(l(u1), s), up(l(u1), top), up(r(u1), top)],
            -dn,
            [
                DVec2::new(0.0, s),
                DVec2::new(t, s),
                DVec2::new(t, top),
                DVec2::new(0.0, top),
            ],
        );
        if top < height - 1e-9 {
            mesh.add_quad(
                [
                    up(r(u0), top),
                    up(r(u1), top),
                    up(l(u1), top),
                    up(l(u0), top),
                ],
                DVec3::NEG_Y,
                [
                    DVec2::new(u0, 0.0),
                    DVec2::new(u1, 0.0),
                    DVec2::new(u1, t),
                    DVec2::new(u0, t),
                ],
            );
        }
        if s > 1e-9 {
            mesh.add_quad(
                [up(r(u0), s), up(r(u1), s), up(l(u1), s), up(l(u0), s)],
                DVec3::Y,
                [
                    DVec2::new(u0, 0.0),
                    DVec2::new(u1, 0.0),
                    DVec2::new(u1, t),
                    DVec2::new(u0, t),
                ],
            );
        }
    }

    // Top, bottom and end caps.
    let poly = fp.polygon();
    mesh.add_horizontal_polygon(&poly, base + height, true);
    // Bottom face, excluding floor-level openings (doors).
    let mut gaps: Vec<(f64, f64)> = cuts
        .iter()
        .filter(|c| c.sill <= 1e-9)
        .map(|c| (c.u0(), c.u1()))
        .collect();
    gaps.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap());
    let mut lo = f64::NEG_INFINITY;
    for (g0, g1) in gaps
        .iter()
        .copied()
        .chain(std::iter::once((f64::INFINITY, f64::INFINITY)))
    {
        if g0 > lo {
            let piece = clip_u(&poly, w.start, d, lo, g0);
            if piece.len() >= 3 {
                mesh.add_horizontal_polygon(&piece, base, false);
            }
        }
        lo = lo.max(g1);
    }
    let dn = DVec3::new(d.x, 0.0, d.y);
    let cap = |a: DVec2, b: DVec2| [up(a, 0.0), up(b, 0.0), up(b, height), up(a, height)];
    let tl = |a: DVec2, b: DVec2| {
        let l = a.distance(b);
        [
            DVec2::new(0.0, 0.0),
            DVec2::new(l, 0.0),
            DVec2::new(l, height),
            DVec2::new(0.0, height),
        ]
    };
    mesh.add_quad(
        cap(fp.start_right, fp.start_left),
        -dn,
        tl(fp.start_right, fp.start_left),
    );
    mesh.add_quad(
        cap(fp.end_left, fp.end_right),
        dn,
        tl(fp.end_left, fp.end_right),
    );
}

/// Clip a convex plan polygon to the slab `umin <= (p - origin)·dir <= umax`.
fn clip_u(poly: &[DVec2], origin: DVec2, dir: DVec2, umin: f64, umax: f64) -> Vec<DVec2> {
    let mut pts = poly.to_vec();
    for (sign, bound) in [(1.0, umin), (-1.0, umax)] {
        if !bound.is_finite() {
            continue;
        }
        let f = |p: DVec2| sign * ((p - origin).dot(dir) - bound);
        let mut out = Vec::new();
        for i in 0..pts.len() {
            let a = pts[i];
            let b = pts[(i + 1) % pts.len()];
            let (fa, fb) = (f(a), f(b));
            if fa >= 0.0 {
                out.push(a);
            }
            if (fa >= 0.0) != (fb >= 0.0) {
                out.push(a + (b - a) * (fa / (fa - fb)));
            }
        }
        pts = out;
    }
    pts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seg(a: (f64, f64), b: (f64, f64), t: f64) -> WallSeg {
        WallSeg {
            start: DVec2::new(a.0, a.1),
            end: DVec2::new(b.0, b.1),
            thickness: t,
        }
    }

    fn close(a: DVec2, b: DVec2) -> bool {
        a.distance(b) < 1e-9
    }

    #[test]
    fn free_wall_is_rectangle() {
        let w = seg((0.0, 0.0), (4.0, 0.0), 0.2);
        let fp = compute_footprints(&[w], 1e-4)[0];
        assert!(close(fp.start_left, DVec2::new(0.0, 0.1)));
        assert!(close(fp.end_right, DVec2::new(4.0, -0.1)));
    }

    #[test]
    fn l_corner_is_mitred() {
        // Walls (0,0)->(4,0) and (4,0)->(4,3), thickness 0.2.
        let ws = [
            seg((0.0, 0.0), (4.0, 0.0), 0.2),
            seg((4.0, 0.0), (4.0, 3.0), 0.2),
        ];
        let fps = compute_footprints(&ws, 1e-4);
        // Inner corner on the left (+y) side, outer corner on the right (-y).
        assert!(close(fps[0].end_left, DVec2::new(3.9, 0.1)), "{:?}", fps[0]);
        assert!(
            close(fps[0].end_right, DVec2::new(4.1, -0.1)),
            "{:?}",
            fps[0]
        );
        assert!(
            close(fps[1].start_left, DVec2::new(3.9, 0.1)),
            "{:?}",
            fps[1]
        );
        assert!(
            close(fps[1].start_right, DVec2::new(4.1, -0.1)),
            "{:?}",
            fps[1]
        );
    }

    #[test]
    fn collinear_walls_meet_flush() {
        let ws = [
            seg((0.0, 0.0), (2.0, 0.0), 0.2),
            seg((2.0, 0.0), (5.0, 0.0), 0.2),
        ];
        let fps = compute_footprints(&ws, 1e-4);
        assert!(close(fps[0].end_left, DVec2::new(2.0, 0.1)));
        assert!(close(fps[1].start_left, DVec2::new(2.0, 0.1)));
        assert!(close(fps[0].end_right, DVec2::new(2.0, -0.1)));
    }

    #[test]
    fn extrusion_volume_accounts_for_openings() {
        let w = seg((0.0, 0.0), (4.0, 0.0), 0.2);
        let fp = compute_footprints(&[w], 1e-4)[0];
        let mut m = Mesh::default();
        extrude_wall(&w, &fp, 0.0, 3.0, &[], &mut m);
        let vol = |m: &Mesh| -> f64 {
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
        };
        assert!((vol(&m) - 4.0 * 3.0 * 0.2).abs() < 1e-5, "{}", vol(&m));
        let mut m2 = Mesh::default();
        let window = OpeningCut {
            center: 2.0,
            width: 1.0,
            sill: 1.0,
            height: 1.0,
        };
        let door = OpeningCut {
            center: 0.8,
            width: 0.9,
            sill: 0.0,
            height: 2.1,
        };
        extrude_wall(&w, &fp, 0.0, 3.0, &[window, door], &mut m2);
        let expected = 4.0 * 3.0 * 0.2 - 1.0 * 1.0 * 0.2 - 0.9 * 2.1 * 0.2;
        assert!(
            (vol(&m2) - expected).abs() < 1e-5,
            "{} vs {}",
            vol(&m2),
            expected
        );
    }
}

#[cfg(test)]
mod winding {
    use super::*;

    /// Every triangle's winding agrees with its stored normal (faces point
    /// out of the wall), for walls in all four directions, with a door.
    #[test]
    fn wall_faces_wind_outwards() {
        for (s, e) in [
            ((0.0, 0.0), (4.0, 0.0)),
            ((4.0, 0.0), (0.0, 0.0)),
            ((0.0, 0.0), (0.0, 4.0)),
            ((0.0, 4.0), (0.0, 0.0)),
        ] {
            let w = WallSeg {
                start: DVec2::new(s.0, s.1),
                end: DVec2::new(e.0, e.1),
                thickness: 0.2,
            };
            let fp = compute_footprints(&[w], 1e-6)[0];
            let door = OpeningCut {
                center: 2.0,
                width: 0.9,
                sill: 0.0,
                height: 2.1,
            };
            let (mut l, mut r, mut m) = (Mesh::default(), Mesh::default(), Mesh::default());
            extrude_wall_split(&w, &fp, 0.0, 2.8, &[door], &mut l, &mut r, &mut m);
            for (name, mesh) in [("left", &l), ("right", &r), ("rest", &m)] {
                let p = |i: u32| {
                    DVec3::new(
                        mesh.positions[i as usize * 3] as f64,
                        mesh.positions[i as usize * 3 + 1] as f64,
                        mesh.positions[i as usize * 3 + 2] as f64,
                    )
                };
                let nrm = |i: u32| {
                    DVec3::new(
                        mesh.normals[i as usize * 3] as f64,
                        mesh.normals[i as usize * 3 + 1] as f64,
                        mesh.normals[i as usize * 3 + 2] as f64,
                    )
                };
                for t in mesh.indices.chunks(3) {
                    let g = (p(t[1]) - p(t[0])).cross(p(t[2]) - p(t[0]));
                    assert!(
                        g.dot(nrm(t[0])) > 0.0,
                        "{name} face of wall {s:?}->{e:?} winds against its normal {:?}",
                        nrm(t[0])
                    );
                }
            }
        }
    }
}
