//! Parametric roofs over a rectangle or an orthogonal (L, T, U …) outline.
//!
//! Local frame: x along the roof length, y across it, h up. The outline is
//! the outer face of the walls and h = 0 is the top of the walls. The
//! *underside* of every roof plane passes through h = 0 at the wall line (the
//! roof rests on the walls), so the eaves (after the overhang) sit slightly
//! lower. The covering is extruded upwards by a uniform vertical drop derived
//! from the pitch, so adjoining planes meet without steps.
//!
//! Sloped roofs over an orthogonal outline are built from the outline's
//! maximal rectangles: each rectangle gets its own roof (hip, gable …) and
//! the result is their exact upper envelope. For equal pitches this yields
//! the classic roof of the whole outline, including valleys at inner corners
//! and cross gables. The envelope is computed analytically in plan: every
//! roof plane keeps only the convex pieces where no other rectangle's roof is
//! higher, so there are no overlapping or z-fighting surfaces, and the plan
//! drawing (ridges, hips, valleys) comes from the same pieces.
use glam::{DVec2, DVec3};
use serde::{Deserialize, Serialize};

use crate::mesh::Mesh;
use crate::polygon;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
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
    /// Rectangle size used when there is no outline.
    pub length: f64,
    pub width: f64,
    /// Pitch in degrees (ignored for flat roofs).
    pub pitch: f64,
    pub overhang: f64,
    pub thickness: f64,
    /// Thickness of gable-end infill walls.
    pub wall_thickness: f64,
}

/// Plan drawing of a roof in the local frame.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RoofPlan {
    /// Eave outline (wall outline grown by the overhang), counter-clockwise.
    pub eave: Vec<DVec2>,
    /// Ridges, hips, valleys and slope breaks.
    pub lines: Vec<(DVec2, DVec2)>,
    /// Up-slope arrow of a shed roof.
    pub arrow: Option<(DVec2, DVec2)>,
}

/// Generated roof: covering (tiles/sheet), the gable infill walls and the plan.
pub struct RoofMeshes {
    pub cover: Mesh,
    pub gables: Mesh,
    /// Height of the highest point above the wall top.
    pub ridge_height: f64,
    pub plan: RoofPlan,
}

/// Underside polygon of one roof plane, (x, y, h) points.
type Face = Vec<DVec3>;

fn v(x: f64, y: f64, h: f64) -> DVec3 {
    DVec3::new(x, y, h)
}

/// Plane h = a·p + c.
#[derive(Debug, Clone, Copy)]
struct Plane {
    a: DVec2,
    c: f64,
}

