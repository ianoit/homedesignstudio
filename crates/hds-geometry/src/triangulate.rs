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
                j != ia
                    && j != ib
                    && j != ic
                    && point_in_triangle(poly[j], a, b, c)
                    && poly[j] != a
                    && poly[j] != b
                    && poly[j] != c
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
                let (a, b, c) = (
                    poly[idx[(i + m - 1) % m]],
                    poly[idx[i]],
                    poly[idx[(i + 1) % m]],
                );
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

/// Merge holes into the outer polygon with zero-width bridges so the result
/// can be ear-clipped. Returns the merged vertex list (outer CCW, holes CW).
/// Holes must lie strictly inside `outer` and must not overlap each other.
pub fn bridge_holes(outer: &[DVec2], holes: &[Vec<DVec2>]) -> Vec<DVec2> {
    let mut poly: Vec<DVec2> = outer.to_vec();
    if signed_area(&poly) < 0.0 {
        poly.reverse();
    }
    let mut hs: Vec<Vec<DVec2>> = holes
        .iter()
        .filter(|h| h.len() >= 3)
        .map(|h| {
            let mut h = h.clone();
            if signed_area(&h) > 0.0 {
                h.reverse();
            }
            h
        })
        .collect();
    // Process holes from right to left (classic Eberly order).
    hs.sort_by(|a, b| {
        let ma = a.iter().map(|p| p.x).fold(f64::MIN, f64::max);
        let mb = b.iter().map(|p| p.x).fold(f64::MIN, f64::max);
        mb.partial_cmp(&ma).unwrap()
    });
    for (hi, h) in hs.iter().enumerate() {
        let mi = (0..h.len())
            .max_by(|&i, &j| h[i].x.partial_cmp(&h[j].x).unwrap())
            .unwrap();
        let m = h[mi];
        // Candidate polygon vertices ordered by distance; take the first one
        // whose bridge segment crosses no edge.
        let mut cands: Vec<usize> = (0..poly.len()).collect();
        cands.sort_by(|&a, &b| {
            poly[a]
                .distance(m)
                .partial_cmp(&poly[b].distance(m))
                .unwrap()
        });
        let others: Vec<&Vec<DVec2>> = hs.iter().skip(hi + 1).collect();
        let crosses = |p: DVec2| -> bool {
            let edges = |pts: &[DVec2]| -> Vec<(DVec2, DVec2)> {
                (0..pts.len())
                    .map(|i| (pts[i], pts[(i + 1) % pts.len()]))
                    .collect()
            };
            let mut all = edges(&poly);
            all.extend(edges(h));
            for o in &others {
                all.extend(edges(o));
            }
            all.iter().any(|&(a, b)| {
                if a == p || b == p || a == m || b == m {
                    return false;
                }
                proper_intersect(p, m, a, b)
            })
        };
        let Some(pi) = cands.into_iter().find(|&i| !crosses(poly[i])) else {
            continue;
        };
        let mut merged = Vec::with_capacity(poly.len() + h.len() + 2);
        merged.extend_from_slice(&poly[..=pi]);
        for k in 0..=h.len() {
            merged.push(h[(mi + k) % h.len()]);
        }
        merged.extend_from_slice(&poly[pi..]);
        poly = merged;
    }
    poly
}

fn proper_intersect(p1: DVec2, p2: DVec2, q1: DVec2, q2: DVec2) -> bool {
    let d1 = cross(q2 - q1, p1 - q1);
    let d2 = cross(q2 - q1, p2 - q1);
    let d3 = cross(p2 - p1, q1 - p1);
    let d4 = cross(p2 - p1, q2 - p1);
    ((d1 > 1e-12 && d2 < -1e-12) || (d1 < -1e-12 && d2 > 1e-12))
        && ((d3 > 1e-12 && d4 < -1e-12) || (d3 < -1e-12 && d4 > 1e-12))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::polygon::area;

    fn tri_area(poly: &[DVec2], t: &[u32]) -> f64 {
        t.chunks(3)
            .map(|c| {
                let (a, b, d) = (
                    poly[c[0] as usize],
                    poly[c[1] as usize],
                    poly[c[2] as usize],
                );
                cross(b - a, d - a) * 0.5
            })
            .sum()
    }

    #[test]
    fn concave_polygon_area_preserved() {
        let l = vec![
            DVec2::new(0.0, 0.0),
            DVec2::new(4.0, 0.0),
            DVec2::new(4.0, 2.0),
            DVec2::new(2.0, 2.0),
            DVec2::new(2.0, 4.0),
            DVec2::new(0.0, 4.0),
        ];
        let t = triangulate(&l);
        assert_eq!(t.len(), 12);
        assert!((tri_area(&l, &t) - area(&l)).abs() < 1e-9);
    }

    #[test]
    fn square_with_hole_area() {
        let outer = vec![
            DVec2::new(0.0, 0.0),
            DVec2::new(10.0, 0.0),
            DVec2::new(10.0, 10.0),
            DVec2::new(0.0, 10.0),
        ];
        let h1 = vec![
            DVec2::new(2.0, 2.0),
            DVec2::new(4.0, 2.0),
            DVec2::new(4.0, 5.0),
            DVec2::new(2.0, 5.0),
        ];
        let h2 = vec![
            DVec2::new(6.0, 6.0),
            DVec2::new(8.0, 6.0),
            DVec2::new(8.0, 8.0),
            DVec2::new(6.0, 8.0),
        ];
        let merged = bridge_holes(&outer, &[h1, h2]);
        let t = triangulate(&merged);
        assert!(
            (tri_area(&merged, &t) - (100.0 - 6.0 - 4.0)).abs() < 1e-9,
            "{}",
            tri_area(&merged, &t)
        );
    }

    #[test]
    fn clockwise_input_gives_ccw_triangles() {
        let sq = vec![
            DVec2::new(0.0, 0.0),
            DVec2::new(0.0, 1.0),
            DVec2::new(1.0, 1.0),
            DVec2::new(1.0, 0.0),
        ];
        let t = triangulate(&sq);
        assert!(tri_area(&sq, &t) > 0.99);
    }
}
