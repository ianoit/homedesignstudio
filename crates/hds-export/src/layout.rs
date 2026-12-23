//! Sheet sets: floor plans, elevations, 3D pictures, report tables and the
//! presentation set, all laid out on titled sheets.
use std::sync::Arc;

use glam::DVec2;
use hds_building::Snapshot;
use hds_core::LevelId;
use serde::{Deserialize, Serialize};

use crate::drawing::{text_width, Drawing, HAlign, Layer, Pen, Rgb, Shape, Sheet, VAlign};
use crate::plan::{format_length, plan_drawing, PlanOptions};
use crate::report::Report;
use crate::sheet::{
    blank, fit, fit_scale, mm_per_m, north_arrow, scale_bar, viewport, SheetOptions, TitleInfo,
};

const INK: Rgb = Rgb(0x1f, 0x1d, 0x1a);
const MUTED: Rgb = Rgb(0x6b, 0x66, 0x5e);
const RULE: Rgb = Rgb(0xd8, 0xd3, 0xca);
const BAND: Rgb = Rgb(0xf3, 0xf0, 0xea);

/// A rendered picture supplied by the UI (JPEG).
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub title: String,
    pub jpeg: Arc<Vec<u8>>,
    pub width: u32,
    pub height: u32,
}

/// An elevation rendered by the UI: the picture covers `u0..u1` along the
/// facade and heights `v0..v1` (metres, ground = 0).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct ElevationFrame {
    /// "front", "back", "left" or "right".
    pub side: String,
    pub u0: f64,
    pub u1: f64,
    pub v0: f64,
    pub v1: f64,
}

pub struct Context<'a> {
    pub snap: &'a Snapshot,
    pub date: String,
}

impl Context<'_> {
    fn info(&self, title: &str, scale: &str) -> TitleInfo {
        TitleInfo {
            project: self.snap.document.meta.name.clone(),
            description: self.snap.document.meta.description.clone(),
            title: title.into(),
            scale: scale.into(),
            date: self.date.clone(),
            sheet: String::new(),
        }
    }
}

/// Number the sheets "1 / N" in their title blocks.
pub fn number(sheets: &mut [Sheet]) {
    let n = sheets.len();
    for (i, s) in sheets.iter_mut().enumerate() {
        for it in &mut s.paper.items {
            if let Shape::Text { text, .. } = &mut it.shape {
                if text == "\u{1}SHEET" {
                    *text = format!("{} / {n}", i + 1);
                }
            }
        }
    }
}

fn info_with_slot(mut info: TitleInfo) -> TitleInfo {
    // Placeholder replaced by `number` once all sheets exist.
    info.sheet = "\u{1}SHEET".into();
    info
}

/// One plan sheet per level. Returns the sheets and warnings (e.g. a fixed
/// scale that does not fit).
pub fn plan_sheets(
    cx: &Context,
    levels: &[LevelId],
    plan: &PlanOptions,
    opts: &SheetOptions,
) -> (Vec<Sheet>, Vec<String>) {
    let doc = &cx.snap.document;
    let mut sheets = Vec::new();
    let mut warnings = Vec::new();
    for &lid in levels {
        let Some(level) = doc.level(lid) else {
            continue;
        };
        let probe = plan_drawing(cx.snap, lid, plan, 10.0);
        let Some(extent) = probe.bounds() else {
            warnings.push(format!("{} has nothing to draw.", level.name));
            continue;
        };
        let title = format!("{} plan", level.name);
        let (_, lo, hi) = blank(opts, &cx.info(&title, ""));
        let size = extent.1 - extent.0;
        let n = if opts.scale == 0 {
            fit_scale(size, hi - lo)
        } else {
            let n = opts.scale;
            let paper = size * mm_per_m(n);
            if paper.x > hi.x - lo.x || paper.y > hi.y - lo.y {
                warnings.push(format!(
                    "{} does not fit on {} at 1:{n} and is cut off. Choose a larger paper or a smaller scale.",
                    level.name,
                    opts.paper.label()
                ));
            }
            n
        };
        let drawing = plan_drawing(cx.snap, lid, plan, mm_per_m(n));
        let extent = drawing.bounds().unwrap_or(extent);
        let (mut sheet, lo, hi) = blank(opts, &info_with_slot(cx.info(&title, &format!("1:{n}"))));
        sheet.viewports.push(viewport(drawing, extent, lo, hi, n));
        let north = hds_building::sun::plan_north(doc.render.north);
        north_arrow(
            &mut sheet.paper,
            DVec2::new(hi.x - 10.0, lo.y + 12.0),
            north,
        );
        scale_bar(
            &mut sheet.paper,
            DVec2::new(lo.x + 4.0, hi.y - 5.0),
            mm_per_m(n),
        );
        sheets.push(sheet);
    }
    (sheets, warnings)
}