impl Plane {
    fn of(f: &[DVec3]) -> Plane {
        let n = (f[1] - f[0]).cross(f[2] - f[0]);
        // n·(q - f0) = 0  =>  h = f0.z - (n.x (x - f0.x) + n.y (y - f0.y)) / n.z
        let a = DVec2::new(-n.x / n.z, -n.y / n.z);
        Plane {
            a,
            c: f[0].z - a.dot(f[0].truncate()),
        }
    }
    fn at(&self, p: DVec2) -> f64 {
        self.a.dot(p) + self.c
    }
    fn same(&self, o: &Plane) -> bool {
        (self.a - o.a).length() < 1e-7 && (self.c - o.c).abs() < 1e-7
    }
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

/// Swap x/y of faces.
fn swap_xy(faces: Vec<Face>) -> Vec<Face> {
    faces
        .into_iter()
        .map(|f| f.into_iter().map(|p| v(p.y, p.x, p.z)).collect())
        .collect()
}

/// Hip faces for any proportions.
fn hip_any(a: f64, b: f64, h0: f64, k: f64) -> Vec<Face> {
    if a >= b {
        hip_faces(a, b, h0, k)
    } else {
        swap_xy(hip_faces(b, a, h0, k))
    }
}

/// One rectangle of the outline: centre, half extents to the wall faces and
/// whether a gable ridge runs along x.
#[derive(Debug, Clone, Copy)]
struct Rect {
    c: DVec2,
    hl: f64,
    hw: f64,
    ridge_x: bool,
}

/// Roof faces of one rectangle (local to its centre).
fn rect_faces(shape: RoofShape, r: &Rect, o: f64, k: f64) -> Vec<Face> {
    let (a, b) = (r.hl + o, r.hw + o);
    let eave = -o * k;
    match shape {
        RoofShape::Gable => {
            let gable = |a: f64, b: f64| {
                let top = eave + b * k;
                vec![
                    vec![
                        v(-a, -b, eave),
                        v(a, -b, eave),
                        v(a, 0.0, top),
                        v(-a, 0.0, top),
                    ],
                    vec![
                        v(a, b, eave),
                        v(-a, b, eave),
                        v(-a, 0.0, top),
                        v(a, 0.0, top),
                    ],
                ]
            };
            if r.ridge_x {
                gable(a, b)
            } else {
                swap_xy(gable(b, a))
            }
        }
        RoofShape::Hip => hip_any(a, b, eave, k),
        RoofShape::Pyramid => {
            let c = v(0.0, 0.0, eave + a.min(b) * k);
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
            let lower_eave = -o * ks;
            let d = o + 0.18 * (2.0 * r.hl).min(2.0 * r.hw);
            let hb = lower_eave + d * ks;
            let (ia, ib) = (a - d, b - d);
            let mut f = vec![
                vec![
                    v(-a, -b, lower_eave),
                    v(a, -b, lower_eave),
                    v(ia, -ib, hb),
                    v(-ia, -ib, hb),
                ],
                vec![
                    v(a, -b, lower_eave),
                    v(a, b, lower_eave),
                    v(ia, ib, hb),
                    v(ia, -ib, hb),
                ],
                vec![
                    v(a, b, lower_eave),
                    v(-a, b, lower_eave),
                    v(-ia, ib, hb),
                    v(ia, ib, hb),
                ],
                vec![
                    v(-a, b, lower_eave),
                    v(-a, -b, lower_eave),
                    v(-ia, -ib, hb),
                    v(-ia, ib, hb),
                ],
            ];
            f.extend(hip_any(ia, ib, hb, k));
            f
        }
        RoofShape::Flat | RoofShape::Shed => {
            unreachable!("single-plane shapes are built separately")
        }
    }
}

fn is_orthogonal(poly: &[DVec2]) -> bool {
    (0..poly.len()).all(|i| {
        let d = poly[(i + 1) % poly.len()] - poly[i];
        d.x.abs() < 1e-6 || d.y.abs() < 1e-6
    })
}

fn rect_poly(min: DVec2, max: DVec2) -> Vec<DVec2> {
    vec![min, DVec2::new(max.x, min.y), max, DVec2::new(min.x, max.y)]
}

/// Maximal axis-aligned rectangles covering an orthogonal polygon.
fn maximal_rects(poly: &[DVec2]) -> Vec<(DVec2, DVec2)> {
    let uniq = |mut v: Vec<f64>| {
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        v.dedup_by(|a, b| (*a - *b).abs() < 1e-7);
        v
    };
    let xs = uniq(poly.iter().map(|p| p.x).collect());
    let ys = uniq(poly.iter().map(|p| p.y).collect());
    let (nx, ny) = (xs.len() - 1, ys.len() - 1);
    let inside: Vec<Vec<bool>> = (0..nx)
        .map(|i| {
            (0..ny)
                .map(|j| {
                    polygon::contains_point(
                        poly,
                        DVec2::new((xs[i] + xs[i + 1]) * 0.5, (ys[j] + ys[j + 1]) * 0.5),
                    )
                })
                .collect()
        })
        .collect();
    // Prefix sums of inside cells for O(1) "all inside" queries.
    let mut ps = vec![vec![0i32; ny + 1]; nx + 1];
    for i in 0..nx {
        for j in 0..ny {
            ps[i + 1][j + 1] = ps[i][j + 1] + ps[i + 1][j] - ps[i][j] + inside[i][j] as i32;
        }
    }
    let full = |i0: usize, i1: usize, j0: usize, j1: usize| {
        (ps[i1][j1] - ps[i0][j1] - ps[i1][j0] + ps[i0][j0]) as usize == (i1 - i0) * (j1 - j0)
    };
    let mut out = Vec::new();
    for i0 in 0..nx {
        for i1 in i0 + 1..=nx {
            for j0 in 0..ny {
                for j1 in j0 + 1..=ny {
                    if !full(i0, i1, j0, j1) {
                        continue;
                    }
                    let grows = (i0 > 0 && full(i0 - 1, i1, j0, j1))
                        || (i1 < nx && full(i0, i1 + 1, j0, j1))
                        || (j0 > 0 && full(i0, i1, j0 - 1, j1))
                        || (j1 < ny && full(i0, i1, j0, j1 + 1));
                    if !grows {
                        out.push((DVec2::new(xs[i0], ys[j0]), DVec2::new(xs[i1], ys[j1])));
                    }
                }
            }
        }
    }
    out
}

/// Keep the part of convex `poly` where `g·p + c > 0`.
fn clip_half_plane(poly: &[DVec2], g: DVec2, c: f64) -> Vec<DVec2> {
    if poly.is_empty() {
        return Vec::new();
    }
    let len2 = g.length_squared();
    if len2 < 1e-18 {
        return if c > 0.0 { poly.to_vec() } else { Vec::new() };
    }
    // Line g·p + c = 0 through p0; with d = (g.y, -g.x), cross(d, q - p0) = g·(q - p0).
    let p0 = -g * (c / len2);
    polygon::split_convex(poly, p0, DVec2::new(g.y, -g.x)).0
}

/// A visible convex piece of one roof plane.
struct Piece {
    poly: Vec<DVec2>,
    plane: Plane,
}

/// Most inner corners an angled outline may have (each doubles the work).
pub const MAX_REFLEX: usize = 6;

/// Inner (reflex) corners of a counter-clockwise polygon.
fn reflex_corners(poly: &[DVec2]) -> Vec<usize> {
    let n = poly.len();
    (0..n)
        .filter(|&i| {
            let (a, b, c) = (poly[(i + n - 1) % n], poly[i], poly[(i + 1) % n]);
            let (u, w) = (b - a, c - b);
            u.perp_dot(w) < -1e-9 * (1.0 + u.length() * w.length())
        })
        .collect()
}

/// Whether two polygon edges cross or an edge is degenerate.
fn self_intersects(poly: &[DVec2]) -> bool {
    let n = poly.len();
    let side = |a: DVec2, b: DVec2, p: DVec2| (b - a).perp_dot(p - a);
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        if a.distance(b) < 1e-6 {
            return true;
        }
        for j in i + 1..n {
            if j == i + 1 || (j + 1) % n == i {
                continue;
            }
            let (c, d) = (poly[j], poly[(j + 1) % n]);
            if side(a, b, c) * side(a, b, d) <= 0.0 && side(c, d, a) * side(c, d, b) <= 0.0 {
                return true;
            }
        }
    }
    false
}

/// Whether `shape` can be built over `outline`; the error says what to do.
pub fn outline_problem(shape: RoofShape, outline: &[DVec2]) -> Option<&'static str> {
    if outline.len() < 3
        || outline.iter().any(|p| !p.is_finite())
        || polygon::area(outline) < 0.25
        || self_intersects(outline)
    {
        return Some("The roof outline must be a closed shape whose edges do not cross.");
    }
    if is_orthogonal(outline) || matches!(shape, RoofShape::Flat | RoofShape::Shed) {
        return None;
    }
    if shape != RoofShape::Hip {
        return Some("An outline with angled edges can carry a flat, shed or hip roof.");
    }
    let mut p = polygon::simplify(outline, 1e-7);
    if polygon::signed_area(&p) < 0.0 {
        p.reverse();
    }
    (reflex_corners(&p).len() > MAX_REFLEX).then_some(
        "This outline has too many inner corners for a hip roof. Use a flat roof or several roofs.",
    )
}

