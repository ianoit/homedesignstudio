//! Outline of a union of polygons.
//!
//! Walls are drawn as filled pieces (mitred footprints minus openings) that
//! touch and overlap at joints. A drawing should only stroke the outline of
//! their union: an edge piece is on that outline when exactly one of its two
//! sides lies inside some polygon. Edges are split where other edges cross or
//! touch them, so partly shared edges are handled too.
use glam::DVec2;

const EPS: f64 = 1e-7;

fn cross(a: DVec2, b: DVec2) -> f64 {
    a.x * b.y - a.y * b.x
}

fn inside(poly: &[DVec2], p: DVec2) -> bool {
    let mut c = false;
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        if (a.y > p.y) != (b.y > p.y) {
            let x = a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x);
            if p.x < x {
                c = !c;
            }
        }
    }
    c
}

/// Parameters along `a→b` where segment `c→d` crosses or touches it.
fn splits(a: DVec2, b: DVec2, c: DVec2, d: DVec2, out: &mut Vec<f64>) {
    let r = b - a;
    let s = d - c;
    let rr = r.length_squared();
    if rr < EPS * EPS {
        return;
    }
    let denom = cross(r, s);
    let tol = 1e-9 * (1.0 + rr.sqrt());
    if denom.abs() < tol * s.length().max(1e-12) {
        // Parallel: when collinear, the other segment's ends split this one.
        if cross(c - a, r).abs() < tol * rr.sqrt() {
            for p in [c, d] {
                out.push((p - a).dot(r) / rr);
            }
        }
        return;
    }
    let t = cross(c - a, s) / denom;
    let u = cross(c - a, r) / denom;
    if (-1e-9..=1.0 + 1e-9).contains(&u) {
        out.push(t);
    }
}

/// Boundary of the union as polylines (closed rings repeat their first
/// point at the end). Collinear runs are merged into single segments.
pub fn union_outline(polys: &[Vec<DVec2>]) -> Vec<Vec<DVec2>> {
    let polys: Vec<&Vec<DVec2>> = polys.iter().filter(|p| p.len() >= 3).collect();
    let mut edges = Vec::new();
    for p in &polys {
        for i in 0..p.len() {
            let (a, b) = (p[i], p[(i + 1) % p.len()]);
            if a.distance_squared(b) > EPS * EPS {
                edges.push((a, b));
            }
        }
    }
    // Bounding boxes to skip far polygons and edges quickly.
    let pbox: Vec<(DVec2, DVec2)> = polys
        .iter()
        .map(|p| {
            p.iter()
                .fold((p[0], p[0]), |(lo, hi), q| (lo.min(*q), hi.max(*q)))
        })
        .collect();
    let ebox: Vec<(DVec2, DVec2)> = edges.iter().map(|(a, b)| (a.min(*b), a.max(*b))).collect();
    let near = |a: &(DVec2, DVec2), b: &(DVec2, DVec2), m: f64| {
        a.0.x <= b.1.x + m && b.0.x <= a.1.x + m && a.0.y <= b.1.y + m && b.0.y <= a.1.y + m
    };
    let inside_any = |p: DVec2| {
        polys
            .iter()
            .zip(&pbox)
            .any(|(poly, bb)| near(&(p, p), bb, 0.0) && inside(poly, p))
    };
    let mut segs: Vec<(DVec2, DVec2)> = Vec::new();
    for (i, &(a, b)) in edges.iter().enumerate() {
        let mut ts = vec![0.0, 1.0];
        for (j, &(c, d)) in edges.iter().enumerate() {
            if i != j && near(&ebox[i], &ebox[j], 1e-6) {
                splits(a, b, c, d, &mut ts);
            }
        }
        ts.retain(|t| (0.0..=1.0).contains(t));
        ts.sort_by(|x, y| x.partial_cmp(y).unwrap());
        ts.dedup_by(|x, y| (*x - *y).abs() < 1e-9);
        let len = a.distance(b);
        let n = DVec2::new(-(b - a).y, (b - a).x) / len;
        let delta = 1e-5;
        for w in ts.windows(2) {
            if (w[1] - w[0]) * len < 1e-6 {
                continue;
            }
            let p = a.lerp(b, w[0]);
            let q = a.lerp(b, w[1]);
            let m = (p + q) * 0.5;
            if inside_any(m + n * delta) != inside_any(m - n * delta) {
                segs.push((p, q));
            }
        }
    }
    chain(dedup(segs))
}

fn key(p: DVec2) -> (i64, i64) {
    ((p.x * 1e5).round() as i64, (p.y * 1e5).round() as i64)
}

fn dedup(segs: Vec<(DVec2, DVec2)>) -> Vec<(DVec2, DVec2)> {
    let mut seen = std::collections::HashSet::new();
    segs.into_iter()
        .filter(|(a, b)| {
            let (ka, kb) = (key(*a), key(*b));
            seen.insert(if ka <= kb { (ka, kb) } else { (kb, ka) })
        })
        .collect()
}

