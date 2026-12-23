//! DXF writer (AutoCAD R12 / AC1009, ASCII), the most widely readable
//! flavour. Coordinates are model millimetres with y up (north up when the
//! plan's north is up). Texts and dashes are sized for a 1:`n` print.
//!
//! Wall and column fills become SOLID entities (convex pieces split into
//! triangles); other fills (room colours) are left out, as CAD users expect.
//! A pen drawn in the same colour as its fill only hides seams between fill
//! pieces in SVG/PDF and is not written.
use std::fmt::Write;

use glam::DVec2;

use crate::drawing::{winansi, Drawing, HAlign, Layer, Shape, VAlign};

struct Out {
    s: String,
}

impl Out {
    fn g(&mut self, code: i32, v: impl std::fmt::Display) {
        let _ = write!(self.s, "{code}\r\n{v}\r\n");
    }
    fn f(&mut self, code: i32, v: f64) {
        let v = if v.abs() < 1e-9 { 0.0 } else { v };
        let s = format!("{v:.4}");
        let s = s.trim_end_matches('0').trim_end_matches('.');
        self.g(code, if s.is_empty() || s == "-" { "0" } else { s });
    }
    fn pt(&mut self, base: i32, p: DVec2) {
        self.f(base, p.x);
        self.f(base + 10, p.y);
    }
}

/// Model metres (plan, y down) → DXF millimetres (y up).
fn to_dxf(p: DVec2) -> DVec2 {
    DVec2::new(p.x * 1000.0, -p.y * 1000.0)
}

/// R12 layer names: letters, digits, `$`, `-` and `_`.
pub fn layer_name(prefix: &str, l: Layer) -> String {
    let clean: String = prefix
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '$' {
                c.to_ascii_uppercase()
            } else {
                '_'
            }
        })
        .collect();
    if clean.is_empty() {
        l.name().to_string()
    } else {
        format!("{clean}-{}", l.name())
    }
}

fn convex(poly: &[DVec2]) -> bool {
    let n = poly.len();
    let mut sign = 0.0;
    for i in 0..n {
        let a = poly[i];
        let b = poly[(i + 1) % n];
        let c = poly[(i + 2) % n];
        let z = (b - a).perp_dot(c - b);
        if z.abs() > 1e-12 {
            if sign != 0.0 && z.signum() != sign {
                return false;
            }
            sign = z.signum();
        }
    }
    true
}

