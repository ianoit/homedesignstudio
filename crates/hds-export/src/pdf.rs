//! PDF writer: vector paths, Helvetica text (standard fonts, WinAnsi) and
//! JPEG pictures, one page per sheet, compressed content streams.
use std::collections::HashMap;
use std::sync::Arc;

use glam::DVec2;
use pdf_writer::types::{LineCapStyle, LineJoinStyle};
use pdf_writer::{Content, Filter, Finish, Name, Pdf, Rect, Ref, Str, TextStr};

use crate::drawing::{winansi, Item, Pen, Shape, Sheet};
use crate::svg::text_origin;

const PT_PER_MM: f64 = 72.0 / 25.4;

struct Page<'a> {
    c: Content,
    height: f64,
    images: &'a mut HashMap<usize, (Ref, String)>,
    used_images: Vec<(String, Ref)>,
}

impl Page<'_> {
    fn pt(&self, p: DVec2) -> (f32, f32) {
        (
            (p.x * PT_PER_MM) as f32,
            ((self.height - p.y) * PT_PER_MM) as f32,
        )
    }
    fn pen(&mut self, p: &Pen) {
        let [r, g, b] = p.color.unit();
        self.c.set_stroke_rgb(r, g, b);
        self.c.set_line_width((p.width * PT_PER_MM) as f32);
        match p.dash {
            Some([a, b]) => {
                self.c
                    .set_dash_pattern([(a * PT_PER_MM) as f32, (b * PT_PER_MM) as f32], 0.0);
            }
            None => {
                self.c.set_dash_pattern([], 0.0);
            }
        }
    }
    fn poly(&mut self, pts: &[DVec2], close: bool, map: &dyn Fn(DVec2) -> DVec2) {
        let Some(first) = pts.first() else { return };
        let (x, y) = self.pt(map(*first));
        self.c.move_to(x, y);
        for q in &pts[1..] {
            let (x, y) = self.pt(map(*q));
            self.c.line_to(x, y);
        }
        if close {
            self.c.close_path();
        }
    }
    /// Arc from `a0` to `a1` as cubic Béziers of at most a quarter turn.
    fn arc(
        &mut self,
        center: DVec2,
        r: f64,
        a0: f64,
        a1: f64,
        map: &dyn Fn(DVec2) -> DVec2,
        start: bool,
    ) {
        let n = ((a1 - a0) / (std::f64::consts::FRAC_PI_2)).ceil().max(1.0) as usize;
        let step = (a1 - a0) / n as f64;
        let at = |t: f64| center + DVec2::new(t.cos(), t.sin()) * r;
        let tan = |t: f64| DVec2::new(-t.sin(), t.cos()) * r;
        if start {
            let (x, y) = self.pt(map(at(a0)));
            self.c.move_to(x, y);
        }
        let k = 4.0 / 3.0 * (step / 4.0).tan();
        for i in 0..n {
            let t0 = a0 + step * i as f64;
            let t1 = t0 + step;
            let c1 = at(t0) + tan(t0) * k;
            let c2 = at(t1) - tan(t1) * k;
            let (x1, y1) = self.pt(map(c1));
            let (x2, y2) = self.pt(map(c2));
            let (x3, y3) = self.pt(map(at(t1)));
            self.c.cubic_to(x1, y1, x2, y2, x3, y3);
        }
    }

    fn item(&mut self, it: &Item, map: &dyn Fn(DVec2) -> DVec2, pdf: &mut Pdf, next: &mut i32) {
        match &it.shape {
            Shape::Area { rings, fill, pen } => {
                for r in rings {
                    self.poly(r, true, map);
                }
                if let Some(f) = fill {
                    let [r, g, b] = f.unit();
                    self.c.set_fill_rgb(r, g, b);
                }
                if let Some(p) = pen {
                    self.pen(p);
                }
                match (fill.is_some(), pen.is_some()) {
                    (true, true) => self.c.fill_even_odd_and_stroke(),
                    (true, false) => self.c.fill_even_odd(),
                    (false, true) => self.c.stroke(),
                    (false, false) => self.c.end_path(),
                };
            }
            Shape::Line { pts, pen } => {
                self.pen(pen);
                self.poly(pts, false, map);
                self.c.stroke();
            }
            Shape::Arc {
                center,
                radius,
                a0,
                a1,
                pen,
            } => {
                self.pen(pen);
                self.arc(*center, *radius, *a0, *a1, map, true);
                self.c.stroke();
            }
            Shape::Circle {
                center,
                radius,
                fill,
                pen,
            } => {
                // Four quarter arcs; the radius scales with the viewport.
                self.arc(*center, *radius, 0.0, std::f64::consts::TAU, map, true);
                self.c.close_path();
                if let Some(f) = fill {
                    let [r, g, b] = f.unit();
                    self.c.set_fill_rgb(r, g, b);
                }
                if let Some(p) = pen {
                    self.pen(p);
                }
                match (fill.is_some(), pen.is_some()) {
                    (true, true) => self.c.fill_nonzero_and_stroke(),
                    (true, false) => self.c.fill_nonzero(),
                    (false, true) => self.c.stroke(),
                    (false, false) => self.c.end_path(),
                };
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
                let (x, y) = self.pt(o);
                let r = angle.to_radians();
                let (s, c) = (r.sin() as f32, r.cos() as f32);
                let [cr, cg, cb] = color.unit();
                self.c.begin_text();
                self.c.set_fill_rgb(cr, cg, cb);
                self.c.set_font(
                    Name(if *bold { b"F2" } else { b"F1" }),
                    (*size * PT_PER_MM) as f32,
                );
                self.c.set_text_matrix([c, s, -s, c, x, y]);
                self.c.show(Str(&winansi(text)));
                self.c.end_text();
            }
            Shape::Image {
                min,
                max,
                jpeg,
                width,
                height,
            } => {
                let key = Arc::as_ptr(jpeg) as usize;
                let (id, name) = self
                    .images
                    .entry(key)
                    .or_insert_with(|| {
                        let id = Ref::new(*next);
                        *next += 1;
                        let mut img = pdf.image_xobject(id, jpeg);
                        img.filter(Filter::DctDecode);
                        img.width(*width as i32);
                        img.height(*height as i32);
                        img.color_space().device_rgb();
                        img.bits_per_component(8);
                        img.finish();
                        (id, format!("Im{}", id.get()))
                    })
                    .clone();
                if !self.used_images.iter().any(|(n, _)| *n == name) {
                    self.used_images.push((name.clone(), id));
                }
                let (a, b) = (map(*min), map(*max));
                let lo = DVec2::new(a.x.min(b.x), a.y.max(b.y)); // bottom-left on the page
                let (x, y) = self.pt(lo);
                let w = ((b.x - a.x).abs() * PT_PER_MM) as f32;
                let h = ((b.y - a.y).abs() * PT_PER_MM) as f32;
                self.c.save_state();
                self.c.transform([w, 0.0, 0.0, h, x, y]);
                self.c.x_object(Name(name.as_bytes()));
                self.c.restore_state();
            }
        }
    }
}

