//! Export of drawings (SVG, PDF, DXF), reports (PDF, CSV), presentation
//! sets and 3D models (glTF, OBJ, STL).
//!
//! Drawings are built once into a small vector model ([`drawing`]) from the
//! same derived data the editor shows, then written by format-specific
//! writers, so a PDF, an SVG and a DXF of a plan always agree.
pub mod drawing;
pub mod dxf;
pub mod layout;
pub mod metrics;
pub mod model3d;
pub mod pdf;
pub mod plan;
pub mod report;
pub mod sheet;
pub mod svg;
pub mod union;

use hds_building::Snapshot;
use hds_core::LevelId;
use serde::{Deserialize, Serialize};

pub use layout::{Context, ElevationFrame, Picture, PresentationOptions};
pub use model3d::{
    export_model, ExportFile, ModelExport, ModelFormat, ModelOptions, PatternImages,
};
pub use plan::PlanOptions;
pub use report::{report, Report, ReportTable};
pub use sheet::{Paper, SheetOptions};

#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    #[error("{0}")]
    Nothing(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum DrawingFormat {
    Pdf,
    Svg,
    Dxf,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct PlanExportOptions {
    pub levels: Vec<LevelId>,
    pub format: DrawingFormat,
    pub plan: PlanOptions,
    pub sheet: SheetOptions,
}

/// Files to write and things the user should know.
#[derive(Debug, Clone, PartialEq)]
pub struct ExportResult {
    pub files: Vec<ExportFile>,
    pub warnings: Vec<String>,
}

fn file_safe(s: &str) -> String {
    let s: String = s
        .chars()
        .map(|c| {
            if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '-'
            } else {
                c
            }
        })
        .collect();
    s.trim().trim_matches('.').to_string()
}

/// Floor plans as a PDF (one page per floor), SVGs (one per floor) or one
/// DXF (each floor on its own layers, all at the same coordinates).
pub fn export_plans(
    snap: &Snapshot,
    o: &PlanExportOptions,
    date: &str,
    base: &str,
) -> Result<ExportResult, ExportError> {
    let doc = &snap.document;
    let levels: Vec<LevelId> = doc
        .levels
        .iter()
        .map(|l| l.id)
        .filter(|id| o.levels.contains(id))
        .collect();
    if levels.is_empty() {
        return Err(ExportError::Nothing(
            "Choose at least one floor to export.".into(),
        ));
    }
    let cx = Context {
        snap,
        date: date.into(),
    };
    match o.format {
        DrawingFormat::Pdf | DrawingFormat::Svg => {
            let (mut sheets, warnings) = layout::plan_sheets(&cx, &levels, &o.plan, &o.sheet);
            if sheets.is_empty() {
                return Err(ExportError::Nothing(
                    "There is nothing to draw on the chosen floors yet.".into(),
                ));
            }
            layout::number(&mut sheets);
            let files = if o.format == DrawingFormat::Pdf {
                vec![ExportFile {
                    name: format!("{base}.pdf"),
                    bytes: pdf::sheets_pdf(
                        &sheets,
                        &pdf::PdfInfo {
                            title: format!("{} - floor plans", doc.meta.name),
                            author: String::new(),
                        },
                    ),
                }]
            } else {
                let names: Vec<String> = levels
                    .iter()
                    .filter_map(|id| doc.level(*id))
                    .filter(|l| {
                        plan::plan_drawing(snap, l.id, &o.plan, 10.0)
                            .bounds()
                            .is_some()
                    })
                    .map(|l| l.name.clone())
                    .collect();
                sheets
                    .iter()
                    .zip(names)
                    .map(|(s, name)| ExportFile {
                        name: if levels.len() == 1 {
                            format!("{base}.svg")
                        } else {
                            format!("{base} - {}.svg", file_safe(&name))
                        },
                        bytes: svg::sheet_svg(s).into_bytes(),
                    })
                    .collect()
            };
            Ok(ExportResult { files, warnings })
        }
        DrawingFormat::Dxf => {
            let n = if o.sheet.scale == 0 {
                100
            } else {
                o.sheet.scale
            };
            let scale = sheet::mm_per_m(n);
            let drawings: Vec<(String, drawing::Drawing)> = levels
                .iter()
                .filter_map(|id| doc.level(*id))
                .map(|l| {
                    let prefix = if levels.len() == 1 {
                        String::new()
                    } else {
                        l.name.clone()
                    };
                    (prefix, plan::plan_drawing(snap, l.id, &o.plan, scale))
                })
                .collect();
            let refs: Vec<(String, &drawing::Drawing)> =
                drawings.iter().map(|(p, d)| (p.clone(), d)).collect();
            let text = dxf::drawings_dxf(&refs, n);
            let mut warnings = vec![];
            if levels.len() > 1 {
                let example = dxf::layer_name(&doc.levels[0].name, drawing::Layer::Walls);
                warnings.push(format!("Each floor is on its own layers (for example \"{example}\"); switch layers on and off to see one floor."));
            }
            Ok(ExportResult {
                files: vec![ExportFile {
                    name: format!("{base}.dxf"),
                    bytes: dxf::dxf_bytes(&text),
                }],
                warnings,
            })
        }
    }
}

/// One plan sheet as SVG (the UI turns it into a PNG at the chosen DPI).
pub fn plan_svg(
    snap: &Snapshot,
    level: LevelId,
    plan: &PlanOptions,
    sheet: &SheetOptions,
    date: &str,
) -> Result<(String, Vec<String>), ExportError> {
    let cx = Context {
        snap,
        date: date.into(),
    };
    let (mut sheets, warnings) = layout::plan_sheets(&cx, &[level], plan, sheet);
    layout::number(&mut sheets);
    let s = sheets.first().ok_or_else(|| {
        ExportError::Nothing("There is nothing to draw on this floor yet.".into())
    })?;
    Ok((svg::sheet_svg(s), warnings))
}

/// Report PDF: summary, room schedule, quantities and material list.
pub fn report_pdf(snap: &Snapshot, sheet: &SheetOptions, date: &str) -> Vec<u8> {
    let cx = Context {
        snap,
        date: date.into(),
    };
    let r = report::report(snap);
    let mut sheets = layout::report_sheets(&cx, &r, sheet);
    layout::number(&mut sheets);
    pdf::sheets_pdf(
        &sheets,
        &pdf::PdfInfo {
            title: format!("{} - schedules and quantities", snap.document.meta.name),
            author: String::new(),
        },
    )
}

/// Elevations (pictures rendered by the UI) as a PDF.
pub fn elevations_pdf(
    snap: &Snapshot,
    elevations: &[(ElevationFrame, Picture)],
    sheet: &SheetOptions,
    date: &str,
) -> Result<Vec<u8>, ExportError> {
    if elevations.is_empty() {
        return Err(ExportError::Nothing(
            "There are no elevations to export.".into(),
        ));
    }
    let cx = Context {
        snap,
        date: date.into(),
    };
    let mut sheets = layout::elevation_sheets(&cx, elevations, sheet);
    layout::number(&mut sheets);
    Ok(pdf::sheets_pdf(
        &sheets,
        &pdf::PdfInfo {
            title: format!("{} - elevations", snap.document.meta.name),
            author: String::new(),
        },
    ))
}

/// Presentation set as a PDF.
pub fn presentation_pdf(
    snap: &Snapshot,
    pictures: &[Picture],
    elevations: &[(ElevationFrame, Picture)],
    o: &PresentationOptions,
    date: &str,
) -> (Vec<u8>, Vec<String>) {
    let cx = Context {
        snap,
        date: date.into(),
    };
    let r = report::report(snap);
    let (sheets, warnings) = layout::presentation(&cx, &r, pictures, elevations, o);
    (
        pdf::sheets_pdf(
            &sheets,
            &pdf::PdfInfo {
                title: format!("{} - presentation", snap.document.meta.name),
                author: String::new(),
            },
        ),
        warnings,
    )
}

/// Width and height of a baseline JPEG (from its SOF marker).
pub fn jpeg_size(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.len() < 4 || bytes[0] != 0xff || bytes[1] != 0xd8 {
        return None;
    }
    let mut i = 2;
    while i + 9 < bytes.len() {
        if bytes[i] != 0xff {
            i += 1;
            continue;
        }
        let marker = bytes[i + 1];
        if marker == 0xd8 || marker == 0x01 || (0xd0..=0xd7).contains(&marker) || marker == 0xff {
            i += if marker == 0xff { 1 } else { 2 };
            continue;
        }
        let len = u16::from_be_bytes([bytes[i + 2], bytes[i + 3]]) as usize;
        // SOF0-SOF15 except DHT (C4), JPG (C8) and DAC (CC).
        if (0xc0..=0xcf).contains(&marker) && ![0xc4, 0xc8, 0xcc].contains(&marker) {
            let h = u16::from_be_bytes([bytes[i + 5], bytes[i + 6]]) as u32;
            let w = u16::from_be_bytes([bytes[i + 7], bytes[i + 8]]) as u32;
            return Some((w, h));
        }
        i += 2 + len;
    }
    None
}

#[cfg(test)]
mod tests {
    #[test]
    fn jpeg_sizes() {
        assert_eq!(
            super::jpeg_size(include_bytes!("../tests/data/four-by-two.jpg")),
            Some((4, 2))
        );
        assert_eq!(super::jpeg_size(b"not a jpeg"), None);
    }
}
