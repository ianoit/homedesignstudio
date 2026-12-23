//! SVG writer. Sheets are written at paper size in millimetres; each run of
//! items on one layer becomes a group named after the layer (Inkscape and
//! Illustrator show these as layers).
use std::fmt::Write;

use base64::Engine as _;
use glam::DVec2;

use crate::drawing::{text_width, HAlign, Item, Pen, Shape, Sheet, VAlign};

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn n(v: f64) -> String {
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" || s.is_empty() {
        "0".into()
    } else {
        s.into()
    }
}

fn pen_attrs(p: &Pen) -> String {
    let mut s = format!(
        r#" stroke="{}" stroke-width="{}" stroke-linejoin="miter" stroke-miterlimit="4""#,
        p.color.hex(),
        n(p.width)
    );
    if let Some([a, b]) = p.dash {
        let _ = write!(s, r#" stroke-dasharray="{} {}""#, n(a), n(b));
    }
    s
}

/// Left end of the baseline of a text, from its anchor and alignment.
/// Shared with the PDF writer so both place text identically.
pub fn text_origin(
    at: DVec2,
    text: &str,
    size: f64,
    angle: f64,
    h: HAlign,
    v: VAlign,
    bold: bool,
) -> DVec2 {
    let w = text_width(text, size, bold);
    let r = angle.to_radians();
    // Baseline direction and "down the page" for this angle (y down).
    let along = DVec2::new(r.cos(), -r.sin());
    let down = DVec2::new(r.sin(), r.cos());
    let dx = match h {
        HAlign::Left => 0.0,
        HAlign::Center => -w * 0.5,
        HAlign::Right => -w,
    };
    // Helvetica cap height is 0.718 em.
    let dy = match v {
        VAlign::Baseline => 0.0,
        VAlign::Middle => 0.718 * size * 0.5,
        VAlign::Top => 0.718 * size,
    };
    at + along * dx + down * dy
}

fn write_item(out: &mut String, it: &Item, map: &dyn Fn(DVec2) -> DVec2, images: &mut usize) {
    let p = |q: DVec2| {
        let r = map(q);
        format!("{} {}", n(r.x), n(r.y))
    };
    match &it.shape {
        Shape::Area { rings, fill, pen } => {
            let mut d = String::new();
            for r in rings.iter().filter(|r| r.len() >= 2) {
                let _ = write!(d, "M{}", p(r[0]));
                for q in &r[1..] {
                    let _ = write!(d, "L{}", p(*q));
                }
                d.push('Z');
            }
            let fill = fill.map(|f| f.hex()).unwrap_or_else(|| "none".into());
            let stroke = pen.as_ref().map(pen_attrs).unwrap_or_default();
            let _ = writeln!(
                out,
                r#"<path d="{d}" fill="{fill}" fill-rule="evenodd"{stroke}/>"#
            );
        }
        Shape::Line { pts, pen } => {
            let pts: Vec<String> = pts.iter().map(|q| p(*q).replace(' ', ",")).collect();
            let _ = writeln!(
                out,
                r#"<polyline points="{}" fill="none"{}/>"#,
                pts.join(" "),
                pen_attrs(pen)
            );
        }
        Shape::Arc {
            center,
            radius,
            a0,
            a1,
            pen,
        } => {
            let pt = |t: f64| *center + DVec2::new(t.cos(), t.sin()) * *radius;
            let r = (map(pt(*a0)) - map(*center)).length();
            let large = if a1 - a0 > std::f64::consts::PI { 1 } else { 0 };
            let _ = writeln!(
                out,
                r#"<path d="M{} A{} {} 0 {} 1 {}" fill="none"{}/>"#,
                p(pt(*a0)),
                n(r),
                n(r),
                large,
                p(pt(*a1)),
                pen_attrs(pen)
            );
        }
        Shape::Circle {
            center,
            radius,
            fill,
            pen,
        } => {
            let c = map(*center);
            let r = (map(*center + DVec2::new(*radius, 0.0)) - c).length();
            let fill = fill.map(|f| f.hex()).unwrap_or_else(|| "none".into());
            let stroke = pen.as_ref().map(pen_attrs).unwrap_or_default();
            let _ = writeln!(
                out,
                r#"<circle cx="{}" cy="{}" r="{}" fill="{fill}"{stroke}/>"#,
                n(c.x),
                n(c.y),
                n(r)
            );
        }
        Shape::Text {
            at,
            text,
            size,
            angle,
            h,
            v,
            bold,
            color,
        } => {
            let o = text_origin(map(*at), text, *size, *angle, *h, *v, *bold);
            let weight = if *bold { r#" font-weight="bold""# } else { "" };
            let rot = if angle.abs() > 1e-9 {
                format!(
                    r#" transform="rotate({} {} {})""#,
                    n(-angle),
                    n(o.x),
                    n(o.y)
                )
            } else {
                String::new()
            };
            let _ = writeln!(
                out,
                r#"<text x="{}" y="{}" font-family="Helvetica, Arial, sans-serif" font-size="{}"{weight} fill="{}"{rot}>{}</text>"#,
                n(o.x),
                n(o.y),
                n(*size),
                color.hex(),
                esc(text)
            );
        }
        Shape::Image { min, max, jpeg, .. } => {
            let (a, b) = (map(*min), map(*max));
            let data = base64::engine::general_purpose::STANDARD.encode(jpeg.as_slice());
            *images += 1;
            let _ = writeln!(
                out,
                r#"<image x="{}" y="{}" width="{}" height="{}" preserveAspectRatio="none" href="data:image/jpeg;base64,{data}"/>"#,
                n(a.x.min(b.x)),
                n(a.y.min(b.y)),
                n((b.x - a.x).abs()),
                n((b.y - a.y).abs())
            );
        }
    }
}

fn write_items(out: &mut String, items: &[Item], map: &dyn Fn(DVec2) -> DVec2, images: &mut usize) {
    let mut current = None;
    for it in items {
        if current != Some(it.layer) {
            if current.is_some() {
                out.push_str("</g>\n");
            }
            let _ = writeln!(
                out,
                r#"<g inkscape:groupmode="layer" inkscape:label="{0}" id="{0}-{1}">"#,
                it.layer.name(),
                out.len()
            );
            current = Some(it.layer);
        }
        write_item(out, it, map, images);
    }
    if current.is_some() {
        out.push_str("</g>\n");
    }
}

/// One sheet as a standalone SVG document.
pub fn sheet_svg(sheet: &Sheet) -> String {
    let mut out = String::new();
    let (w, h) = (sheet.size.x, sheet.size.y);
    let _ = writeln!(
        out,
        r##"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape" width="{0}mm" height="{1}mm" viewBox="0 0 {0} {1}">
<rect x="0" y="0" width="{0}" height="{1}" fill="#ffffff"/>"##,
        n(w),
        n(h)
    );
    let mut images = 0;
    for (i, vp) in sheet.viewports.iter().enumerate() {
        let _ = writeln!(
            out,
            r#"<defs><clipPath id="vp{i}"><rect x="{}" y="{}" width="{}" height="{}"/></clipPath></defs><g clip-path="url(#vp{i})">"#,
            n(vp.min.x),
            n(vp.min.y),
            n(vp.max.x - vp.min.x),
            n(vp.max.y - vp.min.y)
        );
        write_items(
            &mut out,
            &vp.drawing.items,
            &|q| vp.to_paper(q),
            &mut images,
        );
        out.push_str("</g>\n");
    }
    write_items(&mut out, &sheet.paper.items, &|q| q, &mut images);
    out.push_str("</svg>\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drawing::{Drawing, Layer, Rgb, Viewport};

    #[test]
    fn writes_paths_text_and_clipped_viewports() {
        let mut d = Drawing::default();
        d.area(
            Layer::Walls,
            vec![vec![
                DVec2::ZERO,
                DVec2::new(1.0, 0.0),
                DVec2::new(1.0, 1.0),
            ]],
            Some(Rgb::BLACK),
            None,
        );
        d.text(
            Layer::Labels,
            DVec2::new(0.5, 0.5),
            "Living & <dining>",
            2.5,
            0.0,
            HAlign::Center,
            VAlign::Middle,
            true,
            Rgb::BLACK,
        );
        let sheet = Sheet {
            size: DVec2::new(100.0, 50.0),
            viewports: vec![Viewport {
                min: DVec2::ZERO,
                max: DVec2::new(100.0, 50.0),
                drawing: d,
                scale: 10.0,
                center: DVec2::new(0.5, 0.5),
            }],
            paper: Drawing::default(),
        };
        let svg = sheet_svg(&sheet);
        assert!(svg.contains(r#"width="100mm" height="50mm""#));
        // The triangle's first corner lands 5 mm left/up of the centre.
        assert!(svg.contains("M45 20L55 20L55 30Z"), "{svg}");
        assert!(svg.contains("Living &amp; &lt;dining&gt;"));
        assert!(svg.contains(r#"inkscape:label="A-WALL""#));
        assert!(svg.contains("clip-path"));
    }
}