/// Overlapping convex parts of a polygon (the counterpart of
/// [`maximal_rects`] for angled outlines): at every inner corner the polygon
/// is cut along the extension of either edge, and both choices are kept.
fn convex_parts(poly: &[DVec2]) -> Vec<Vec<DVec2>> {
    let mut done: Vec<Vec<DVec2>> = Vec::new();
    let mut todo = vec![poly.to_vec()];
    while let Some(p) = todo.pop() {
        let Some(&i) = reflex_corners(&p).first() else {
            if polygon::area(&p) > 1e-6 {
                done.push(p);
            }
            continue;
        };
        let n = p.len();
        let v = p[i];
        for d in [v - p[(i + n - 1) % n], v - p[(i + 1) % n]] {
            let d = d.normalize_or_zero();
            // First edge hit by the ray from the corner into the polygon.
            let mut best: Option<(f64, usize)> = None;
            for j in 0..n {
                if j == i || (j + 1) % n == i {
                    continue;
                }
                let (a, b) = (p[j], p[(j + 1) % n]);
                let den = d.perp_dot(b - a);
                if den.abs() < 1e-12 {
                    continue;
                }
                let t = (a - v).perp_dot(b - a) / den;
                let s = (a - v).perp_dot(d) / den;
                if t > 1e-7 && (-1e-9..=1.0 + 1e-9).contains(&s) && best.is_none_or(|x| t < x.0) {
                    best = Some((t, j));
                }
            }
            let Some((t, j)) = best else { continue };
            let hit = v + d * t;
            let walk = |from: usize, to: usize| {
                let mut out = vec![p[from]];
                let mut k = from;
                while k != to {
                    k = (k + 1) % n;
                    out.push(p[k]);
                }
                out
            };
            let mut a = walk(i, j);
            a.push(hit);
            let mut b = walk((j + 1) % n, i);
            b.push(hit);
            for q in [a, b] {
                let q = polygon::simplify(&q, 1e-7);
                if q.len() >= 3 && polygon::area(&q) > 1e-6 {
                    todo.push(q);
                }
            }
        }
    }
    // Drop parts lying inside another one.
    let within = |a: &[DVec2], b: &[DVec2]| {
        a.iter().all(|q| {
            (0..b.len()).all(|k| {
                let (s, e) = (b[k], b[(k + 1) % b.len()]);
                (e - s).perp_dot(*q - s) >= -1e-7 * (1.0 + s.distance(e))
            })
        })
    };
    let mut keep: Vec<Vec<DVec2>> = Vec::new();
    done.sort_by(|a, b| polygon::area(b).total_cmp(&polygon::area(a)));
    for p in done {
        if !keep.iter().any(|k| within(&p, k)) {
            keep.push(p);
        }
    }
    keep
}

/// Hip roof over a convex counter-clockwise polygon: every edge carries a
/// plane rising inwards with slope `k` (height 0 above the wall line), and
/// each face is where its plane is the lowest. Returns the eave and faces.
fn hip_polygon(wall: &[DVec2], o: f64, k: f64) -> Option<(Vec<DVec2>, Vec<Face>)> {
    let n = wall.len();
    let eave = polygon::offset_per_edge(wall, &vec![o; n])?;
    let planes: Vec<Plane> = (0..n)
        .map(|i| {
            let d = (wall[(i + 1) % n] - wall[i]).normalize_or_zero();
            let inward = DVec2::new(-d.y, d.x);
            Plane {
                a: inward * k,
                c: -(inward * k).dot(wall[i]),
            }
        })
        .collect();
    let faces = (0..n)
        .filter_map(|i| {
            let mut f = eave.clone();
            for (j, pj) in planes.iter().enumerate() {
                if j != i {
                    f = clip_half_plane(&f, pj.a - planes[i].a, pj.c - planes[i].c);
                }
            }
            let f = polygon::simplify(&f, 1e-9);
            (f.len() >= 3 && polygon::area(&f) > 1e-9)
                .then(|| f.iter().map(|q| q.extend(planes[i].at(*q))).collect())
        })
        .collect();
    Some((eave, faces))
}

/// Exact upper envelope of the rectangles' roofs.
fn envelope(groups: &[(Vec<DVec2>, Vec<Face>)]) -> Vec<Piece> {
    // Each rectangle's roof surface is the minimum of its planes over its
    // eave rectangle (all shapes here are convex roofs).
    const TIE: f64 = 1e-7;
    let planes: Vec<Vec<Plane>> = groups
        .iter()
        .map(|(_, fs)| fs.iter().map(|f| Plane::of(f)).collect())
        .collect();
    let mut pieces = Vec::new();
    for (r, (_, faces)) in groups.iter().enumerate() {
        for (fi, face) in faces.iter().enumerate() {
            let pf = planes[r][fi];
            let poly: Vec<DVec2> = face.iter().map(|p| p.truncate()).collect();
            let mut cuts = Vec::new();
            for (r2, (eave2, _)) in groups.iter().enumerate() {
                if r2 == r {
                    continue;
                }
                // Hidden where every plane of r2 is above this plane. Ties go
                // to the earlier rectangle so coplanar faces never overlap.
                let tie = if r2 < r { TIE } else { -TIE };
                let mut h = eave2.clone();
                for pj in &planes[r2] {
                    h = clip_half_plane(&h, pj.a - pf.a, pj.c - pf.c + tie);
                    if h.is_empty() {
                        break;
                    }
                }
                if h.len() >= 3 && polygon::area(&h) > 1e-12 {
                    cuts.push(h);
                }
            }
            let visible = if cuts.is_empty() {
                vec![poly]
            } else {
                polygon::subtract_polygons(&poly, &cuts)
            };
            pieces.extend(
                visible
                    .into_iter()
                    .filter(|p| p.len() >= 3 && polygon::area(p) > 1e-10)
                    .map(|poly| Piece { poly, plane: pf }),
            );
        }
    }
    pieces
}

