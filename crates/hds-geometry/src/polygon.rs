//! Simple polygon utilities (no self intersections assumed).
use glam::DVec2;

use crate::segment::{cross, line_intersection};

/// Signed area (shoelace). Positive for counter-clockwise in math orientation.
pub fn signed_area(poly: &[DVec2]) -> f64 {
    let n = poly.len();
    if n < 3 {
        return 0.0;
    }
    let mut a = 0.0;
    for i in 0..n {
        a += cross(poly[i], poly[(i + 1) % n]);
    }
    a * 0.5
}

pub fn area(poly: &[DVec2]) -> f64 {
    signed_area(poly).abs()
}

pub fn perimeter(poly: &[DVec2]) -> f64 {
    let n = poly.len();
    (0..n).map(|i| poly[i].distance(poly[(i + 1) % n])).sum()
}

/// Area-weighted centroid. Falls back to vertex average for degenerate input.
pub fn centroid(poly: &[DVec2]) -> DVec2 {
    let n = poly.len();
    let a = signed_area(poly);
    if a.abs() < 1e-12 {
        return poly.iter().copied().sum::<DVec2>() / n.max(1) as f64;
    }
    let mut c = DVec2::ZERO;
    for i in 0..n {
        let p = poly[i];
        let q = poly[(i + 1) % n];
        c += (p + q) * cross(p, q);
    }
    c / (6.0 * a)
}

/// Axis-aligned bounding box `(min, max)`.
pub fn bbox(poly: &[DVec2]) -> (DVec2, DVec2) {
    let mut min = DVec2::splat(f64::INFINITY);
    let mut max = DVec2::splat(f64::NEG_INFINITY);
    for p in poly {
        min = min.min(*p);
        max = max.max(*p);
    }
    (min, max)
}

