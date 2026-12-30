//! External 3D assets: a format adapter architecture that turns files into
//! one normalised [`Model`], plus thumbnails and the local asset library.
//!
//! | Format | Adapter |
//! |---|---|
//! | `.glb`, `.gltf` | native ([`gltf_import`]) |
//! | `.dae` (COLLADA; 3D Warehouse "Collada File", SketchUp export) | native ([`dae`]) |
//! | `.obj` + `.mtl` | native ([`obj_stl`]) |
//! | `.stl` | native ([`obj_stl`]) |
//! | `.zip`, `.kmz` | unpacked, then the best model inside is imported |
//! | `.fbx`, `.3ds`, `.ply`, `.usd*`, `.abc`, `.blend`, … | conversion workflow ([`convert`]): Blender or Assimp → GLB |
//! | `.skp` | not readable: the SketchUp format is proprietary; see [`AssetError::SketchUp`] |
pub mod convert;
pub mod dae;
pub mod files;
pub mod gltf_import;
pub mod library;
pub mod model;
pub mod obj_stl;
pub mod store;
pub mod thumbnail;

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use convert::{ConverterInfo, Converters};
pub use model::{Model, ModelMaterial, ModelPart, ModelTexture, PlanPart};

/// Loaded model data by asset id.
pub type AssetMap = std::collections::HashMap<String, std::sync::Arc<Model>>;

#[derive(Debug, Error)]
pub enum AssetError {
    #[error("Could not read the file: {0}")]
    Io(#[from] std::io::Error),
    #[error("Could not import the model: {0}.")]
    Parse(String),
    #[error("The file contains no visible geometry.")]
    Empty,
    #[error("The model is too large ({0} triangles). Simplify it before importing.")]
    TooLarge(usize),
    #[error("SketchUp .skp files cannot be read directly (the format is proprietary). In 3D Warehouse choose the \"Collada File (.dae)\" download, or open the model in SketchUp and use File › Export › 3D Model as COLLADA (.dae), OBJ or FBX, then import that file.")]
    SketchUp,
    #[error("\".{0}\" files are not supported. Supported: {list}.", list = SUPPORTED_LIST)]
    Unsupported(String),
    #[error("\".{0}\" files need a converter. Install Blender (free) or the Assimp command line tool, then import again.")]
    NoConverter(String),
    #[error("Conversion failed: {0}")]
    Converter(String),
    #[error("The archive contains no supported 3D model.")]
    NothingInArchive,
}

const SUPPORTED_LIST: &str = "GLB, glTF, COLLADA (.dae), OBJ, STL, ZIP/KMZ archives; FBX, 3DS, PLY, USD, Alembic and .blend with Blender or Assimp installed";

/// Formats read without any external tool.
pub const NATIVE_FORMATS: &[&str] = &["glb", "gltf", "dae", "obj", "stl", "zip", "kmz"];

/// Units of a file that does not state them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum Units {
    #[default]
    Auto,
    Metres,
    Centimetres,
    Millimetres,
    Inches,
    Feet,
}

impl Units {
    pub fn metres(self) -> Option<f64> {
        Some(match self {
            Units::Auto => return None,
            Units::Metres => 1.0,
            Units::Centimetres => 0.01,
            Units::Millimetres => 0.001,
            Units::Inches => 0.0254,
            Units::Feet => 0.3048,
        })
    }
    fn from_metres(m: f64) -> Units {
        [
            Units::Metres,
            Units::Centimetres,
            Units::Millimetres,
            Units::Inches,
            Units::Feet,
        ]
        .into_iter()
        .find(|u| (u.metres().unwrap() - m).abs() < 1e-9)
        .unwrap_or(Units::Metres)
    }
}

#[derive(Debug, Clone, Default)]
pub struct ImportOptions {
    pub units: Units,
    pub converters: Converters,
}