/// Overlay of an elevation picture: ground line, floor levels, height and width.
fn elevation_drawing(cx: &Context, f: &ElevationFrame, pic: &Picture, scale: f64) -> Drawing {
    let doc = &cx.snap.document;
    let unit = doc.settings.display_unit;
    let mut d = Drawing::default();
    d.push(
        Layer::Site,
        Shape::Image {
            min: DVec2::new(f.u0, -f.v1),
            max: DVec2::new(f.u1, -f.v0),
            jpeg: pic.jpeg.clone(),
            width: pic.width,
            height: pic.height,
        },
    );
    let mm = |v: f64| v / scale;
    let pen = Pen::solid(INK, 0.35);
    d.line(
        Layer::Site,
        vec![
            DVec2::new(f.u0 - mm(8.0), 0.0),
            DVec2::new(f.u1 + mm(8.0), 0.0),
        ],
        pen,
    );
    for l in &doc.levels {
        let y = -l.elevation;
        d.line(
            Layer::Dimensions,
            vec![DVec2::new(f.u0 - mm(8.0), y), DVec2::new(f.u0 - mm(2.0), y)],
            Pen::solid(MUTED, 0.18),
        );
        d.text(
            Layer::Dimensions,
            DVec2::new(f.u0 - mm(9.0), y),
            format!("{}  {}", l.name, format_length(l.elevation, unit)),
            2.0,
            0.0,
            HAlign::Right,
            VAlign::Middle,
            false,
            MUTED,
        );
    }
    // Overall width below the ground line and height on the right.
    let y = mm(7.0);
    let dim = Pen::solid(MUTED, 0.18);
    d.line(
        Layer::Dimensions,
        vec![DVec2::new(f.u0, y), DVec2::new(f.u1, y)],
        dim,
    );
    for x in [f.u0, f.u1] {
        d.line(
            Layer::Dimensions,
            vec![DVec2::new(x, y - mm(1.5)), DVec2::new(x, y + mm(1.5))],
            dim,
        );
    }
    d.text(
        Layer::Dimensions,
        DVec2::new((f.u0 + f.u1) * 0.5, y - mm(1.0)),
        format_length(f.u1 - f.u0, unit),
        2.0,
        0.0,
        HAlign::Center,
        VAlign::Baseline,
        false,
        MUTED,
    );
    let x = f.u1 + mm(6.0);
    d.line(
        Layer::Dimensions,
        vec![DVec2::new(x, 0.0), DVec2::new(x, -f.v1)],
        dim,
    );
    for yy in [0.0, -f.v1] {
        d.line(
            Layer::Dimensions,
            vec![DVec2::new(x - mm(1.5), yy), DVec2::new(x + mm(1.5), yy)],
            dim,
        );
    }
    d.text(
        Layer::Dimensions,
        DVec2::new(x + mm(1.2), -f.v1 * 0.5),
        format_length(f.v1, unit),
        2.0,
        90.0,
        HAlign::Center,
        VAlign::Top,
        false,
        MUTED,
    );
    d
}

fn side_title(side: &str) -> String {
    let mut c = side.chars();
    match c.next() {
        Some(f) => format!("{}{} elevation", f.to_uppercase(), c.as_str()),
        None => "Elevation".into(),
    }
}

fn frame_extent(f: &ElevationFrame, scale: f64) -> (DVec2, DVec2) {
    // Picture plus the level labels on the left and dimensions around it.
    (
        DVec2::new(f.u0 - 40.0 / scale, -f.v1 - 4.0 / scale),
        DVec2::new(f.u1 + 12.0 / scale, -f.v0.min(0.0) + 12.0 / scale),
    )
}