/// Write floors as one DXF. Each `(prefix, drawing)` gets its own set of
/// layers (`<prefix>-A-WALL`, …); all share the same coordinates so floors
/// line up when their layers are switched on together.
pub fn drawings_dxf(floors: &[(String, &Drawing)], n: u32) -> String {
    let n = n.max(1) as f64;
    let mut layers: Vec<(String, Layer)> = Vec::new();
    for (prefix, d) in floors {
        for l in Layer::ALL {
            if d.items.iter().any(|i| i.layer == l) {
                layers.push((layer_name(prefix, l), l));
            }
        }
    }
    let mut lo = DVec2::splat(f64::INFINITY);
    let mut hi = DVec2::splat(f64::NEG_INFINITY);
    for (_, d) in floors {
        if let Some((a, b)) = d.bounds() {
            for p in [to_dxf(a), to_dxf(b)] {
                lo = lo.min(p);
                hi = hi.max(p);
            }
        }
    }
    if !lo.is_finite() {
        lo = DVec2::ZERO;
        hi = DVec2::ZERO;
    }

    let mut o = Out { s: String::new() };
    // Header.
    o.g(0, "SECTION");
    o.g(2, "HEADER");
    o.g(9, "$ACADVER");
    o.g(1, "AC1009");
    o.g(9, "$DWGCODEPAGE");
    o.g(3, "ANSI_1252");
    o.g(9, "$EXTMIN");
    o.pt(10, lo);
    o.f(30, 0.0);
    o.g(9, "$EXTMAX");
    o.pt(10, hi);
    o.f(30, 0.0);
    o.g(9, "$LTSCALE");
    o.f(40, 1.0);
    o.g(0, "ENDSEC");
    // Tables: line types and layers.
    o.g(0, "SECTION");
    o.g(2, "TABLES");
    o.g(0, "TABLE");
    o.g(2, "LTYPE");
    o.g(70, 2);
    for (name, desc, pattern) in [
        ("CONTINUOUS", "Solid line", vec![]),
        ("DASHED", "Dashed __ __ __", vec![2.0 * n, -1.2 * n]),
    ] {
        o.g(0, "LTYPE");
        o.g(2, name);
        o.g(70, 0);
        o.g(3, desc);
        o.g(72, 65);
        o.g(73, pattern.len());
        o.f(40, pattern.iter().map(|v: &f64| v.abs()).sum());
        for v in pattern {
            o.f(49, v);
        }
    }
    o.g(0, "ENDTAB");
    o.g(0, "TABLE");
    o.g(2, "LAYER");
    o.g(70, layers.len() + 1);
    o.g(0, "LAYER");
    o.g(2, "0");
    o.g(70, 0);
    o.g(62, 7);
    o.g(6, "CONTINUOUS");
    for (name, l) in &layers {
        o.g(0, "LAYER");
        o.g(2, name);
        o.g(70, 0);
        o.g(62, l.aci());
        o.g(6, "CONTINUOUS");
    }
    o.g(0, "ENDTAB");
    o.g(0, "TABLE");
    o.g(2, "STYLE");
    o.g(70, 1);
    o.g(0, "STYLE");
    o.g(2, "STANDARD");
    o.g(70, 0);
    o.f(40, 0.0);
    o.f(41, 1.0);
    o.f(50, 0.0);
    o.g(71, 0);
    o.f(42, 2.5);
    o.g(3, "txt");
    o.g(4, "");
    o.g(0, "ENDTAB");
    o.g(0, "ENDSEC");

    // Entities.
    o.g(0, "SECTION");
    o.g(2, "ENTITIES");
    for (prefix, d) in floors {
        for it in &d.items {
            let layer = layer_name(prefix, it.layer);
            let common = |o: &mut Out, dashed: bool| {
                o.g(8, &layer);
                if dashed {
                    o.g(6, "DASHED");
                }
            };
            match &it.shape {
                Shape::Area { rings, fill, pen } => {
                    if fill.is_some() && matches!(it.layer, Layer::Walls | Layer::Columns) {
                        for r in rings.iter().filter(|r| r.len() >= 3) {
                            let tris: Vec<[DVec2; 3]> = if convex(r) {
                                (1..r.len() - 1).map(|i| [r[0], r[i], r[i + 1]]).collect()
                            } else {
                                hds_geometry::triangulate::triangulate(r)
                                    .chunks(3)
                                    .map(|t| [r[t[0] as usize], r[t[1] as usize], r[t[2] as usize]])
                                    .collect()
                            };
                            for [a, b, c] in tris {
                                o.g(0, "SOLID");
                                common(&mut o, false);
                                o.pt(10, to_dxf(a));
                                o.pt(11, to_dxf(b));
                                o.pt(12, to_dxf(c));
                                o.pt(13, to_dxf(c));
                            }
                        }
                    }
                    if let Some(p) = pen {
                        if Some(p.color) == *fill {
                            continue;
                        }
                        for r in rings.iter().filter(|r| r.len() >= 2) {
                            polyline(&mut o, &layer, r, true, p.dash.is_some());
                        }
                    }
                }
                Shape::Line { pts, pen } => {
                    if pts.len() == 2 {
                        o.g(0, "LINE");
                        common(&mut o, pen.dash.is_some());
                        o.pt(10, to_dxf(pts[0]));
                        o.pt(11, to_dxf(pts[1]));
                    } else {
                        let closed = pts.len() > 3 && pts[0].distance(*pts.last().unwrap()) < 1e-9;
                        let pts = if closed {
                            &pts[..pts.len() - 1]
                        } else {
                            &pts[..]
                        };
                        polyline(&mut o, &layer, pts, closed, pen.dash.is_some());
                    }
                }
                Shape::Arc {
                    center,
                    radius,
                    a0,
                    a1,
                    pen,
                } => {
                    // y flips, so the plan's angle range [a0, a1] becomes
                    // [−a1, −a0] counter-clockwise in DXF.
                    o.g(0, "ARC");
                    common(&mut o, pen.dash.is_some());
                    o.pt(10, to_dxf(*center));
                    o.f(40, radius * 1000.0);
                    o.f(50, (-a1).to_degrees().rem_euclid(360.0));
                    o.f(51, (-a0).to_degrees().rem_euclid(360.0));
                }
                Shape::Circle {
                    center,
                    radius,
                    pen,
                    ..
                } => {
                    o.g(0, "CIRCLE");
                    common(&mut o, pen.as_ref().is_some_and(|p| p.dash.is_some()));
                    o.pt(10, to_dxf(*center));
                    o.f(40, radius * 1000.0);
                }
                Shape::Text {
                    at,
                    text,
                    size,
                    angle,
                    h,
                    v,
                    ..
                } => {
                    // Cap height of the printed text, in model millimetres.
                    let height = size * 0.718 * n;
                    let text: String = winansi(text).into_iter().map(|b| b as char).collect();
                    let text = text.replace('%', "%%");
                    o.g(0, "TEXT");
                    common(&mut o, false);
                    o.pt(10, to_dxf(*at));
                    o.f(40, height);
                    o.g(1, text);
                    if angle.abs() > 1e-9 {
                        o.f(50, *angle);
                    }
                    let hj = match h {
                        HAlign::Left => 0,
                        HAlign::Center => 1,
                        HAlign::Right => 2,
                    };
                    let vj = match v {
                        VAlign::Baseline => 0,
                        VAlign::Middle => 2,
                        VAlign::Top => 3,
                    };
                    if hj != 0 || vj != 0 {
                        o.g(72, hj);
                        o.pt(11, to_dxf(*at));
                        o.g(73, vj);
                    }
                }
                Shape::Image { .. } => {}
            }
        }
    }
    o.g(0, "ENDSEC");
    o.g(0, "EOF");
    // The DXF code page is Windows-1252: map back to bytes 0x80-0xFF.
    o.s
}

