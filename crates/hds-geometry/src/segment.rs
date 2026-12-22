//! Line / segment utilities.
use glam::DVec2;

/// 2D cross product (z component).
#[inline]
pub fn cross(a: DVec2, b: DVec2) -> f64 {
    a.x * b.y - a.y * b.x
}

/// Left-hand perpendicular (rotates +90° in math orientation).
#[inline]
pub fn perp(v: DVec2) -> DVec2 {
    DVec2::new(-v.y, v.x)
}

/// Intersection of two infinite lines `p + t*r` and `q + u*s`.
/// Returns `None` when (nearly) parallel.
pub fn line_intersection(p: DVec2, r: DVec2, q: DVec2, s: DVec2) -> Option<DVec2> {
    let denom = cross(r, s);
    if denom.abs() < 1e-12 {
        return None;
    }
    let t = cross(q - p, s) / denom;
    Some(p + r * t)
}

/// Parameters `(t, u)` of the intersection of segments `a0-a1` and `b0-b1`,
/// if they intersect (inclusive, with tolerance `eps` in metres).
pub fn segment_intersection(
    a0: DVec2,
    a1: DVec2,
    b0: DVec2,
    b1: DVec2,
    eps: f64,
) -> Option<(f64, f64)> {
    let r = a1 - a0;
    let s = b1 - b0;
    let denom = cross(r, s);
    if denom.abs() < 1e-12 {
        return None; // parallel or collinear: handled separately by callers
    }
    let t = cross(b0 - a0, s) / denom;
    let u = cross(b0 - a0, r) / denom;
    let et = eps / r.length().max(1e-12);
    let eu = eps / s.length().max(1e-12);
    if t >= -et && t <= 1.0 + et && u >= -eu && u <= 1.0 + eu {
        Some((t.clamp(0.0, 1.0), u.clamp(0.0, 1.0)))
    } else {
        None
    }
}

/// Parameter of the projection of `p` onto segment `a-b`, clamped to [0, 1].
pub fn project_param(p: DVec2, a: DVec2, b: DVec2) -> f64 {
    let ab = b - a;
    let l2 = ab.length_squared();
    if l2 < 1e-18 {
        return 0.0;
    }
    ((p - a).dot(ab) / l2).clamp(0.0, 1.0)
}

/// Distance from point `p` to segment `a-b`.
pub fn point_segment_distance(p: DVec2, a: DVec2, b: DVec2) -> f64 {
    let t = project_param(p, a, b);
    (a + (b - a) * t).distance(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crossing_segments() {
        let r = segment_intersection(
            DVec2::new(0.0, 0.0),
            DVec2::new(2.0, 0.0),
            DVec2::new(1.0, -1.0),
            DVec2::new(1.0, 1.0),
            1e-6,
        )
        .unwrap();
        assert!((r.0 - 0.5).abs() < 1e-9 && (r.1 - 0.5).abs() < 1e-9);
    }

    #[test]
    fn disjoint_segments() {
        assert!(segment_intersection(
            DVec2::new(0.0, 0.0),
            DVec2::new(1.0, 0.0),
            DVec2::new(2.0, -1.0),
            DVec2::new(2.0, 1.0),
            1e-6,
        )
        .is_none());
    }

    #[test]
    fn distance_to_segment() {
        let d = point_segment_distance(DVec2::new(0.5, 1.0), DVec2::ZERO, DVec2::new(1.0, 0.0));
        assert!((d - 1.0).abs() < 1e-12);
    }
}