/// Build a roof. `outline` is the outer wall-face polygon in the local frame;
/// `None` means the `length × width` rectangle centred on the origin.
/// Outlines with angled edges carry flat, shed and hip roofs; other shapes
/// fall back to the bounding rectangle (commands reject that combination).
pub fn build_roof(p: &RoofParams, outline: Option<&[DVec2]>) -> RoofMeshes {
    let k = p.pitch.clamp(0.0, 80.0).to_radians().tan();
    let (hl, hw) = (p.length * 0.5, p.width * 0.5);
    let rect_outline = rect_poly(DVec2::new(-hl, -hw), DVec2::new(hl, hw));
    let mut wall: Vec<DVec2> = match outline {
        Some(o) if outline_problem(p.shape, o).is_none() => polygon::simplify(o, 1e-7),
        Some(o) if o.len() >= 3 => {
            let (min, max) = polygon::bbox(o);
            rect_poly(min, max)
        }
        _ => rect_outline.clone(),
    };
    if polygon::signed_area(&wall) < 0.0 {
        wall.reverse();
    }
    let o = p.overhang.max(0.0);
    let eave =
        polygon::offset_per_edge(&wall, &vec![o; wall.len()]).unwrap_or_else(|| wall.clone());
    let drop = p.thickness / p.pitch.clamp(0.0, 80.0).to_radians().cos();
    let tw = p.wall_thickness.max(0.05);
    let mut cover = Mesh::default();
    let mut gables = Mesh::default();
    let mut plan = RoofPlan {
        eave: eave.clone(),
        ..Default::default()
    };

    let pieces: Vec<Piece>;
    let inside_eave: Box<dyn Fn(DVec2) -> bool>;
    match p.shape {
        RoofShape::Flat | RoofShape::Shed => {
            // One plane over the whole outline.
            let plane = if p.shape == RoofShape::Flat {
                Plane {
                    a: DVec2::ZERO,
                    c: 0.0,
                }
            } else {
                let y_low = wall.iter().map(|q| q.y).fold(f64::INFINITY, f64::min);
                Plane {
                    a: DVec2::new(0.0, k),
                    c: -k * y_low,
                }
            };
            let tri = crate::triangulate::triangulate(&eave);
            pieces = tri
                .chunks(3)
                .map(|t| Piece {
                    poly: t.iter().map(|&i| eave[i as usize]).collect(),
                    plane,
                })
                .collect();
            if p.shape == RoofShape::Shed {
                // Infill between the wall tops and the roof underside.
                for i in 0..wall.len() {
                    let (a, b) = (wall[i], wall[(i + 1) % wall.len()]);
                    add_infill(&mut gables, a, b, plane.at(a), plane.at(b), tw);
                }
                let (min, max) = polygon::bbox(&wall);
                let c = (min + max) * 0.5;
                let span = (max.y - min.y) * 0.3;
                plan.arrow = Some((DVec2::new(c.x, c.y - span), DVec2::new(c.x, c.y + span)));
            }
            let eave_c = eave.clone();
            inside_eave = Box::new(move |q| polygon::contains_point(&eave_c, q));
        }
        RoofShape::Hip if !is_orthogonal(&wall) => {
            let groups: Vec<(Vec<DVec2>, Vec<Face>)> = convex_parts(&wall)
                .iter()
                .filter_map(|part| hip_polygon(part, o, k))
                .collect();
            pieces = envelope(&groups);
            let eaves: Vec<Vec<DVec2>> = groups.into_iter().map(|(e, _)| e).collect();
            inside_eave = Box::new(move |q| eaves.iter().any(|e| polygon::contains_point(e, q)));
        }
        _ => {
            let rects: Vec<Rect> = if outline.is_none() || wall.len() == 4 {
                let (min, max) = polygon::bbox(&wall);
                // A plain rectangle keeps the user's ridge direction (along x).
                vec![Rect {
                    c: (min + max) * 0.5,
                    hl: (max.x - min.x) * 0.5,
                    hw: (max.y - min.y) * 0.5,
                    ridge_x: true,
                }]
            } else {
                maximal_rects(&wall)
                    .into_iter()
                    .map(|(min, max)| {
                        let (hl, hw) = ((max.x - min.x) * 0.5, (max.y - min.y) * 0.5);
                        Rect {
                            c: (min + max) * 0.5,
                            hl,
                            hw,
                            ridge_x: hl >= hw,
                        }
                    })
                    .collect()
            };
            let groups: Vec<(Vec<DVec2>, Vec<Face>)> = rects
                .iter()
                .map(|r| {
                    let off = r.c.extend(0.0);
                    let eave_rect = rect_poly(
                        r.c - DVec2::new(r.hl + o, r.hw + o),
                        r.c + DVec2::new(r.hl + o, r.hw + o),
                    );
                    (
                        eave_rect,
                        rect_faces(p.shape, r, o, k)
                            .into_iter()
                            .map(|f| f.into_iter().map(|q| q + off).collect())
                            .collect(),
                    )
                })
                .collect();
            pieces = envelope(&groups);
            if p.shape == RoofShape::Gable {
                for r in &rects {
                    // Triangle under the roof underside at both ridge ends.
                    let (along, across) = if r.ridge_x {
                        (DVec2::X, DVec2::Y)
                    } else {
                        (DVec2::Y, DVec2::X)
                    };
                    let (half_len, half_w) = if r.ridge_x {
                        (r.hl, r.hw)
                    } else {
                        (r.hw, r.hl)
                    };
                    for s in [-1.0, 1.0] {
                        let base = r.c + along * (half_len * s);
                        add_gable_end(
                            &mut gables,
                            base,
                            across,
                            half_w,
                            half_w * k,
                            -along * s,
                            tw,
                        );
                    }
                }
            }
            let eaves: Vec<Vec<DVec2>> = groups.into_iter().map(|(e, _)| e).collect();
            inside_eave = Box::new(move |q| eaves.iter().any(|e| polygon::contains_point(e, q)));
        }
    }

    let mut ridge_height = f64::MIN;
    for piece in &pieces {
        let under: Vec<DVec3> = piece
            .poly
            .iter()
            .map(|q| q.extend(piece.plane.at(*q)))
            .collect();
        ridge_height = ridge_height.max(under.iter().map(|q| q.z + drop).fold(f64::MIN, f64::max));
        add_thick_piece(&mut cover, &under, piece.plane, drop, &*inside_eave);
    }
    if pieces.len() > 1 {
        plan.lines = crease_lines(&pieces, &*inside_eave);
    }
    swap_yz(&mut cover);
    swap_yz(&mut gables);
    RoofMeshes {
        cover,
        gables,
        ridge_height: if ridge_height == f64::MIN {
            0.0
        } else {
            ridge_height
        },
        plan,
    }
}

