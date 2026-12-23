//! Paper sheets: size, border, title block, scale, north arrow, scale bar.
use glam::DVec2;
use serde::{Deserialize, Serialize};

use crate::drawing::{
    text_width, Drawing, HAlign, Layer, Pen, Rgb, Shape, Sheet, VAlign, Viewport,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum Paper {
    A4,
    A3,
    A2,
    A1,
    Letter,
    Tabloid,
}

impl Paper {
    /// Portrait size in millimetres.
    pub fn size(self) -> DVec2 {
        match self {
            Paper::A4 => DVec2::new(210.0, 297.0),
            Paper::A3 => DVec2::new(297.0, 420.0),
            Paper::A2 => DVec2::new(420.0, 594.0),
            Paper::A1 => DVec2::new(594.0, 841.0),
            Paper::Letter => DVec2::new(215.9, 279.4),
            Paper::Tabloid => DVec2::new(279.4, 431.8),
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Paper::A4 => "A4",
            Paper::A3 => "A3",
            Paper::A2 => "A2",
            Paper::A1 => "A1",
            Paper::Letter => "Letter",
            Paper::Tabloid => "Tabloid",
        }
    }
}

/// Paper, orientation and scale of exported sheets.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase", default)]
pub struct SheetOptions {
    pub paper: Paper,
    pub landscape: bool,
    /// Scale denominator (100 = 1:100); 0 picks the largest standard scale
    /// that fits.
    pub scale: u32,
    /// Border and title block.
    pub title_block: bool,
}

impl Default for SheetOptions {
    fn default() -> Self {
        SheetOptions {
            paper: Paper::A3,
            landscape: true,
            scale: 0,
            title_block: true,
        }
    }
}

impl SheetOptions {
    pub fn size(&self) -> DVec2 {
        let s = self.paper.size();
        if self.landscape {
            DVec2::new(s.y, s.x)
        } else {
            s
        }
    }
}

/// Texts of the title block.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TitleInfo {
    pub project: String,
    pub description: String,
    pub title: String,
    pub scale: String,
    pub date: String,
    pub sheet: String,
}

pub const DISCLAIMER: &str =
    "Conceptual design only - not a construction document. Verify all dimensions on site.";

/// Standard architectural scales, largest drawing first.
pub const SCALES: [u32; 22] = [
    1, 2, 5, 10, 20, 25, 50, 75, 100, 125, 150, 200, 250, 300, 400, 500, 750, 1000, 1250, 2000,
    2500, 5000,
];

/// The largest standard scale at which `extent` (metres) fits in `area` (mm).
pub fn fit_scale(extent: DVec2, area: DVec2) -> u32 {
    for n in SCALES {
        let paper = extent * (1000.0 / n as f64);
        if paper.x <= area.x * 0.94 && paper.y <= area.y * 0.94 {
            return n;
        }
    }
    *SCALES.last().unwrap()
}

/// Paper millimetres per model metre at 1:`n`.
pub fn mm_per_m(n: u32) -> f64 {
    1000.0 / n.max(1) as f64
}

const INK: Rgb = Rgb(0x1f, 0x1d, 0x1a);
const MUTED: Rgb = Rgb(0x6b, 0x66, 0x5e);

fn margin(size: DVec2) -> f64 {
    if size.x.min(size.y) < 230.0 {
        8.0
    } else {
        10.0
    }
}