/// DXF text as Windows-1252 bytes (the writer builds it from WinAnsi
/// characters, so every char fits in one byte).
pub fn dxf_bytes(s: &str) -> Vec<u8> {
    s.chars().map(|c| c as u32 as u8).collect()
}

fn polyline(o: &mut Out, layer: &str, pts: &[DVec2], closed: bool, dashed: bool) {
    o.g(0, "POLYLINE");
    o.g(8, layer);
    if dashed {
        o.g(6, "DASHED");
    }
    o.g(66, 1);
    o.f(10, 0.0);
    o.f(20, 0.0);
    o.f(30, 0.0);
    o.g(70, if closed { 1 } else { 0 });
    for p in pts {
        o.g(0, "VERTEX");
        o.g(8, layer);
        o.pt(10, to_dxf(*p));
        o.f(30, 0.0);
    }
    o.g(0, "SEQEND");
    o.g(8, layer);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drawing::{Pen, Rgb};

    #[test]
    fn layers_entities_and_units() {
        let mut d = Drawing::default();
        let sq = vec![
            DVec2::ZERO,
            DVec2::new(1.0, 0.0),
            DVec2::new(1.0, 0.2),
            DVec2::new(0.0, 0.2),
        ];
        d.area(
            Layer::Walls,
            vec![sq.clone()],
            Some(Rgb::BLACK),
            Some(Pen::solid(Rgb::BLACK, 0.05)),
        );
        d.line(
            Layer::Walls,
            vec![sq[0], sq[1], sq[2], sq[3], sq[0]],
            Pen::solid(Rgb::BLACK, 0.35),
        );
        d.push(
            Layer::Openings,
            Shape::Arc {
                center: DVec2::ZERO,
                radius: 0.9,
                a0: 0.0,
                a1: std::f64::consts::FRAC_PI_2,
                pen: Pen::dashed(Rgb::BLACK, 0.18, 1.0, 0.6),
            },
        );
        d.text(
            Layer::Labels,
            DVec2::new(2.0, 1.0),
            "Kamar 9 m² 100%",
            2.5,
            0.0,
            HAlign::Center,
            VAlign::Middle,
            true,
            Rgb::BLACK,
        );
        let s = drawings_dxf(&[("Ground floor".into(), &d)], 100);
        assert!(s.starts_with("0\r\nSECTION\r\n2\r\nHEADER"));
        assert!(s.contains("AC1009"));
        assert!(s.contains("GROUND_FLOOR-A-WALL"));
        // Two triangles fill the wall; the same-colour seam pen is skipped.
        assert_eq!(s.matches("\r\nSOLID\r\n").count(), 2);
        assert_eq!(s.matches("\r\nPOLYLINE\r\n").count(), 1);
        // Plan y down → DXF y up, in millimetres: (1.0, 0.2) → (1000, −200).
        assert!(s.contains("10\r\n1000\r\n20\r\n-200\r\n"));
        // Quarter swing below the hinge in the plan is 270°..360° in DXF.
        assert!(s.contains("50\r\n270\r\n51\r\n0\r\n"), "{s}");
        // 2.5 mm text at 1:100 has a 179.5 mm cap height; % is escaped.
        assert!(s.contains("40\r\n179.5\r\n"));
        assert!(s.contains("100%%"));
        assert!(dxf_bytes(&s).contains(&0xb2));
        assert!(s.trim_end().ends_with("EOF"));
    }
}