/// Elevations at one common scale, two per sheet (side by side).
pub fn elevation_sheets(
    cx: &Context,
    elevations: &[(ElevationFrame, Picture)],
    opts: &SheetOptions,
) -> Vec<Sheet> {
    let mut sheets = Vec::new();
    let (_, lo, hi) = blank(opts, &cx.info("", ""));
    let per = 2usize;
    let cell = DVec2::new((hi.x - lo.x) / per as f64, hi.y - lo.y);
    // Common scale: the largest that fits every elevation in its cell.
    let n = elevations
        .iter()
        .map(|(f, _)| {
            let guess = frame_extent(f, 10.0);
            fit_scale(guess.1 - guess.0, cell - DVec2::new(6.0, 14.0))
        })
        .max()
        .unwrap_or(100);
    let n = if opts.scale > 0 { opts.scale } else { n };
    let scale = mm_per_m(n);
    for chunk in elevations.chunks(per) {
        let title = chunk
            .iter()
            .map(|(f, _)| side_title(&f.side))
            .collect::<Vec<_>>()
            .join(", ");
        let (mut sheet, lo, _) = blank(opts, &info_with_slot(cx.info(&title, &format!("1:{n}"))));
        for (i, (f, pic)) in chunk.iter().enumerate() {
            let c0 = lo + DVec2::new(cell.x * i as f64, 0.0);
            let c1 = c0 + cell;
            let d = elevation_drawing(cx, f, pic, scale);
            let ext = frame_extent(f, scale);
            sheet.viewports.push(viewport(
                d,
                ext,
                c0 + DVec2::new(3.0, 10.0),
                c1 - DVec2::new(3.0, 4.0),
                n,
            ));
            sheet.paper.text(
                Layer::Sheet,
                DVec2::new(c0.x + 4.0, c0.y + 6.0),
                side_title(&f.side),
                3.4,
                0.0,
                HAlign::Left,
                VAlign::Baseline,
                true,
                INK,
            );
        }
        sheets.push(sheet);
    }
    sheets
}

/// Fit a picture of `w × h` pixels into a paper rectangle, centred.
fn fit_picture(pic: &Picture, lo: DVec2, hi: DVec2) -> (DVec2, DVec2) {
    let area = hi - lo;
    let aspect = pic.width as f64 / pic.height.max(1) as f64;
    let (w, h) = if area.x / area.y > aspect {
        (area.y * aspect, area.y)
    } else {
        (area.x, area.x / aspect)
    };
    let c = (lo + hi) * 0.5;
    (c - DVec2::new(w, h) * 0.5, c + DVec2::new(w, h) * 0.5)
}

fn picture(paper: &mut Drawing, pic: &Picture, lo: DVec2, hi: DVec2) {
    let (a, b) = fit_picture(pic, lo, hi);
    paper.push(
        Layer::Sheet,
        Shape::Image {
            min: a,
            max: b,
            jpeg: pic.jpeg.clone(),
            width: pic.width,
            height: pic.height,
        },
    );
    paper.area(
        Layer::Sheet,
        vec![vec![a, DVec2::new(b.x, a.y), b, DVec2::new(a.x, b.y)]],
        None,
        Some(Pen::solid(RULE, 0.2)),
    );
}

/// 3D pictures, two per sheet (one when a sheet would be too small).
pub fn picture_sheets(cx: &Context, pictures: &[Picture], opts: &SheetOptions) -> Vec<Sheet> {
    let mut sheets = Vec::new();
    let per = if opts.paper.size().x < 230.0 && opts.landscape {
        1
    } else {
        2
    };
    for chunk in pictures.chunks(per) {
        let title = chunk
            .iter()
            .map(|p| p.title.clone())
            .collect::<Vec<_>>()
            .join(", ");
        let (mut sheet, lo, hi) = blank(opts, &info_with_slot(cx.info(&title, "-")));
        let w = (hi.x - lo.x) / chunk.len() as f64;
        for (i, pic) in chunk.iter().enumerate() {
            let c0 = DVec2::new(lo.x + w * i as f64, lo.y);
            let c1 = DVec2::new(c0.x + w, hi.y);
            sheet.paper.text(
                Layer::Sheet,
                c0 + DVec2::new(3.0, 6.0),
                fit(&pic.title, 3.4, w - 6.0, true),
                3.4,
                0.0,
                HAlign::Left,
                VAlign::Baseline,
                true,
                INK,
            );
            picture(
                &mut sheet.paper,
                pic,
                c0 + DVec2::new(3.0, 10.0),
                c1 - DVec2::new(3.0, 3.0),
            );
        }
        sheets.push(sheet);
    }
    sheets
}

#[derive(Debug, Clone, Copy)]
pub struct Column<'a> {
    pub title: &'a str,
    /// Share of the table width.
    pub width: f64,
    pub align: HAlign,
}