/// Outward unit normal of edge `a-b` of a convex polygon with centroid `c`.
fn outward(a: DVec2, b: DVec2, c: DVec2) -> DVec2 {
    let d = (b - a).normalize_or_zero();
    let n = DVec2::new(d.y, -d.x);
    if n.dot((a + b) * 0.5 - c) < 0.0 {
        -n
    } else {
        n
    }
}

/// Roof piece with thickness: underside, top raised by `drop`, and fascia
/// boards where the piece ends at the eave/verge.
fn add_thick_piece(
    m: &mut Mesh,
    under: &[DVec3],
    plane: Plane,
    drop: f64,
    inside_eave: &dyn Fn(DVec2) -> bool,
) {
    let n = DVec3::new(-plane.a.x, -plane.a.y, 1.0).normalize();
    let top: Vec<DVec3> = under.iter().map(|q| *q + DVec3::Z * drop).collect();
    // UV: along the slope's horizontal contour and up the slope (metres).
    let up_slope = DVec3::new(-n.x, -n.y, 0.0).normalize_or_zero();
    let along = DVec3::Z.cross(up_slope).normalize_or_zero();
    let along = if along == DVec3::ZERO {
        DVec3::X
    } else {
        along
    };
    let slope_dir = n.cross(along).normalize_or_zero();
    let uv: Vec<DVec2> = top
        .iter()
        .map(|q| DVec2::new(q.dot(along), q.dot(slope_dir)))
        .collect();
    m.add_polygon_3d(&top, n, &uv);
    m.add_polygon_3d(under, -n, &uv);
    let flat: Vec<DVec2> = under.iter().map(|q| q.truncate()).collect();
    let c = polygon::centroid(&flat);
    for i in 0..under.len() {
        let j = (i + 1) % under.len();
        let (a, b) = (flat[i], flat[j]);
        let out = outward(a, b, c);
        if inside_eave((a + b) * 0.5 + out * 1e-5) {
            continue;
        }
        let len = a.distance(b);
        m.add_quad(
            [top[i], top[j], under[j], under[i]],
            out.extend(0.0),
            [
                DVec2::ZERO,
                DVec2::new(len, 0.0),
                DVec2::new(len, drop),
                DVec2::new(0.0, drop),
            ],
        );
    }
}

/// Plan lines where neighbouring visible pieces lie in different planes.
fn crease_lines(pieces: &[Piece], inside_eave: &dyn Fn(DVec2) -> bool) -> Vec<(DVec2, DVec2)> {
    let verts: Vec<DVec2> = pieces.iter().flat_map(|p| p.poly.iter().copied()).collect();
    let mut lines = Vec::new();
    for (pi, piece) in pieces.iter().enumerate() {
        let c = polygon::centroid(&piece.poly);
        for i in 0..piece.poly.len() {
            let (a, b) = (piece.poly[i], piece.poly[(i + 1) % piece.poly.len()]);
            let len = a.distance(b);
            if len < 1e-6 {
                continue;
            }
            let out = outward(a, b, c);
            // Split at every piece vertex lying on this edge (T-junctions).
            let mut ts = vec![0.0, 1.0];
            for q in &verts {
                if crate::segment::point_segment_distance(*q, a, b) < 1e-7 {
                    ts.push(crate::segment::project_param(*q, a, b));
                }
            }
            ts.sort_by(|x, y| x.partial_cmp(y).unwrap());
            ts.dedup_by(|x, y| (*x - *y).abs() * len < 1e-6);
            for w in ts.windows(2) {
                let (s, e) = (a + (b - a) * w[0], a + (b - a) * w[1]);
                let probe = (s + e) * 0.5 + out * 1e-5;
                if !inside_eave(probe) {
                    continue;
                }
                let other = pieces
                    .iter()
                    .enumerate()
                    .find(|(k, q)| *k != pi && polygon::contains_point(&q.poly, probe));
                if let Some((k, q)) = other {
                    // Each crease is seen from both sides; emit it once.
                    if k > pi && !q.plane.same(&piece.plane) {
                        lines.push((s, e));
                    }
                }
            }
        }
    }
    merge_collinear(lines)
}

