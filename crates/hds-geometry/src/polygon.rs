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
        if pts.last().map_or(true, |l: &DVec2| l.distance(p) > eps) {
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
            let inward = if ccw { DVec2::new(-d.y, d.x) } else { DVec2::new(d.y, -d.x) };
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
        let (a, b, d) = (poly[t[0] as usize], poly[t[1] as usize], poly[t[2] as usize]);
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
        vec![DVec2::new(0.0, 0.0), DVec2::new(s, 0.0), DVec2::new(s, s), DVec2::new(0.0, s)]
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
            DVec2::new(0.0, 0.0), DVec2::new(4.0, 0.0), DVec2::new(4.0, 2.0),
            DVec2::new(2.0, 2.0), DVec2::new(2.0, 4.0), DVec2::new(0.0, 4.0),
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
    fn simplify_removes_collinear() {
        let p = vec![
            DVec2::new(0.0, 0.0), DVec2::new(1.0, 0.0), DVec2::new(2.0, 0.0),
            DVec2::new(2.0, 2.0), DVec2::new(0.0, 2.0),
        ];
        assert_eq!(simplify(&p, 1e-6).len(), 4);
    }
}