/// A titled table over as many sheets as it needs.
pub fn table_sheets(
    cx: &Context,
    title: &str,
    columns: &[Column],
    rows: &[Vec<String>],
    opts: &SheetOptions,
) -> Vec<Sheet> {
    let mut sheets = Vec::new();
    let size = 2.4;
    let row_h = 5.6;
    let mut start = 0;
    loop {
        let (mut sheet, lo, hi) = blank(opts, &info_with_slot(cx.info(title, "-")));
        let width = hi.x - lo.x - 4.0;
        let total: f64 = columns.iter().map(|c| c.width).sum();
        let xs: Vec<f64> = columns
            .iter()
            .scan(lo.x + 2.0, |x, c| {
                let x0 = *x;
                *x += c.width / total * width;
                Some(x0)
            })
            .collect();
        let p = &mut sheet.paper;
        p.text(
            Layer::Sheet,
            DVec2::new(lo.x + 2.0, lo.y + 7.0),
            title,
            4.2,
            0.0,
            HAlign::Left,
            VAlign::Baseline,
            true,
            INK,
        );
        let mut y = lo.y + 12.0;
        // Header band.
        p.area(
            Layer::Sheet,
            vec![vec![
                DVec2::new(lo.x + 2.0, y),
                DVec2::new(lo.x + 2.0 + width, y),
                DVec2::new(lo.x + 2.0 + width, y + row_h),
                DVec2::new(lo.x + 2.0, y + row_h),
            ]],
            Some(BAND),
            None,
        );
        for (c, x) in columns.iter().zip(&xs) {
            let w = c.width / total * width;
            cell_text(
                p,
                c.title,
                *x,
                w,
                y + row_h * 0.68,
                size,
                true,
                c.align,
                MUTED,
            );
        }
        y += row_h;
        let rows_fit = ((hi.y - y - 2.0) / row_h).floor().max(1.0) as usize;
        let end = (start + rows_fit).min(rows.len());
        for r in &rows[start..end] {
            for ((c, x), v) in columns.iter().zip(&xs).zip(r) {
                let w = c.width / total * width;
                cell_text(p, v, *x, w, y + row_h * 0.68, size, false, c.align, INK);
            }
            y += row_h;
            p.line(
                Layer::Sheet,
                vec![DVec2::new(lo.x + 2.0, y), DVec2::new(lo.x + 2.0 + width, y)],
                Pen::solid(RULE, 0.15),
            );
        }
        if rows.is_empty() {
            p.text(
                Layer::Sheet,
                DVec2::new(lo.x + 2.0, y + row_h * 0.7),
                "Nothing to list yet.",
                size,
                0.0,
                HAlign::Left,
                VAlign::Baseline,
                false,
                MUTED,
            );
        }
        sheets.push(sheet);
        start = end;
        if start >= rows.len() {
            break;
        }
    }
    sheets
}

#[allow(clippy::too_many_arguments)]
fn cell_text(
    p: &mut Drawing,
    text: &str,
    x: f64,
    w: f64,
    y: f64,
    size: f64,
    bold: bool,
    align: HAlign,
    color: Rgb,
) {
    let t = fit(text, size, w - 3.0, bold);
    let at = match align {
        HAlign::Left => DVec2::new(x + 1.5, y),
        HAlign::Center => DVec2::new(x + w * 0.5, y),
        HAlign::Right => DVec2::new(x + w - 1.5, y),
    };
    p.text(
        Layer::Sheet,
        at,
        t,
        size,
        0.0,
        align,
        VAlign::Baseline,
        bold,
        color,
    );
}

fn n2(v: f64) -> String {
    format!("{v:.2}")
}