/// Document metadata.
#[derive(Debug, Clone, Default)]
pub struct PdfInfo {
    pub title: String,
    pub author: String,
}

/// Write sheets as one PDF, a page each.
pub fn sheets_pdf(sheets: &[Sheet], info: &PdfInfo) -> Vec<u8> {
    let mut pdf = Pdf::new();
    let catalog = Ref::new(1);
    let tree = Ref::new(2);
    let font = Ref::new(3);
    let font_bold = Ref::new(4);
    let info_id = Ref::new(5);
    let mut next = 6;
    let mut images: HashMap<usize, (Ref, String)> = HashMap::new();
    let mut pages = Vec::new();
    for sheet in sheets {
        let page_id = Ref::new(next);
        let content_id = Ref::new(next + 1);
        next += 2;
        let mut page = Page {
            c: Content::new(),
            height: sheet.size.y,
            images: &mut images,
            used_images: Vec::new(),
        };
        page.c.set_line_join(LineJoinStyle::MiterJoin);
        page.c.set_line_cap(LineCapStyle::ButtCap);
        // White paper (so images with transparency read the same everywhere).
        for vp in &sheet.viewports {
            page.c.save_state();
            let (x0, y0) = page.pt(DVec2::new(vp.min.x, vp.max.y));
            let (x1, y1) = page.pt(DVec2::new(vp.max.x, vp.min.y));
            page.c.rect(x0, y0, x1 - x0, y1 - y0);
            page.c.clip_nonzero();
            page.c.end_path();
            for it in &vp.drawing.items {
                page.item(it, &|q| vp.to_paper(q), &mut pdf, &mut next);
            }
            page.c.restore_state();
        }
        for it in &sheet.paper.items {
            page.item(it, &|q| q, &mut pdf, &mut next);
        }
        let used = std::mem::take(&mut page.used_images);
        let data = page.c.finish();
        let compressed = miniz_oxide::deflate::compress_to_vec_zlib(&data, 6);
        pdf.stream(content_id, &compressed)
            .filter(Filter::FlateDecode);
        let mut p = pdf.page(page_id);
        p.parent(tree)
            .media_box(Rect::new(
                0.0,
                0.0,
                (sheet.size.x * PT_PER_MM) as f32,
                (sheet.size.y * PT_PER_MM) as f32,
            ))
            .contents(content_id);
        let mut res = p.resources();
        res.fonts()
            .pair(Name(b"F1"), font)
            .pair(Name(b"F2"), font_bold);
        if !used.is_empty() {
            let mut xo = res.x_objects();
            for (name, id) in &used {
                xo.pair(Name(name.as_bytes()), *id);
            }
        }
        res.finish();
        p.finish();
        pages.push(page_id);
    }
    pdf.catalog(catalog).pages(tree);
    pdf.pages(tree)
        .kids(pages.iter().copied())
        .count(pages.len() as i32);
    for (id, base) in [
        (font, &b"Helvetica"[..]),
        (font_bold, &b"Helvetica-Bold"[..]),
    ] {
        pdf.type1_font(id)
            .base_font(Name(base))
            .encoding_predefined(Name(b"WinAnsiEncoding"));
    }
    let mut di = pdf.document_info(info_id);
    di.title(TextStr(&info.title));
    if !info.author.is_empty() {
        di.author(TextStr(&info.author));
    }
    di.creator(TextStr("Home Design Studio"));
    di.producer(TextStr("Home Design Studio"));
    di.finish();
    pdf.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drawing::{Drawing, HAlign, Layer, Rgb, VAlign, Viewport};

    #[test]
    fn writes_a_valid_looking_pdf() {
        let mut d = Drawing::default();
        d.area(
            Layer::Walls,
            vec![vec![
                DVec2::ZERO,
                DVec2::new(1.0, 0.0),
                DVec2::new(1.0, 1.0),
            ]],
            Some(Rgb::BLACK),
            Some(Pen::solid(Rgb::BLACK, 0.35)),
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
        let mut paper = Drawing::default();
        paper.text(
            Layer::Sheet,
            DVec2::new(10.0, 10.0),
            "Ruang tamu 12 m²",
            3.0,
            0.0,
            HAlign::Left,
            VAlign::Baseline,
            true,
            Rgb::BLACK,
        );
        // A 1 × 1 grey JPEG.
        let jpeg = Arc::new(include_bytes!("../tests/data/pixel.jpg").to_vec());
        paper.push(
            Layer::Sheet,
            Shape::Image {
                min: DVec2::new(20.0, 20.0),
                max: DVec2::new(40.0, 30.0),
                jpeg: jpeg.clone(),
                width: 1,
                height: 1,
            },
        );
        let sheet = Sheet {
            size: DVec2::new(297.0, 210.0),
            viewports: vec![Viewport {
                min: DVec2::new(10.0, 10.0),
                max: DVec2::new(200.0, 150.0),
                drawing: d,
                scale: 10.0,
                center: DVec2::ZERO,
            }],
            paper,
        };
        let bytes = sheets_pdf(
            &[sheet.clone(), sheet],
            &PdfInfo {
                title: "Test".into(),
                author: String::new(),
            },
        );
        let text = String::from_utf8_lossy(&bytes);
        assert!(bytes.starts_with(b"%PDF-"));
        assert!(text.contains("/Count 2"));
        assert!(text.contains("/BaseFont /Helvetica-Bold"));
        assert!(text.contains("/WinAnsiEncoding"));
        assert!(text.contains("/DCTDecode"));
        // The picture is stored once and used on both pages.
        assert_eq!(text.matches("/Subtype /Image").count(), 1);
        assert!(text.trim_end().ends_with("%%EOF"));
    }
}