/// Join touching collinear segments.
fn merge_collinear(mut lines: Vec<(DVec2, DVec2)>) -> Vec<(DVec2, DVec2)> {
    let mut merged = true;
    while merged {
        merged = false;
        'outer: for i in 0..lines.len() {
            for j in i + 1..lines.len() {
                let (a, b) = lines[i];
                let (c, d) = lines[j];
                let dir = (b - a).normalize_or_zero();
                let collinear = crate::segment::cross(dir, (d - c).normalize_or_zero()).abs()
                    < 1e-9
                    && crate::segment::cross(dir, c - a).abs() < 1e-7;
                if !collinear {
                    continue;
                }
                let joined = [(b, c), (b, d), (a, c), (a, d)]
                    .iter()
                    .any(|(p, q)| p.distance(*q) < 1e-6);
                if joined {
                    let pts = [a, b, c, d];
                    let t = |p: DVec2| (p - a).dot(dir);
                    let lo = *pts
                        .iter()
                        .min_by(|x, y| t(**x).partial_cmp(&t(**y)).unwrap())
                        .unwrap();
                    let hi = *pts
                        .iter()
                        .max_by(|x, y| t(**x).partial_cmp(&t(**y)).unwrap())
                        .unwrap();
                    lines[i] = (lo, hi);
                    lines.swap_remove(j);
                    merged = true;
                    break 'outer;
                }
            }
        }
    }
    lines
}

/// Vertical infill wall on wall edge `a-b` from h = 0 up to `ha`/`hb`,
/// `tw` thick towards the inside of a counter-clockwise outline.
fn add_infill(m: &mut Mesh, a: DVec2, b: DVec2, ha: f64, hb: f64, tw: f64) {
    if ha.max(hb) < 1e-6 || a.distance(b) < 1e-9 {
        return;
    }
    let d = (b - a).normalize();
    let inward = DVec2::new(-d.y, d.x);
    let profile = [
        DVec2::new(0.0, 0.0),
        DVec2::new(a.distance(b), 0.0),
        DVec2::new(a.distance(b), hb),
        DVec2::new(0.0, ha),
    ];
    add_vertical_prism(m, a, d, &profile, inward, tw);
}

/// Gable-end triangle standing on the wall line through `base` (its centre),
/// spanning ±`half_w` along `across` up to `rise`, `tw` thick towards `inward`.
fn add_gable_end(
    m: &mut Mesh,
    base: DVec2,
    across: DVec2,
    half_w: f64,
    rise: f64,
    inward: DVec2,
    tw: f64,
) {
    let start = base - across * half_w;
    let profile = [
        DVec2::new(0.0, 0.0),
        DVec2::new(2.0 * half_w, 0.0),
        DVec2::new(half_w, rise),
    ];
    add_vertical_prism(m, start, across, &profile, inward, tw);
}