/// Even-odd point in polygon test.
pub fn contains_point(poly: &[DVec2], p: DVec2) -> bool {
    let n = poly.len();
    let mut inside = false;
    let mut j = n.wrapping_sub(1);
    for i in 0..n {
        let (a, b) = (poly[i], poly[j]);
        if (a.y > p.y) != (b.y > p.y) {
            let x = (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x;
            if p.x < x {
                inside = !inside;
            }
        }
        j = i;
    }
    inside
}

/// Remove consecutive duplicates and collinear vertices.
pub fn simplify(poly: &[DVec2], eps: f64) -> Vec<DVec2> {
    let mut pts: Vec<DVec2> = Vec::with_capacity(poly.len());
    for &p in poly {
        if pts.last().is_none_or(|l: &DVec2| l.distance(p) > eps) {
            pts.push(p);
        }
    }
    while pts.len() > 1 && pts[0].distance(*pts.last().unwrap()) <= eps {
        pts.pop();
    }
    let mut changed = true;
    while changed && pts.len() > 3 {
        changed = false;
        let n = pts.len();
        for i in 0..n {
            let a = pts[(i + n - 1) % n];
            let b = pts[i];
            let c = pts[(i + 1) % n];
            let ab = b - a;
            let bc = c - b;
            let len = ab.length() * bc.length();
            if len < 1e-18 || (cross(ab, bc).abs() / len < 1e-9 && ab.dot(bc) > 0.0) {
                pts.remove(i);
                changed = true;
                break;
            }
        }
    }
    pts
}

/// Offset each edge outward (positive) or inward (negative) by its own
/// distance, regardless of winding. Returns `None` if the result inverts.
pub fn offset_per_edge(poly: &[DVec2], outward: &[f64]) -> Option<Vec<DVec2>> {
    let inward: Vec<f64> = outward.iter().map(|o| -o).collect();
    let n = poly.len();
    if n < 3 || outward.len() != n {
        return None;
    }
    let ccw = signed_area(poly) > 0.0;
    let lines: Vec<(DVec2, DVec2)> = (0..n)
        .map(|i| {
            let a = poly[i];
            let b = poly[(i + 1) % n];
            let d = (b - a).normalize_or_zero();
            let inn = if ccw {
                DVec2::new(-d.y, d.x)
            } else {
                DVec2::new(d.y, -d.x)
            };
            (a + inn * inward[i], d)
        })
        .collect();
    let out: Vec<DVec2> = (0..n)
        .map(|i| {
            let prev = lines[(i + n - 1) % n];
            let cur = lines[i];
            line_intersection(prev.0, prev.1, cur.0, cur.1).unwrap_or(cur.0)
        })
        .collect();
    let (a0, a1) = (signed_area(poly), signed_area(&out));
    (a1.signum() == a0.signum() && a1.abs() > 1e-9).then_some(out)
}

/// Split a convex polygon by the line through `p` with direction `d`.
/// Returns (left part, right part) in math orientation; either may be empty.
pub fn split_convex(poly: &[DVec2], p: DVec2, d: DVec2) -> (Vec<DVec2>, Vec<DVec2>) {
    let side = |q: DVec2| cross(d, q - p);
    let (mut left, mut right) = (Vec::new(), Vec::new());
    let n = poly.len();
    for i in 0..n {
        let a = poly[i];
        let b = poly[(i + 1) % n];
        let (sa, sb) = (side(a), side(b));
        // Points within EPS of the line belong to both sides; a crossing is
        // only inserted between points clearly on opposite sides.
        const EPS: f64 = 1e-12;
        if sa >= -EPS {
            left.push(a);
        }
        if sa <= EPS {
            right.push(a);
        }
        if (sa > EPS && sb < -EPS) || (sa < -EPS && sb > EPS) {
            let x = a + (b - a) * (sa / (sa - sb));
            left.push(x);
            right.push(x);
        }
    }
    let clean = |v: Vec<DVec2>| {
        if v.len() >= 3 && area(&v) > 1e-10 {
            v
        } else {
            Vec::new()
        }
    };
    (clean(left), clean(right))
}

/// `subject - clip` for convex polygons, as a list of convex pieces.
pub fn subtract_convex(subject: &[DVec2], clip: &[DVec2]) -> Vec<Vec<DVec2>> {
    let mut clip = clip.to_vec();
    if signed_area(&clip) < 0.0 {
        clip.reverse();
    }
    let mut out = Vec::new();
    let mut rest = subject.to_vec();
    for i in 0..clip.len() {
        if rest.is_empty() {
            break;
        }
        let a = clip[i];
        let b = clip[(i + 1) % clip.len()];
        // For a CCW clip polygon its interior is on the left of each edge.
        let (inside, outside) = split_convex(&rest, a, b - a);
        if !outside.is_empty() {
            out.push(outside);
        }
        rest = inside;
    }
    out
}

/// `poly - cuts` as convex pieces. `poly` may be concave; cuts may be
/// concave and may extend beyond `poly`.
pub fn subtract_polygons(poly: &[DVec2], cuts: &[Vec<DVec2>]) -> Vec<Vec<DVec2>> {
    let tri = |p: &[DVec2]| -> Vec<Vec<DVec2>> {
        crate::triangulate::triangulate(p)
            .chunks(3)
            .map(|t| t.iter().map(|&i| p[i as usize]).collect())
            .collect()
    };
    let mut pieces = tri(poly);
    for cut in cuts {
        let (cmin, cmax) = bbox(cut);
        for part in tri(cut) {
            let mut next = Vec::with_capacity(pieces.len());
            for piece in pieces {
                let (pmin, pmax) = bbox(&piece);
                if pmax.x < cmin.x || pmin.x > cmax.x || pmax.y < cmin.y || pmin.y > cmax.y {
                    next.push(piece);
                } else {
                    next.extend(subtract_convex(&piece, &part));
                }
            }
            pieces = next;
        }
    }
    pieces
}

/// Parts of segment `a-b` (as parameter intervals) split at every crossing
/// with the edges of `polys`, keeping those whose probe point passes `keep`.
/// The probe is the interval midpoint nudged by `nudge` (a plan offset).
pub fn split_segment_by(
    a: DVec2,
    b: DVec2,
    polys: &[&[DVec2]],
    nudge: DVec2,
    keep: impl Fn(DVec2) -> bool,
) -> Vec<(DVec2, DVec2)> {
    let mut ts = vec![0.0, 1.0];
    for poly in polys {
        for i in 0..poly.len() {
            let (c, d) = (poly[i], poly[(i + 1) % poly.len()]);
            if let Some((t, _)) = crate::segment::segment_intersection(a, b, c, d, 1e-9) {
                ts.push(t);
            }
        }
    }
    ts.sort_by(|x, y| x.partial_cmp(y).unwrap());
    ts.dedup_by(|x, y| (*x - *y).abs() < 1e-9);
    ts.windows(2)
        .filter_map(|w| {
            let (p, q) = (a + (b - a) * w[0], a + (b - a) * w[1]);
            keep((p + q) * 0.5 + nudge).then_some((p, q))
        })
        .collect()
}

/// Offset each edge of a CCW polygon inward by its own distance
/// (`offsets[i]` applies to edge `i -> i+1`). Returns `None` if the result
/// degenerates (inverted or collapsed), in which case callers should fall back
/// to the original polygon.
pub fn inset_per_edge(poly: &[DVec2], offsets: &[f64]) -> Option<Vec<DVec2>> {
    let n = poly.len();
    if n < 3 || offsets.len() != n {
        return None;
    }
    let ccw = signed_area(poly) > 0.0;
    // Inward normal of a CCW polygon is the left perpendicular.
    let lines: Vec<(DVec2, DVec2)> = (0..n)
        .map(|i| {
            let a = poly[i];
            let b = poly[(i + 1) % n];
            let d = (b - a).normalize_or_zero();
            let inward = if ccw {
                DVec2::new(-d.y, d.x)
            } else {
                DVec2::new(d.y, -d.x)
            };
            (a + inward * offsets[i], d)
        })
        .collect();
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let prev = lines[(i + n - 1) % n];
        let cur = lines[i];
        let p = match line_intersection(prev.0, prev.1, cur.0, cur.1) {
            Some(p) => p,
            // Collinear consecutive edges: use the start of the current offset line.
            None => cur.0,
        };
        out.push(p);
    }
    let a0 = signed_area(poly);
    let a1 = signed_area(&out);
    if a1.signum() != a0.signum() || a1.abs() < 1e-6 || a1.abs() > a0.abs() + 1e-9 {
        return None;
    }
    Some(out)
}