pub fn room_schedule_sheets(cx: &Context, r: &Report, opts: &SheetOptions) -> Vec<Sheet> {
    table_sheets(
        cx,
        "Room schedule",
        &[
            Column {
                title: "Floor",
                width: 1.2,
                align: HAlign::Left,
            },
            Column {
                title: "Room",
                width: 1.8,
                align: HAlign::Left,
            },
            Column {
                title: "Net area (m²)",
                width: 1.0,
                align: HAlign::Right,
            },
            Column {
                title: "Gross (m²)",
                width: 0.9,
                align: HAlign::Right,
            },
            Column {
                title: "Perimeter (m)",
                width: 1.0,
                align: HAlign::Right,
            },
            Column {
                title: "Length × width (m)",
                width: 1.3,
                align: HAlign::Right,
            },
            Column {
                title: "Height (m)",
                width: 0.8,
                align: HAlign::Right,
            },
            Column {
                title: "Floor finish",
                width: 1.6,
                align: HAlign::Left,
            },
        ],
        &r.rooms
            .iter()
            .map(|x| {
                vec![
                    x.level.clone(),
                    x.name.clone(),
                    n2(x.net_area),
                    n2(x.gross_area),
                    n2(x.perimeter),
                    format!("{} × {}", n2(x.length), n2(x.width)),
                    n2(x.height),
                    x.floor.clone(),
                ]
            })
            .collect::<Vec<_>>(),
        opts,
    )
}

/// Summary, room schedule, quantities and material list.
pub fn report_sheets(cx: &Context, r: &Report, opts: &SheetOptions) -> Vec<Sheet> {
    let mut out = summary_sheet(cx, r, opts, None);
    out.extend(room_schedule_sheets(cx, r, opts));
    out.extend(table_sheets(
        cx,
        "Quantities (estimate)",
        &[
            Column {
                title: "Group",
                width: 1.3,
                align: HAlign::Left,
            },
            Column {
                title: "Item",
                width: 2.6,
                align: HAlign::Left,
            },
            Column {
                title: "Quantity",
                width: 0.9,
                align: HAlign::Right,
            },
            Column {
                title: "Unit",
                width: 0.5,
                align: HAlign::Left,
            },
            Column {
                title: "Note",
                width: 1.8,
                align: HAlign::Left,
            },
        ],
        &r.quantities
            .iter()
            .map(|x| {
                vec![
                    x.group.clone(),
                    x.item.clone(),
                    if x.unit == "pcs" {
                        format!("{}", x.quantity as i64)
                    } else {
                        n2(x.quantity)
                    },
                    x.unit.clone(),
                    x.note.clone(),
                ]
            })
            .collect::<Vec<_>>(),
        opts,
    ));
    out.extend(table_sheets(
        cx,
        "Material list",
        &[
            Column {
                title: "Material",
                width: 2.0,
                align: HAlign::Left,
            },
            Column {
                title: "Category",
                width: 1.0,
                align: HAlign::Left,
            },
            Column {
                title: "Used for",
                width: 1.6,
                align: HAlign::Left,
            },
            Column {
                title: "Area (m²)",
                width: 0.9,
                align: HAlign::Right,
            },
        ],
        &r.materials
            .iter()
            .map(|x| {
                vec![
                    x.material.clone(),
                    format!("{:?}", x.category),
                    x.used_for.clone(),
                    n2(x.area),
                ]
            })
            .collect::<Vec<_>>(),
        opts,
    ));
    out
}