/// What we learned about a file while importing it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct ImportInfo {
    /// Format of the model that was read (`dae`, `glb`, `fbx`, …).
    pub format: String,
    /// `zip` / `kmz` when the model came in an archive.
    pub container: Option<String>,
    /// Converter used (`Blender`, `Assimp`).
    pub converted_with: Option<String>,
    /// File name of the model (inside the archive if any).
    pub model_file: String,
    /// Units applied, and whether the file stated them.
    pub units: Units,
    pub units_from_file: bool,
    /// Exact scale when the file states a unit not in [`Units`].
    pub unit_metres: f64,
    pub author: Option<String>,
    pub authoring_tool: Option<String>,
    /// Copyright or licence text found in the file or archive.
    pub license_text: Option<String>,
    pub warnings: Vec<String>,
}

pub struct Imported {
    pub model: Model,
    pub info: ImportInfo,
}

fn ext_of(p: &Path) -> String {
    p.extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

/// Import any supported file (or archive) into a normalised model.
pub fn import_file(path: &Path, opts: &ImportOptions) -> Result<Imported, AssetError> {
    let ext = ext_of(path);
    match ext.as_str() {
        "zip" | "kmz" => {
            let bytes = std::fs::read(path)?;
            let tmp = files::TempDir::new("hds-import")?;
            files::unzip(&bytes, tmp.path())?;
            let all = files::walk(tmp.path());
            let main = pick_main(&all, opts)?;
            let f = files::Files::with_root(&main, tmp.path());
            let mut imported = import_main(&main, &f, opts)?;
            imported.info.container = Some(ext);
            // Written with "/" on every system: it is saved with the project.
            imported.info.model_file = main
                .strip_prefix(tmp.path())
                .unwrap_or(&main)
                .components()
                .map(|c| c.as_os_str().to_string_lossy())
                .collect::<Vec<_>>()
                .join("/");
            if imported.info.license_text.is_none() {
                imported.info.license_text = license_file(&all);
            }
            Ok(imported)
        }
        _ => {
            let f = files::Files::new(path);
            let mut imported = import_main(path, &f, opts)?;
            imported.info.model_file = path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            if imported.info.license_text.is_none() {
                if let Some(dir) = path.parent() {
                    let siblings: Vec<PathBuf> = std::fs::read_dir(dir)
                        .map(|rd| rd.flatten().map(|e| e.path()).collect())
                        .unwrap_or_default();
                    imported.info.license_text = license_file(&siblings);
                }
            }
            Ok(imported)
        }
    }
}

/// The model inside an archive: best native format first, then
/// convertible ones; shallowest and largest wins within a format.
fn pick_main(all: &[PathBuf], opts: &ImportOptions) -> Result<PathBuf, AssetError> {
    let rank = |p: &PathBuf| -> Option<usize> {
        let e = ext_of(p);
        if p.components().any(|c| c.as_os_str() == "__MACOSX") {
            return None;
        }
        let order = [
            "glb", "gltf", "dae", "obj", "fbx", "blend", "3ds", "ply", "usdz", "usd", "usdc",
            "usda", "abc", "x3d", "stl",
        ];
        let r = order.iter().position(|o| *o == e)?;
        let convertible = !["glb", "gltf", "dae", "obj", "stl"].contains(&e.as_str());
        if convertible && opts.converters.blender.is_none() && opts.converters.assimp.is_none() {
            return Some(r + 100);
        }
        Some(r)
    };
    let best = all
        .iter()
        .filter_map(|p| {
            Some((
                rank(p)?,
                p.components().count(),
                std::cmp::Reverse(std::fs::metadata(p).map(|m| m.len()).unwrap_or(0)),
                p,
            ))
        })
        .min();
    match best {
        Some((_, _, _, p)) => Ok(p.clone()),
        None if all.iter().any(|p| ext_of(p) == "skp") => Err(AssetError::SketchUp),
        None => Err(AssetError::NothingInArchive),
    }
}

/// First few KB of a licence/readme file in a download.
fn license_file(paths: &[PathBuf]) -> Option<String> {
    let p = paths.iter().find(|p| {
        let n = p
            .file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        (n.starts_with("license")
            || n.starts_with("licence")
            || n.starts_with("readme")
            || n.starts_with("copyright"))
            && (n.ends_with(".txt") || n.ends_with(".md") || !n.contains('.'))
    })?;
    let t = std::fs::read(p).ok()?;
    let s = String::from_utf8_lossy(&t[..t.len().min(4000)])
        .trim()
        .to_string();
    (!s.is_empty()).then_some(s)
}

/// Largest extent of raw geometry in file units.
fn raw_extent(raw: &model::RawModel) -> f64 {
    let mut min = glam::DVec3::splat(f64::INFINITY);
    let mut max = glam::DVec3::splat(f64::NEG_INFINITY);
    for v in raw.tris.values().flatten() {
        min = min.min(v.p);
        max = max.max(v.p);
    }
    (max - min).max_element()
}

fn import_main(
    path: &Path,
    files: &files::Files,
    opts: &ImportOptions,
) -> Result<Imported, AssetError> {
    let ext = ext_of(path);
    let mut info = ImportInfo {
        format: ext.clone(),
        ..Default::default()
    };
    // (raw, up axis, metres per unit stated by the file)
    let (raw, up, file_unit) = match ext.as_str() {
        "dae" => {
            let (raw, i) = dae::import(&std::fs::read(path)?, files)?;
            info.author = i.author;
            info.authoring_tool = i.tool;
            (raw, i.up.unwrap_or(model::UpAxis::Y), i.unit.or(Some(1.0)))
        }
        "glb" | "gltf" => {
            let (raw, i) = gltf_import::import(&std::fs::read(path)?, files)?;
            info.authoring_tool = i.generator;
            info.license_text = i.copyright;
            (raw, model::UpAxis::Y, Some(1.0))
        }
        "obj" => (
            obj_stl::import_obj(&std::fs::read(path)?, files)?,
            model::UpAxis::Y,
            None,
        ),
        "stl" => (
            obj_stl::import_stl(&std::fs::read(path)?)?,
            model::UpAxis::Z,
            None,
        ),
        "skp" => return Err(AssetError::SketchUp),
        e if Converters::can_convert(e) => {
            let tmp = files::TempDir::new("hds-convert")?;
            let (glb, tool) = opts.converters.convert(path, tmp.path())?;
            let (raw, i) = gltf_import::import(&std::fs::read(&glb)?, &files::Files::new(&glb))?;
            info.converted_with = Some(tool);
            info.authoring_tool = i.generator;
            (raw, model::UpAxis::Y, Some(1.0))
        }
        e => return Err(AssetError::Unsupported(e.to_string())),
    };
    let unit = match (opts.units.metres(), file_unit) {
        (Some(u), _) => {
            info.units = opts.units;
            u
        }
        (None, Some(u)) => {
            info.units_from_file = true;
            info.units = Units::from_metres(u);
            u
        }
        (None, None) => {
            let l = raw_extent(&raw);
            let guess = if ext == "stl" {
                Units::Millimetres
            } else if l <= 20.0 {
                Units::Metres
            } else if l <= 2000.0 {
                Units::Centimetres
            } else {
                Units::Millimetres
            };
            info.units = guess;
            info.warnings.push(format!(
                "The file does not state its units; {} were assumed. Check the size after placing.",
                unit_label(guess)
            ));
            guess.metres().unwrap()
        }
    };
    info.unit_metres = unit;
    let mut raw_warnings = std::mem::take(&mut info.warnings);
    let (model, warnings) = model::normalize(raw, up, unit)?;
    raw_warnings.extend(warnings);
    info.warnings = raw_warnings;
    Ok(Imported { model, info })
}

fn unit_label(u: Units) -> &'static str {
    match u {
        Units::Auto => "automatic units",
        Units::Metres => "metres",
        Units::Centimetres => "centimetres",
        Units::Millimetres => "millimetres",
        Units::Inches => "inches",
        Units::Feet => "feet",
    }
}

/// Whether a file name looks importable (natively or by conversion).
pub fn is_importable(path: &Path) -> bool {
    let e = ext_of(path);
    NATIVE_FORMATS.contains(&e.as_str()) || Converters::can_convert(&e) || e == "skp"
}

/// SHA-256 of bytes, lowercase hex.
pub fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::Digest;
    let d = sha2::Sha256::digest(bytes);
    d.iter().map(|b| format!("{b:02x}")).collect()
}