/// A point guaranteed (for simple polygons) to lie strictly inside.
pub fn interior_point(poly: &[DVec2]) -> DVec2 {
    let c = centroid(poly);
    if contains_point(poly, c) {
        return c;
    }
    // Fallback: centroid of the largest ear triangle.
    let tris = crate::triangulate::triangulate(poly);
    let mut best = (0.0, c);
    for t in tris.chunks(3) {
        let (a, b, d) = (
            poly[t[0] as usize],
            poly[t[1] as usize],
            poly[t[2] as usize],
        );
        let ar = cross(b - a, d - a).abs() * 0.5;
        if ar > best.0 {
            best = (ar, (a + b + d) / 3.0);
        }
    }
    best.1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(s: f64) -> Vec<DVec2> {
        vec![
            DVec2::new(0.0, 0.0),
            DVec2::new(s, 0.0),
            DVec2::new(s, s),
            DVec2::new(0.0, s),
        ]
    }

    #[test]
    fn area_and_perimeter() {
        let sq = square(4.0);
        assert!((area(&sq) - 16.0).abs() < 1e-12);
        assert!((perimeter(&sq) - 16.0).abs() < 1e-12);
        assert!(signed_area(&sq) > 0.0);
    }

    #[test]
    fn l_shape_area() {
        let l = vec![
            DVec2::new(0.0, 0.0),
            DVec2::new(4.0, 0.0),
            DVec2::new(4.0, 2.0),
            DVec2::new(2.0, 2.0),
            DVec2::new(2.0, 4.0),
            DVec2::new(0.0, 4.0),
        ];
        assert!((area(&l) - 12.0).abs() < 1e-12);
        assert!(contains_point(&l, interior_point(&l)));
    }

    #[test]
    fn inset_square() {
        let sq = square(4.0);
        let inset = inset_per_edge(&sq, &[0.1; 4]).unwrap();
        assert!((area(&inset) - 3.8 * 3.8).abs() < 1e-9);
    }

    #[test]
    fn subtract_rect_from_square_touching_edge() {
        let sq = square(4.0);
        // Hole flush with the left edge and sticking out of it.
        let cut = vec![
            DVec2::new(-1.0, 1.0),
            DVec2::new(1.0, 1.0),
            DVec2::new(1.0, 3.0),
            DVec2::new(-1.0, 3.0),
        ];
        let pieces = subtract_polygons(&sq, &[cut]);
        let a: f64 = pieces.iter().map(|p| area(p)).sum();
        assert!((a - (16.0 - 2.0)).abs() < 1e-9, "{a}");
    }

    #[test]
    fn subtract_l_shape_from_concave_room() {
        let l = vec![
            DVec2::new(0.0, 0.0),
            DVec2::new(6.0, 0.0),
            DVec2::new(6.0, 3.0),
            DVec2::new(3.0, 3.0),
            DVec2::new(3.0, 6.0),
            DVec2::new(0.0, 6.0),
        ];
        let cut = vec![
            DVec2::new(1.0, 1.0),
            DVec2::new(5.0, 1.0),
            DVec2::new(5.0, 2.0),
            DVec2::new(2.0, 2.0),
            DVec2::new(2.0, 5.0),
            DVec2::new(1.0, 5.0),
        ];
        let pieces = subtract_polygons(&l, std::slice::from_ref(&cut));
        let a: f64 = pieces.iter().map(|p| area(p)).sum();
        assert!((a - (27.0 - area(&cut))).abs() < 1e-9, "{a}");
    }

    #[test]
    fn subtraction_is_exact_with_float_noise() {
        let room = vec![
            DVec2::new(0.075, 0.07500000000000018),
            DVec2::new(3.95, 0.075),
            DVec2::new(3.95, 5.925),
            DVec2::new(0.07500000000000018, 5.925),
        ];
        let cut = vec![
            DVec2::new(0.5, 0.8),
            DVec2::new(0.5000000000000002, 5.3),
            DVec2::new(1.5000000000000002, 5.3),
            DVec2::new(1.5, 0.8),
        ];
        let a: f64 = subtract_polygons(&room, &[cut])
            .iter()
            .map(|p| area(p))
            .sum();
        assert!((a - (area(&room) - 4.5)).abs() < 1e-9, "{a}");
    }

    #[test]
    fn offset_grows_square() {
        let grown = offset_per_edge(&square(2.0), &[0.5; 4]).unwrap();
        assert!((area(&grown) - 9.0).abs() < 1e-9);
    }

    #[test]
    fn simplify_removes_collinear() {
        let p = vec![
            DVec2::new(0.0, 0.0),
            DVec2::new(1.0, 0.0),
            DVec2::new(2.0, 0.0),
            DVec2::new(2.0, 2.0),
            DVec2::new(0.0, 2.0),
        ];
        assert_eq!(simplify(&p, 1e-6).len(), 4);
    }
}