/// Extrude a convex vertical profile (s along `dir` from `origin`, h up) by
/// `depth` towards `inward`. Built in (x, y, h).
fn add_vertical_prism(
    m: &mut Mesh,
    origin: DVec2,
    dir: DVec2,
    profile: &[DVec2],
    inward: DVec2,
    depth: f64,
) {
    let pt = |q: DVec2, o: f64| (origin + dir * q.x + inward * o).extend(q.y);
    let front: Vec<DVec3> = profile.iter().map(|q| pt(*q, 0.0)).collect();
    let back: Vec<DVec3> = profile.iter().map(|q| pt(*q, depth)).collect();
    let outward = (-inward).extend(0.0);
    m.add_polygon_3d(&front, outward, profile);
    m.add_polygon_3d(&back, -outward, profile);
    let c = profile.iter().copied().sum::<DVec2>() / profile.len() as f64;
    for i in 0..profile.len() {
        let j = (i + 1) % profile.len();
        let e = profile[j] - profile[i];
        if e.length() < 1e-9 {
            continue;
        }
        let mut n2 = DVec2::new(e.y, -e.x).normalize();
        if n2.dot((profile[i] + profile[j]) * 0.5 - c) < 0.0 {
            n2 = -n2;
        }
        let n3 = (dir * n2.x).extend(n2.y);
        let len = e.length();
        m.add_quad(
            [front[i], front[j], back[j], back[i]],
            n3,
            [
                DVec2::ZERO,
                DVec2::new(len, 0.0),
                DVec2::new(len, depth),
                DVec2::new(0.0, depth),
            ],
        );
    }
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

/// Signed volume of a closed mesh (for tests).
pub fn mesh_volume(m: &Mesh) -> f64 {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn params(shape: RoofShape) -> RoofParams {
        RoofParams {
            shape,
            length: 10.0,
            width: 6.0,
            pitch: 30.0,
            overhang: 0.5,
            thickness: 0.1,
            wall_thickness: 0.15,
        }
    }

    fn l_shape() -> Vec<DVec2> {
        [
            (0.0, 0.0),
            (10.0, 0.0),
            (10.0, 4.0),
            (4.0, 4.0),
            (4.0, 10.0),
            (0.0, 10.0),
        ]
        .iter()
        .map(|&(x, y)| DVec2::new(x, y))
        .collect()
    }

    /// Highest roof underside above plan point `q` (from the mesh).
    fn top_at(m: &Mesh, q: DVec2) -> Option<f64> {
        let p = |i: u32| {
            let i = i as usize * 3;
            DVec3::new(
                m.positions[i] as f64,
                m.positions[i + 1] as f64,
                m.positions[i + 2] as f64,
            )
        };
        let mut best: Option<f64> = None;
        for t in m.indices.chunks(3) {
            let (a, b, c) = (p(t[0]), p(t[1]), p(t[2]));
            // Renderer frame: plan (x, y) = (x, z).
            let (a2, b2, c2) = (
                DVec2::new(a.x, a.z),
                DVec2::new(b.x, b.z),
                DVec2::new(c.x, c.z),
            );
            let area = crate::segment::cross(b2 - a2, c2 - a2);
            if area.abs() < 1e-12 {
                continue;
            }
            let w1 = crate::segment::cross(c2 - b2, q - b2) / area;
            let w2 = crate::segment::cross(a2 - c2, q - c2) / area;
            let w3 = 1.0 - w1 - w2;
            if w1 >= -1e-9 && w2 >= -1e-9 && w3 >= -1e-9 {
                let h = w1 * a.y + w2 * b.y + w3 * c.y;
                best = Some(best.map_or(h, |x: f64| x.max(h)));
            }
        }
        best
    }

    #[test]
    fn gable_ridge_height_and_closed_volumes() {
        let r = build_roof(&params(RoofShape::Gable), None);
        let k = 30f64.to_radians().tan();
        // Ridge = half width * tan(pitch) above the wall top (+ vertical thickness).
        let drop = 0.1 / 30f64.to_radians().cos();
        assert!((r.ridge_height - (3.0 * k + drop)).abs() < 1e-9);
        assert!(mesh_volume(&r.cover) > 0.0, "{}", mesh_volume(&r.cover));
        // Two triangular gables: 2 * (0.5 * 6 * 3k) * 0.15
        assert!(
            (mesh_volume(&r.gables) - 2.0 * 0.5 * 6.0 * 3.0 * k * 0.15).abs() < 1e-4,
            "{}",
            mesh_volume(&r.gables)
        );
        assert_eq!(r.plan.lines.len(), 1, "one ridge line: {:?}", r.plan.lines);
    }

    #[test]
    fn every_shape_builds_outward_facing_volume() {
        for s in [
            RoofShape::Flat,
            RoofShape::Shed,
            RoofShape::Gable,
            RoofShape::Hip,
            RoofShape::Pyramid,
            RoofShape::Mansard,
        ] {
            for outline in [None, Some(l_shape())] {
                let r = build_roof(&params(s), outline.as_deref());
                assert!(!r.cover.is_empty(), "{s:?}");
                assert!(
                    mesh_volume(&r.cover) > 0.0,
                    "{s:?} volume {}",
                    mesh_volume(&r.cover)
                );
                if !r.gables.is_empty() {
                    assert!(mesh_volume(&r.gables) > 0.0, "{s:?} gables");
                }
            }
        }
    }

    #[test]
    fn hip_on_wide_rectangle_swaps_axes() {
        let mut p = params(RoofShape::Hip);
        std::mem::swap(&mut p.length, &mut p.width);
        let r = build_roof(&p, None);
        let k = 30f64.to_radians().tan();
        assert!((r.ridge_height - (3.0 * k + 0.1 / 30f64.to_radians().cos())).abs() < 1e-9);
        let (min, max) = r.cover.bounds().unwrap();
        assert!((max.x - min.x - 7.0).abs() < 1e-6 && (max.z - min.z - 11.0).abs() < 1e-6);
        // Ridge + four hips.
        assert_eq!(r.plan.lines.len(), 5, "{:?}", r.plan.lines);
    }

    #[test]
    fn maximal_rectangles_of_l_and_u() {
        assert_eq!(maximal_rects(&l_shape()).len(), 2);
        let u: Vec<DVec2> = [
            (0.0, 0.0),
            (9.0, 0.0),
            (9.0, 8.0),
            (6.0, 8.0),
            (6.0, 3.0),
            (3.0, 3.0),
            (3.0, 8.0),
            (0.0, 8.0),
        ]
        .iter()
        .map(|&(x, y)| DVec2::new(x, y))
        .collect();
        assert_eq!(maximal_rects(&u).len(), 3);
    }

    #[test]
    fn l_shaped_hip_roof_has_a_valley_at_the_inner_corner() {
        let p = RoofParams {
            overhang: 0.0,
            thickness: 0.1,
            ..params(RoofShape::Hip)
        };
        let r = build_roof(&p, Some(&l_shape()));
        let k = 30f64.to_radians().tan();
        let drop = 0.1 / 30f64.to_radians().cos();
        // The roof height equals the straight-skeleton roof of the L:
        // (3, 3.8) is above the valley's left side, governed by the wall x = 4.
        let h = |x, y| top_at(&r.cover, DVec2::new(x, y)).unwrap();
        assert!(
            (h(3.0, 3.8) - (1.0 * k + drop)).abs() < 1e-6,
            "{}",
            h(3.0, 3.8)
        );
        assert!(
            (h(3.8, 3.0) - (1.0 * k + drop)).abs() < 1e-6,
            "{}",
            h(3.8, 3.0)
        );
        // On the valley line itself both wings meet.
        assert!((h(3.5, 3.5) - (0.5 * k + drop)).abs() < 1e-6);
        // Wings far from the corner are plain hips 2 m to the ridge.
        assert!((h(8.0, 2.0) - (2.0 * k + drop)).abs() < 1e-6);
        assert!((h(2.0, 8.0) - (2.0 * k + drop)).abs() < 1e-6);
        assert!((r.ridge_height - (2.0 * k + drop)).abs() < 1e-9);
        // Plan: a valley from the inner corner (4, 4) down the diagonal (it
        // continues as the hip to the outer corner, so both are one line).
        let valley = r.plan.lines.iter().any(|(a, b)| {
            let on = |q: DVec2| crate::segment::point_segment_distance(q, *a, *b) < 1e-6;
            on(DVec2::new(4.0, 4.0)) && on(DVec2::new(3.0, 3.0)) && on(DVec2::new(2.0, 2.0))
        });
        assert!(valley, "{:?}", r.plan.lines);
        // No overlapping surfaces: the top area equals the sloped area of the L.
        let plan_area = 10.0 * 4.0 + 4.0 * 6.0;
        let top_area: f64 = {
            let m = &r.cover;
            let q = |i: u32| {
                let i = i as usize * 3;
                DVec3::new(
                    m.positions[i] as f64,
                    m.positions[i + 1] as f64,
                    m.positions[i + 2] as f64,
                )
            };
            m.indices
                .chunks(3)
                .filter(|t| m.normals[t[0] as usize * 3 + 1] > 0.5)
                .map(|t| {
                    let (a, b, c) = (q(t[0]), q(t[1]), q(t[2]));
                    let (a, b, c) = (
                        DVec2::new(a.x, a.z),
                        DVec2::new(b.x, b.z),
                        DVec2::new(c.x, c.z),
                    );
                    crate::segment::cross(b - a, c - a).abs() * 0.5
                })
                .sum()
        };
        assert!((top_area - plan_area).abs() < 1e-6, "{top_area}");
    }

    #[test]
    fn l_shaped_gable_is_a_cross_gable() {
        let r = build_roof(&params(RoofShape::Gable), Some(&l_shape()));
        // Two gable ends per wing.
        assert!(!r.gables.is_empty());
        assert!(mesh_volume(&r.gables) > 0.0);
        // Two ridges plus the valleys/crossing creases of the corner.
        assert!(r.plan.lines.len() >= 4, "{:?}", r.plan.lines);
        assert_eq!(r.plan.eave.len(), 6);
    }

    #[test]
    fn shed_over_l_has_one_plane_and_infill_walls() {
        let p = RoofParams {
            pitch: 10.0,
            ..params(RoofShape::Shed)
        };
        let r = build_roof(&p, Some(&l_shape()));
        assert!(r.plan.lines.is_empty());
        assert!(r.plan.arrow.is_some());
        let k = 10f64.to_radians().tan();
        // Highest point is above the far wall (y = 10) plus the overhang slope.
        assert!(
            (r.ridge_height - (10.5 * k + 0.1 / 10f64.to_radians().cos())).abs() < 1e-9,
            "{}",
            r.ridge_height
        );
        assert!(mesh_volume(&r.gables) > 0.0);
    }

    #[test]
    fn shapes_that_need_square_corners_use_the_bounding_rectangle() {
        let tri: Vec<DVec2> = [(0.0, 0.0), (6.0, 0.0), (0.0, 4.0)]
            .iter()
            .map(|&(x, y)| DVec2::new(x, y))
            .collect();
        let r = build_roof(&params(RoofShape::Mansard), Some(&tri));
        let (min, max) = r.cover.bounds().unwrap();
        assert!((max.x - min.x - 7.0).abs() < 1e-6 && (max.z - min.z - 5.0).abs() < 1e-6);
    }

    fn poly(p: &[(f64, f64)]) -> Vec<DVec2> {
        p.iter().map(|&(x, y)| DVec2::new(x, y)).collect()
    }

    fn slope45(shape: RoofShape, overhang: f64) -> RoofParams {
        RoofParams {
            shape,
            length: 1.0,
            width: 1.0,
            pitch: 45.0,
            overhang,
            thickness: 0.1,
            wall_thickness: 0.15,
        }
    }

    fn seg_dist(p: DVec2, a: DVec2, b: DVec2) -> f64 {
        crate::segment::point_segment_distance(p, a, b)
    }

    #[test]
    fn hip_over_an_angled_convex_outline_rises_from_every_edge() {
        let o = poly(&[(0.0, 0.0), (8.0, 0.0), (10.0, 4.0), (6.0, 9.0), (-1.0, 6.0)]);
        let r = build_roof(&slope45(RoofShape::Hip, 0.0), Some(&o));
        let drop = 0.1 / 45f64.to_radians().cos();
        // At 45° the roof is as high as the distance to the nearest edge.
        for q in poly(&[(4.0, 1.0), (8.5, 4.0), (5.0, 7.0), (1.0, 5.0), (4.5, 4.0)]) {
            let d = (0..5)
                .map(|i| seg_dist(q, o[i], o[(i + 1) % 5]))
                .fold(f64::MAX, f64::min);
            let h = top_at(&r.cover, q).unwrap();
            assert!((h - d - drop).abs() < 1e-3, "{q}: {h} vs {d}");
        }
        assert!(mesh_volume(&r.cover) > 0.0);
    }

    #[test]
    fn hip_over_an_angled_concave_outline_covers_it_with_a_valley() {
        // A bent house: two wings meeting at an obtuse angle.
        let o = poly(&[
            (0.0, 0.0),
            (10.0, 0.0),
            (17.0, 7.0),
            (14.0, 10.0),
            (8.5, 4.5),
            (0.0, 4.5),
        ]);
        let r = build_roof(&slope45(RoofShape::Hip, 0.3), Some(&o));
        assert_eq!(r.plan.eave.len(), 6);
        let mut inside = 0;
        for i in 0..60 {
            for j in 0..40 {
                let q = DVec2::new(i as f64 * 0.3 + 0.07, j as f64 * 0.27 + 0.05);
                if polygon::contains_point(&o, q) {
                    inside += 1;
                    let h = top_at(&r.cover, q).unwrap_or_else(|| panic!("hole at {q}"));
                    assert!(h > 0.0 && h < 4.5);
                }
            }
        }
        assert!(inside > 500);
        assert!(!r.plan.lines.is_empty());
    }

    #[test]
    fn flat_and_shed_follow_angled_outlines_and_bad_ones_are_named() {
        let o = poly(&[(0.0, 0.0), (6.0, 0.0), (8.0, 5.0), (0.0, 5.0)]);
        for s in [RoofShape::Flat, RoofShape::Shed] {
            let r = build_roof(&slope45(s, 0.0), Some(&o));
            assert!((polygon::area(&r.plan.eave) - 35.0).abs() < 1e-6);
        }
        assert!(outline_problem(RoofShape::Hip, &o).is_none());
        assert!(outline_problem(RoofShape::Gable, &o).is_some());
        let bow = poly(&[(0.0, 0.0), (5.0, 5.0), (5.0, 0.0), (0.0, 5.0)]);
        assert!(outline_problem(RoofShape::Flat, &bow).is_some());
    }
}