/// Join segments that share end points into polylines, then drop points
/// in the middle of straight runs.
fn chain(segs: Vec<(DVec2, DVec2)>) -> Vec<Vec<DVec2>> {
    use std::collections::HashMap;
    let mut at: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (i, (a, b)) in segs.iter().enumerate() {
        at.entry(key(*a)).or_default().push(i);
        at.entry(key(*b)).or_default().push(i);
    }
    let mut used = vec![false; segs.len()];
    let mut out = Vec::new();
    // Start open chains at points with an odd number of segments first.
    let mut order: Vec<usize> = (0..segs.len()).collect();
    order.sort_by_key(|&i| {
        let odd = |p: DVec2| !at[&key(p)].len().is_multiple_of(2);
        !(odd(segs[i].0) || odd(segs[i].1))
    });
    for start in order {
        if used[start] {
            continue;
        }
        used[start] = true;
        let (a, b) = segs[start];
        let (a, b) = if !at[&key(b)].len().is_multiple_of(2) && at[&key(a)].len().is_multiple_of(2)
        {
            (b, a)
        } else {
            (a, b)
        };
        let mut line = vec![a, b];
        // Extend forwards, then backwards.
        for dir in 0..2 {
            loop {
                let end = if dir == 0 {
                    *line.last().unwrap()
                } else {
                    line[0]
                };
                let next = at[&key(end)].iter().copied().find(|&j| !used[j]);
                let Some(j) = next else { break };
                used[j] = true;
                let (p, q) = segs[j];
                let other = if key(p) == key(end) { q } else { p };
                if dir == 0 {
                    line.push(other);
                } else {
                    line.insert(0, other);
                }
            }
        }
        out.push(simplify(line));
    }
    out
}

fn simplify(line: Vec<DVec2>) -> Vec<DVec2> {
    let closed = line.len() > 3 && key(line[0]) == key(*line.last().unwrap());
    let mut pts: Vec<DVec2> = Vec::with_capacity(line.len());
    for p in line {
        while pts.len() >= 2 {
            let a = pts[pts.len() - 2];
            let b = pts[pts.len() - 1];
            if cross(b - a, p - b).abs() < 1e-9 * (1.0 + a.distance(p)) && (b - a).dot(p - b) > 0.0
            {
                pts.pop();
            } else {
                break;
            }
        }
        pts.push(p);
    }
    if closed && pts.len() >= 4 {
        // The start point may sit in the middle of a straight run.
        let n = pts.len() - 1; // last == first
        let (a, b, c) = (pts[n - 1], pts[0], pts[1]);
        if cross(b - a, c - b).abs() < 1e-9 * (1.0 + a.distance(c)) && (b - a).dot(c - b) > 0.0 {
            pts.remove(0);
            pts.pop();
            pts.push(pts[0]);
        }
    }
    pts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<DVec2> {
        vec![
            DVec2::new(x0, y0),
            DVec2::new(x1, y0),
            DVec2::new(x1, y1),
            DVec2::new(x0, y1),
        ]
    }

    fn total_len(lines: &[Vec<DVec2>]) -> f64 {
        lines
            .iter()
            .map(|l| l.windows(2).map(|w| w[0].distance(w[1])).sum::<f64>())
            .sum()
    }

    #[test]
    fn touching_rectangles_lose_their_shared_edge() {
        let out = union_outline(&[rect(0.0, 0.0, 2.0, 1.0), rect(2.0, 0.0, 4.0, 1.0)]);
        assert_eq!(out.len(), 1);
        assert!((total_len(&out) - 10.0).abs() < 1e-9);
        // One closed ring with four corners after merging straight runs.
        assert_eq!(out[0].len(), 5);
    }

    #[test]
    fn a_tee_joint_and_an_overlap() {
        // A wall ending against the side of another (T): 8.4 + 6.0 − 2 × 0.2.
        let a = rect(0.0, 0.0, 4.0, 0.2);
        let b = rect(1.9, 0.2, 2.1, 3.0);
        let out = union_outline(&[a.clone(), b]);
        assert!((total_len(&out) - 14.0).abs() < 1e-9);
        // Overlapping rectangles: perimeter of the combined L-ish shape.
        let c = rect(3.5, -0.1, 4.5, 0.1);
        let out = union_outline(&[a, c]);
        // 3.5 along a, up 0.1, across c 1.0, down 0.2, back 0.5, down 0.1,
        // a's far side 4.0 and its end 0.2.
        let expect = 3.5 + 0.1 + 1.0 + 0.2 + 0.5 + 0.1 + 4.0 + 0.2;
        assert!(
            (total_len(&out) - expect).abs() < 1e-9,
            "{}",
            total_len(&out)
        );
    }

    #[test]
    fn a_doorway_leaves_two_jambs() {
        // A wall with a gap: two pieces that do not touch.
        let out = union_outline(&[rect(0.0, 0.0, 1.0, 0.2), rect(2.0, 0.0, 3.0, 0.2)]);
        assert_eq!(out.len(), 2);
        assert!((total_len(&out) - 4.8).abs() < 1e-9);
    }

    #[test]
    fn mitred_l_corner_is_one_ring() {
        // Mitred corner: two quads sharing the diagonal.
        let a = vec![
            DVec2::new(0.0, 0.0),
            DVec2::new(4.0, 0.0),
            DVec2::new(3.8, 0.2),
            DVec2::new(0.0, 0.2),
        ];
        let b = vec![
            DVec2::new(4.0, 0.0),
            DVec2::new(4.0, 3.0),
            DVec2::new(3.8, 3.0),
            DVec2::new(3.8, 0.2),
        ];
        let out = union_outline(&[a, b]);
        assert_eq!(out.len(), 1);
        let ring = &out[0];
        assert_eq!(key(ring[0]), key(*ring.last().unwrap()));
        // 6 corners of the L.
        assert_eq!(ring.len(), 7);
        assert!((total_len(&out) - (4.0 + 3.0 + 0.2 + 2.8 + 3.8 + 0.2)).abs() < 1e-9);
    }
}