/// Empty sheet with border and title block. Returns the sheet and the free
/// drawing area (min, max) in millimetres.
pub fn blank(opts: &SheetOptions, info: &TitleInfo) -> (Sheet, DVec2, DVec2) {
    let size = opts.size();
    let mut paper = Drawing::default();
    if !opts.title_block {
        let m = margin(size) * 0.5;
        return (
            Sheet {
                size,
                viewports: vec![],
                paper,
            },
            DVec2::splat(m),
            size - DVec2::splat(m),
        );
    }
    let m = margin(size);
    let lo = DVec2::splat(m);
    let hi = size - DVec2::splat(m);
    let rect = |a: DVec2, b: DVec2| vec![a, DVec2::new(b.x, a.y), b, DVec2::new(a.x, b.y)];
    paper.area(
        Layer::Sheet,
        vec![rect(lo, hi)],
        None,
        Some(Pen::solid(INK, 0.5)),
    );
    // Title strip along the bottom.
    let h = if size.x < 230.0 { 20.0 } else { 22.0 };
    let top = hi.y - h;
    paper.line(
        Layer::Sheet,
        vec![DVec2::new(lo.x, top), DVec2::new(hi.x, top)],
        Pen::solid(INK, 0.35),
    );
    let width = hi.x - lo.x;
    // Cells from the right: sheet, date, scale, title; the project takes the rest.
    let fixed = [
        ("SHEET", &info.sheet, 22.0),
        ("DATE", &info.date, 28.0),
        ("SCALE", &info.scale, 26.0),
    ];
    let mut x = hi.x;
    for (cap, val, w) in fixed {
        let x0 = x - w;
        cell(&mut paper, x0, top, w, h, cap, val, 3.2);
        x = x0;
    }
    let title_w = (width * 0.3).clamp(50.0, 120.0);
    cell(
        &mut paper,
        x - title_w,
        top,
        title_w,
        h,
        "DRAWING",
        &info.title,
        3.6,
    );
    x -= title_w;
    // Project: name, description and the disclaimer.
    let pad = 2.5;
    let pw = x - lo.x - 2.0 * pad;
    paper.text(
        Layer::Sheet,
        DVec2::new(lo.x + pad, top + 3.4),
        "PROJECT",
        1.7,
        0.0,
        HAlign::Left,
        VAlign::Baseline,
        false,
        MUTED,
    );
    paper.text(
        Layer::Sheet,
        DVec2::new(lo.x + pad, top + 8.6),
        fit(&info.project, 4.2, pw, true),
        4.2,
        0.0,
        HAlign::Left,
        VAlign::Baseline,
        true,
        INK,
    );
    if !info.description.trim().is_empty() {
        paper.text(
            Layer::Sheet,
            DVec2::new(lo.x + pad, top + 12.6),
            fit(&info.description, 2.2, pw, false),
            2.2,
            0.0,
            HAlign::Left,
            VAlign::Baseline,
            false,
            MUTED,
        );
    }
    paper.text(
        Layer::Sheet,
        DVec2::new(lo.x + pad, top + h - 2.4),
        fit(DISCLAIMER, 1.9, pw, false),
        1.9,
        0.0,
        HAlign::Left,
        VAlign::Baseline,
        false,
        MUTED,
    );
    (
        Sheet {
            size,
            viewports: vec![],
            paper,
        },
        lo + DVec2::splat(2.0),
        DVec2::new(hi.x - 2.0, top - 2.0),
    )
}

#[allow(clippy::too_many_arguments)]
fn cell(
    paper: &mut Drawing,
    x0: f64,
    top: f64,
    w: f64,
    h: f64,
    caption: &str,
    value: &str,
    size: f64,
) {
    paper.line(
        Layer::Sheet,
        vec![DVec2::new(x0, top), DVec2::new(x0, top + h)],
        Pen::solid(INK, 0.35),
    );
    paper.text(
        Layer::Sheet,
        DVec2::new(x0 + 2.0, top + 3.4),
        caption,
        1.7,
        0.0,
        HAlign::Left,
        VAlign::Baseline,
        false,
        MUTED,
    );
    let s = fit(value, size, w - 4.0, true);
    paper.text(
        Layer::Sheet,
        DVec2::new(x0 + 2.0, top + h * 0.5 + 3.0),
        s,
        size,
        0.0,
        HAlign::Left,
        VAlign::Baseline,
        true,
        INK,
    );
}

/// Shorten `text` with an ellipsis so it fits `width` millimetres.
pub fn fit(text: &str, size: f64, width: f64, bold: bool) -> String {
    if text_width(text, size, bold) <= width {
        return text.to_string();
    }
    let mut s: String = text.to_string();
    while !s.is_empty() && text_width(&format!("{s}..."), size, bold) > width {
        s.pop();
    }
    format!("{}...", s.trim_end())
}

/// Place a model drawing in a paper rectangle at 1:`n`, centred on `extent`.
pub fn viewport(
    drawing: Drawing,
    extent: (DVec2, DVec2),
    min: DVec2,
    max: DVec2,
    n: u32,
) -> Viewport {
    Viewport {
        min,
        max,
        drawing,
        scale: mm_per_m(n),
        center: (extent.0 + extent.1) * 0.5,
    }
}

