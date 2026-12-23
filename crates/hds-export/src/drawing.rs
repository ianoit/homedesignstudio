//! Vector drawing model shared by the SVG, PDF and DXF writers.
//!
//! Coordinates follow the plan: x to the right, y *down* the page. A
//! [`Drawing`] in a [`Viewport`] is in model metres; sheet items are in paper
//! millimetres. Pen widths, dash lengths and text sizes are always paper
//! millimetres, so a drawing reads the same at any scale.
use std::sync::Arc;

use glam::DVec2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    pub const BLACK: Rgb = Rgb(0, 0, 0);
    pub const WHITE: Rgb = Rgb(255, 255, 255);

    pub fn hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.0, self.1, self.2)
    }
    pub fn parse(hex: &str) -> Option<Rgb> {
        let h = hex.strip_prefix('#')?;
        if h.len() != 6 {
            return None;
        }
        let v = u32::from_str_radix(h, 16).ok()?;
        Some(Rgb((v >> 16) as u8, (v >> 8) as u8, v as u8))
    }
    /// 0-1 components for PDF.
    pub fn unit(self) -> [f32; 3] {
        [
            self.0 as f32 / 255.0,
            self.1 as f32 / 255.0,
            self.2 as f32 / 255.0,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pen {
    pub color: Rgb,
    /// Line width in paper millimetres.
    pub width: f64,
    /// Dash and gap lengths in paper millimetres.
    pub dash: Option<[f64; 2]>,
}

impl Pen {
    pub const fn solid(color: Rgb, width: f64) -> Pen {
        Pen {
            color,
            width,
            dash: None,
        }
    }
    pub const fn dashed(color: Rgb, width: f64, dash: f64, gap: f64) -> Pen {
        Pen {
            color,
            width,
            dash: Some([dash, gap]),
        }
    }
}

/// Drawing layers. They become DXF layers and SVG groups.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Layer {
    Rooms,
    Site,
    Furniture,
    Walls,
    Openings,
    Columns,
    Stairs,
    Roof,
    Annotations,
    Dimensions,
    Labels,
    Sheet,
}

impl Layer {
    pub const ALL: [Layer; 12] = [
        Layer::Rooms,
        Layer::Site,
        Layer::Furniture,
        Layer::Walls,
        Layer::Openings,
        Layer::Columns,
        Layer::Stairs,
        Layer::Roof,
        Layer::Annotations,
        Layer::Dimensions,
        Layer::Labels,
        Layer::Sheet,
    ];
    /// CAD layer name (AIA-style).
    pub fn name(self) -> &'static str {
        match self {
            Layer::Rooms => "A-AREA",
            Layer::Site => "A-SITE",
            Layer::Furniture => "A-FURN",
            Layer::Walls => "A-WALL",
            Layer::Openings => "A-DOOR",
            Layer::Columns => "A-COLS",
            Layer::Stairs => "A-STRS",
            Layer::Roof => "A-ROOF",
            Layer::Annotations => "A-ANNO",
            Layer::Dimensions => "A-DIMS",
            Layer::Labels => "A-TEXT",
            Layer::Sheet => "SHEET",
        }
    }
    /// AutoCAD colour index used for the layer.
    pub fn aci(self) -> u8 {
        match self {
            Layer::Rooms => 9,
            Layer::Site => 3,
            Layer::Furniture => 8,
            Layer::Walls => 7,
            Layer::Openings => 4,
            Layer::Columns => 7,
            Layer::Stairs => 5,
            Layer::Roof => 1,
            Layer::Annotations => 2,
            Layer::Dimensions => 2,
            Layer::Labels => 7,
            Layer::Sheet => 7,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HAlign {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VAlign {
    Baseline,
    Middle,
    Top,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    /// Closed rings filled with the even-odd rule and/or outlined.
    Area {
        rings: Vec<Vec<DVec2>>,
        fill: Option<Rgb>,
        pen: Option<Pen>,
    },
    /// Open polyline.
    Line { pts: Vec<DVec2>, pen: Pen },
    /// Points `center + r (cos t, sin t)` for `t` from `a0` to `a1`
    /// (radians, `a1 > a0`, plan angles with y down).
    Arc {
        center: DVec2,
        radius: f64,
        a0: f64,
        a1: f64,
        pen: Pen,
    },
    Circle {
        center: DVec2,
        radius: f64,
        fill: Option<Rgb>,
        pen: Option<Pen>,
    },
    Text {
        at: DVec2,
        text: String,
        /// Font size (em) in paper millimetres.
        size: f64,
        /// Degrees, counter-clockwise as seen on the page.
        angle: f64,
        h: HAlign,
        v: VAlign,
        bold: bool,
        color: Rgb,
    },
    /// A JPEG picture stretched over `min..max`.
    Image {
        min: DVec2,
        max: DVec2,
        jpeg: Arc<Vec<u8>>,
        width: u32,
        height: u32,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub layer: Layer,
    pub shape: Shape,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Drawing {
    pub items: Vec<Item>,
}

impl Drawing {
    pub fn push(&mut self, layer: Layer, shape: Shape) {
        self.items.push(Item { layer, shape });
    }
    pub fn area(
        &mut self,
        layer: Layer,
        rings: Vec<Vec<DVec2>>,
        fill: Option<Rgb>,
        pen: Option<Pen>,
    ) {
        if rings.iter().any(|r| r.len() >= 3) {
            self.push(layer, Shape::Area { rings, fill, pen });
        }
    }
    pub fn line(&mut self, layer: Layer, pts: Vec<DVec2>, pen: Pen) {
        if pts.len() >= 2 {
            self.push(layer, Shape::Line { pts, pen });
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub fn text(
        &mut self,
        layer: Layer,
        at: DVec2,
        text: impl Into<String>,
        size: f64,
        angle: f64,
        h: HAlign,
        v: VAlign,
        bold: bool,
        color: Rgb,
    ) {
        let text = text.into();
        if !text.trim().is_empty() {
            self.push(
                layer,
                Shape::Text {
                    at,
                    text,
                    size,
                    angle,
                    h,
                    v,
                    bold,
                    color,
                },
            );
        }
    }

    /// Bounding box of the geometry (text anchors count as points).
    pub fn bounds(&self) -> Option<(DVec2, DVec2)> {
        let mut b: Option<(DVec2, DVec2)> = None;
        let mut add = |p: DVec2| {
            b = Some(match b {
                None => (p, p),
                Some((lo, hi)) => (lo.min(p), hi.max(p)),
            })
        };
        for it in &self.items {
            match &it.shape {
                Shape::Area { rings, .. } => rings.iter().flatten().for_each(|p| add(*p)),
                Shape::Line { pts, .. } => pts.iter().for_each(|p| add(*p)),
                Shape::Arc { center, radius, .. } | Shape::Circle { center, radius, .. } => {
                    add(*center - DVec2::splat(*radius));
                    add(*center + DVec2::splat(*radius));
                }
                Shape::Text { at, .. } => add(*at),
                Shape::Image { min, max, .. } => {
                    add(*min);
                    add(*max);
                }
            }
        }
        b
    }
}

/// A drawing placed on a sheet at a scale.
#[derive(Debug, Clone, PartialEq)]
pub struct Viewport {
    /// Paper rectangle (millimetres).
    pub min: DVec2,
    pub max: DVec2,
    pub drawing: Drawing,
    /// Paper millimetres per model metre (10 = 1:100).
    pub scale: f64,
    /// Model point shown at the centre of the rectangle.
    pub center: DVec2,
}

impl Viewport {
    pub fn to_paper(&self, p: DVec2) -> DVec2 {
        (self.min + self.max) * 0.5 + (p - self.center) * self.scale
    }
}

/// One page.
#[derive(Debug, Clone, PartialEq)]
pub struct Sheet {
    /// Paper size in millimetres (width, height).
    pub size: DVec2,
    pub viewports: Vec<Viewport>,
    /// Frame, title block and other paper-space items (millimetres).
    pub paper: Drawing,
}

/// Width of `text` in Helvetica (or Helvetica-Bold) at `size`, using the
/// characters' WinAnsi widths. Characters outside WinAnsi count as "?".
pub fn text_width(text: &str, size: f64, bold: bool) -> f64 {
    let table = if bold {
        &crate::metrics::HELVETICA_BOLD
    } else {
        &crate::metrics::HELVETICA
    };
    let units: u32 = winansi(text)
        .into_iter()
        .map(|b| {
            if b >= 32 {
                table[(b - 32) as usize] as u32
            } else {
                0
            }
        })
        .sum();
    units as f64 / 1000.0 * size
}

/// Encode text as Windows-1252 (the PDF WinAnsi encoding); characters it
/// cannot represent become '?'.
pub fn winansi(text: &str) -> Vec<u8> {
    text.chars()
        .map(|c| {
            let u = c as u32;
            match u {
                0x20..=0x7e | 0xa0..=0xff => u as u8,
                0x20ac => 0x80,
                0x201a => 0x82,
                0x0192 => 0x83,
                0x201e => 0x84,
                0x2026 => 0x85,
                0x2020 => 0x86,
                0x2021 => 0x87,
                0x02c6 => 0x88,
                0x2030 => 0x89,
                0x0160 => 0x8a,
                0x2039 => 0x8b,
                0x0152 => 0x8c,
                0x017d => 0x8e,
                0x2018 => 0x91,
                0x2019 => 0x92,
                0x201c => 0x93,
                0x201d => 0x94,
                0x2022 => 0x95,
                0x2013 => 0x96,
                0x2014 => 0x97,
                0x02dc => 0x98,
                0x2122 => 0x99,
                0x0161 => 0x9a,
                0x203a => 0x9b,
                0x0153 => 0x9c,
                0x017e => 0x9e,
                0x0178 => 0x9f,
                _ => b'?',
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helvetica_widths_and_winansi() {
        // "Hello" in Helvetica: H 722 e 556 l 222 l 222 o 556 = 2278.
        assert!((text_width("Hello", 10.0, false) - 22.78).abs() < 1e-9);
        assert!(text_width("Hello", 10.0, true) > text_width("Hello", 10.0, false));
        assert_eq!(
            winansi("m² – ×€"),
            vec![b'm', 0xb2, b' ', 0x96, b' ', 0xd7, 0x80]
        );
        assert_eq!(winansi("日"), vec![b'?']);
        assert_eq!(Rgb::parse("#1a2B3c"), Some(Rgb(0x1a, 0x2b, 0x3c)));
        assert_eq!(Rgb(1, 2, 255).hex(), "#0102ff");
    }
}