/// Project summary: key figures, floors and (optionally) a picture.
pub fn summary_sheet(
    cx: &Context,
    r: &Report,
    opts: &SheetOptions,
    cover: Option<&Picture>,
) -> Vec<Sheet> {
    let title = if cover.is_some() {
        "Presentation"
    } else {
        "Project summary"
    };
    let (mut sheet, lo, hi) = blank(opts, &info_with_slot(cx.info(title, "-")));
    let p = &mut sheet.paper;
    let panel_w = if cover.is_some() {
        ((hi.x - lo.x) * 0.3).clamp(70.0, 120.0)
    } else {
        hi.x - lo.x
    };
    let x = lo.x + 3.0;
    let mut y = lo.y + 10.0;
    p.text(
        Layer::Sheet,
        DVec2::new(x, y),
        fit(&r.project, 7.0, panel_w - 6.0, true),
        7.0,
        0.0,
        HAlign::Left,
        VAlign::Baseline,
        true,
        INK,
    );
    y += 6.0;
    if !r.description.trim().is_empty() {
        for line in wrap(&r.description, 2.8, panel_w - 6.0).into_iter().take(6) {
            p.text(
                Layer::Sheet,
                DVec2::new(x, y),
                line,
                2.8,
                0.0,
                HAlign::Left,
                VAlign::Baseline,
                false,
                MUTED,
            );
            y += 4.2;
        }
    }
    y += 4.0;
    for (k, v) in crate::report::summary_lines(r) {
        p.text(
            Layer::Sheet,
            DVec2::new(x, y),
            k,
            2.6,
            0.0,
            HAlign::Left,
            VAlign::Baseline,
            false,
            MUTED,
        );
        p.text(
            Layer::Sheet,
            DVec2::new(x + panel_w - 6.0, y),
            v,
            2.8,
            0.0,
            HAlign::Right,
            VAlign::Baseline,
            true,
            INK,
        );
        y += 3.0;
        p.line(
            Layer::Sheet,
            vec![DVec2::new(x, y), DVec2::new(x + panel_w - 6.0, y)],
            Pen::solid(RULE, 0.15),
        );
        y += 3.6;
    }
    y += 4.0;
    p.text(
        Layer::Sheet,
        DVec2::new(x, y),
        "Floors",
        3.2,
        0.0,
        HAlign::Left,
        VAlign::Baseline,
        true,
        INK,
    );
    y += 5.0;
    for l in &r.levels {
        let line = format!(
            "{}: {} rooms, {} net",
            l.name,
            l.rooms,
            crate::plan::format_area(l.net_area)
        );
        p.text(
            Layer::Sheet,
            DVec2::new(x, y),
            fit(&line, 2.6, panel_w - 6.0, false),
            2.6,
            0.0,
            HAlign::Left,
            VAlign::Baseline,
            false,
            INK,
        );
        y += 4.4;
    }
    if let Some(pic) = cover {
        picture(
            p,
            pic,
            DVec2::new(lo.x + panel_w + 2.0, lo.y + 2.0),
            hi - DVec2::splat(2.0),
        );
    } else {
        y += 6.0;
        let note = "Areas, lengths and quantities are computed from the model for planning and budgeting a concept. \
They are estimates: wall volumes count corners twice, and nothing here replaces a survey, structural design or a bill of quantities by a professional.";
        for line in wrap(note, 2.4, panel_w.min(170.0) - 6.0) {
            p.text(
                Layer::Sheet,
                DVec2::new(x, y),
                line,
                2.4,
                0.0,
                HAlign::Left,
                VAlign::Baseline,
                false,
                MUTED,
            );
            y += 3.6;
        }
    }
    vec![sheet]
}

/// Greedy word wrap for Helvetica at `size`.
pub fn wrap(text: &str, size: f64, width: f64) -> Vec<String> {
    let mut lines = Vec::new();
    for para in text.lines() {
        let mut line = String::new();
        for w in para.split_whitespace() {
            let next = if line.is_empty() {
                w.to_string()
            } else {
                format!("{line} {w}")
            };
            if text_width(&next, size, false) > width && !line.is_empty() {
                lines.push(std::mem::take(&mut line));
                line = w.to_string();
            } else {
                line = next;
            }
        }
        if !line.is_empty() {
            lines.push(line);
        }
    }
    lines
}

/// What goes into a presentation set.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase", default)]
pub struct PresentationOptions {
    pub sheet: SheetOptions,
    pub plan: PlanOptions,
    pub plans: bool,
    pub elevations: bool,
    pub views: bool,
    pub schedule: bool,
}

impl Default for PresentationOptions {
    fn default() -> Self {
        PresentationOptions {
            sheet: SheetOptions::default(),
            plan: PlanOptions::default(),
            plans: true,
            elevations: true,
            views: true,
            schedule: true,
        }
    }
}

/// Cover with the first picture and the key figures, then plans,
/// elevations, the remaining pictures and the room schedule.
pub fn presentation(
    cx: &Context,
    r: &Report,
    pictures: &[Picture],
    elevations: &[(ElevationFrame, Picture)],
    o: &PresentationOptions,
) -> (Vec<Sheet>, Vec<String>) {
    let mut warnings = Vec::new();
    let mut sheets = summary_sheet(cx, r, &o.sheet, pictures.first());
    if o.plans {
        let levels: Vec<LevelId> = cx
            .snap
            .document
            .levels
            .iter()
            .filter(|l| l.visible)
            .map(|l| l.id)
            .collect();
        let (s, w) = plan_sheets(cx, &levels, &o.plan, &o.sheet);
        sheets.extend(s);
        warnings.extend(w);
    }
    if o.elevations && !elevations.is_empty() {
        sheets.extend(elevation_sheets(cx, elevations, &o.sheet));
    }
    if o.views && pictures.len() > 1 {
        sheets.extend(picture_sheets(cx, &pictures[1..], &o.sheet));
    }
    if o.schedule {
        sheets.extend(room_schedule_sheets(cx, r, &o.sheet));
    }
    number(&mut sheets);
    (sheets, warnings)
}