/// North arrow at `at` (paper mm) pointing along the plan direction `north`.
pub fn north_arrow(paper: &mut Drawing, at: DVec2, north: DVec2) {
    let r = 6.0;
    paper.push(
        Layer::Sheet,
        Shape::Circle {
            center: at,
            radius: r,
            fill: None,
            pen: Some(Pen::solid(INK, 0.25)),
        },
    );
    let n = north.normalize_or(DVec2::new(0.0, -1.0));
    let side = DVec2::new(-n.y, n.x);
    let tip = at + n * (r - 0.8);
    let tail = at - n * (r - 0.8);
    paper.area(
        Layer::Sheet,
        vec![vec![
            tip,
            tail + side * 2.2,
            at - n * 1.6,
            tail - side * 2.2,
        ]],
        Some(INK),
        None,
    );
    paper.text(
        Layer::Sheet,
        at + n * (r + 2.6),
        "N",
        3.0,
        0.0,
        HAlign::Center,
        VAlign::Middle,
        true,
        INK,
    );
}

/// Scale bar with its left end at `at` (paper mm) for paper mm per metre.
pub fn scale_bar(paper: &mut Drawing, at: DVec2, scale: f64) {
    // A round length that draws between 12 and 35 mm per segment.
    let steps = [
        0.1, 0.2, 0.5, 1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0, 500.0,
    ];
    let seg = steps
        .iter()
        .copied()
        .find(|s| s * scale >= 12.0)
        .unwrap_or(500.0);
    let w = seg * scale;
    let h = 1.6;
    for i in 0..3 {
        let x0 = at.x + i as f64 * w;
        let pts = vec![
            DVec2::new(x0, at.y),
            DVec2::new(x0 + w, at.y),
            DVec2::new(x0 + w, at.y + h),
            DVec2::new(x0, at.y + h),
        ];
        let fill = if i % 2 == 0 { INK } else { Rgb::WHITE };
        paper.area(
            Layer::Sheet,
            vec![pts],
            Some(fill),
            Some(Pen::solid(INK, 0.2)),
        );
        let label = trim_num(seg * i as f64);
        paper.text(
            Layer::Sheet,
            DVec2::new(x0, at.y - 1.2),
            label,
            2.0,
            0.0,
            HAlign::Center,
            VAlign::Baseline,
            false,
            INK,
        );
    }
    paper.text(
        Layer::Sheet,
        DVec2::new(at.x + 3.0 * w, at.y - 1.2),
        format!("{} m", trim_num(seg * 3.0)),
        2.0,
        0.0,
        HAlign::Center,
        VAlign::Baseline,
        false,
        INK,
    );
}

fn trim_num(v: f64) -> String {
    let s = format!("{v:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scales_are_picked_to_fit() {
        // A 12 × 9 m house on a 380 × 240 mm area fits at 1:50.
        assert_eq!(
            fit_scale(DVec2::new(12.0, 9.0), DVec2::new(380.0, 240.0)),
            50
        );
        // On A4 landscape (about 270 × 160 mm) it needs 1:75.
        assert_eq!(
            fit_scale(DVec2::new(12.0, 9.0), DVec2::new(270.0, 160.0)),
            75
        );
        assert!((mm_per_m(100) - 10.0).abs() < 1e-12);
    }

    #[test]
    fn title_block_reserves_the_bottom_strip() {
        let o = SheetOptions {
            paper: Paper::A4,
            landscape: true,
            ..Default::default()
        };
        let info = TitleInfo {
            project: "A very long project name that will certainly not fit into the title block of an A4 sheet at this size".into(),
            title: "Ground floor".into(),
            ..Default::default()
        };
        let (sheet, lo, hi) = blank(&o, &info);
        assert_eq!(sheet.size, DVec2::new(297.0, 210.0));
        assert!(lo.x >= 8.0 && hi.y < 210.0 - 8.0 - 20.0);
        // The long name was shortened with an ellipsis.
        let shortened = sheet
            .paper
            .items
            .iter()
            .any(|i| matches!(&i.shape, Shape::Text { text, .. } if text.ends_with("...")));
        assert!(shortened);
    }
}
