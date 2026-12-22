//! Ear-clipping triangulation for simple polygons (no holes).
use glam::DVec2;

use crate::polygon::signed_area;
use crate::segment::cross;

fn point_in_triangle(p: DVec2, a: DVec2, b: DVec2, c: DVec2) -> bool {
    let d1 = cross(b - a, p - a);
    let d2 = cross(c - b, p - b);
    let d3 = cross(a - c, p - c);
    let has_neg = d1 < -1e-12 || d2 < -1e-12 || d3 < -1e-12;
    let has_pos = d1 > 1e-12 || d2 > 1e-12 || d3 > 1e-12;
    !(has_neg && has_pos)
}

/// Triangulate a simple polygon. Returned indices refer to `poly` and every
/// triangle is counter-clockwise in math orientation.
pub fn triangulate(poly: &[DVec2]) -> Vec<u32> {
    let n = poly.len();
    if n < 3 {
        return Vec::new();
    }
    let mut idx: Vec<usize> = (0..n).collect();
    if signed_area(poly) < 0.0 {
        idx.reverse();
    }
    let mut out = Vec::with_capacity((n - 2) * 3);
    let mut guard = 0usize;
    while idx.len() > 3 && guard < n * n {
        guard += 1;
        let m = idx.len();
        let mut clipped = false;
        for i in 0..m {
            let (ia, ib, ic) = (idx[(i + m - 1) % m], idx[i], idx[(i + 1) % m]);
            let (a, b, c) = (poly[ia], poly[ib], poly[ic]);
            let cr = cross(b - a, c - b);
            if cr <= 1e-14 {
                continue; // reflex or degenerate
            }
            let blocked = idx.iter().any(|&j| {
                j != ia && j != ib && j != ic && point_in_triangle(poly[j], a, b, c)
                    && poly[j] != a && poly[j] != b && poly[j] != c
            });
            if blocked {
                continue;
            }
            out.extend_from_slice(&[ia as u32, ib as u32, ic as u32]);
            idx.remove(i);
            clipped = true;
            break;
        }
        if !clipped {
            // Degenerate input (collinear runs): drop the flattest vertex.
            let m = idx.len();
            let (mut best, mut best_cr) = (0, f64::INFINITY);
            for i in 0..m {
                let (a, b, c) = (poly[idx[(i + m - 1) % m]], poly[idx[i]], poly[idx[(i + 1) % m]]);
                let cr = cross(b - a, c - b).abs();
                if cr < best_cr {
                    best_cr = cr;
                    best = i;
                }
            }
            idx.remove(best);
        }
    }
    if idx.len() == 3 {
        let (a, b, c) = (poly[idx[0]], poly[idx[1]], poly[idx[2]]);
        if cross(b - a, c - b).abs() > 1e-14 {
            out.extend(idx.iter().map(|&i| i as u32));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::polygon::area;

    fn tri_area(poly: &[DVec2], t: &[u32]) -> f64 {
        t.chunks(3)
            .map(|c| {
                let (a, b, d) = (poly[c[0] as usize], poly[c[1] as usize], poly[c[2] as usize]);
                cross(b - a, d - a) * 0.5
            })
            .sum()
    }

    #[test]
    fn concave_polygon_area_preserved() {
        let l = vec![
            DVec2::new(0.0, 0.0), DVec2::new(4.0, 0.0), DVec2::new(4.0, 2.0),
            DVec2::new(2.0, 2.0), DVec2::new(2.0, 4.0), DVec2::new(0.0, 4.0),
        ];
        let t = triangulate(&l);
        assert_eq!(t.len(), 12);
        assert!((tri_area(&l, &t) - area(&l)).abs() < 1e-9);
    }

    #[test]
    fn clockwise_input_gives_ccw_triangles() {
        let sq = vec![DVec2::new(0.0, 0.0), DVec2::new(0.0, 1.0), DVec2::new(1.0, 1.0), DVec2::new(1.0, 0.0)];
        let t = triangulate(&sq);
        assert!(tri_area(&sq, &t) > 0.99);
    }
}
