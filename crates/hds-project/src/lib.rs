//! `.hds` project package.
//!
//! A ZIP archive containing:
//! - `manifest.json`  — [`Manifest`]: format id, schema version, app version.
//! - `document.json`  — the [`hds_core::Document`].
//! - `assets/<id>/…`  — imported models used by the document: `model.json`,
//!   `model.bin`, `textures/…` (see `hds_assets::store`).
//!
//! Saves are atomic: the archive is written to `<file>.tmp` and renamed.
//! The previous file is kept as `<file>.bak`.
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use hds_assets::AssetMap;
use hds_core::{Document, FORMAT_VERSION};
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const FORMAT_ID: &str = "home-design-studio";
pub const EXTENSION: &str = "hds";

#[derive(Debug, Error)]
pub enum ProjectError {
    #[error("Could not access the file: {0}")]
    Io(#[from] std::io::Error),
    #[error("This file is not a valid Home Design Studio project ({0}).")]
    Invalid(String),
    #[error("This project was created by a newer version of Home Design Studio (format {0}). Please update the app.")]
    TooNew(u32),
}

impl From<zip::result::ZipError> for ProjectError {
    fn from(e: zip::result::ZipError) -> Self {
        ProjectError::Invalid(e.to_string())
    }
}
impl From<serde_json::Error> for ProjectError {
    fn from(e: serde_json::Error) -> Self {
        ProjectError::Invalid(e.to_string())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub format: String,
    pub format_version: u32,
    pub app_version: String,
    pub saved_unix: u64,
}

/// A project read from disk.
#[derive(Debug, Clone)]
pub struct Loaded {
    pub doc: Document,
    /// Model data of `doc.assets` that could be read.
    pub assets: AssetMap,
    /// Problems that did not stop loading (a damaged model).
    pub warnings: Vec<String>,
}

/// Serialise a document and the data of its imported models into `.hds`
/// bytes. Models without data in `assets` are left out (their items stay in
/// the document and show as missing).
pub fn to_bytes(
    doc: &Document,
    assets: &AssetMap,
    app_version: &str,
) -> Result<Vec<u8>, ProjectError> {
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut zip = zip::ZipWriter::new(&mut buf);
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        let manifest = Manifest {
            format: FORMAT_ID.into(),
            format_version: FORMAT_VERSION,
            app_version: app_version.into(),
            saved_unix: hds_core::now_unix(),
        };
        zip.start_file("manifest.json", opts)?;
        zip.write_all(&serde_json::to_vec_pretty(&manifest)?)?;
        zip.start_file("document.json", opts)?;
        zip.write_all(&serde_json::to_vec_pretty(doc)?)?;
        for id in doc.assets.keys() {
            let Some(model) = assets.get(id) else {
                continue;
            };
            for (rel, bytes) in hds_assets::store::encode(model) {
                // Images are already compressed.
                let o = if rel.starts_with("textures/") {
                    opts.compression_method(zip::CompressionMethod::Stored)
                } else {
                    opts
                };
                zip.start_file(format!("assets/{id}/{rel}"), o)?;
                zip.write_all(&bytes)?;
            }
        }
        zip.finish()?;
    }
    Ok(buf.into_inner())
}

/// Parse `.hds` bytes, migrating older schema versions.
pub fn from_bytes(bytes: &[u8]) -> Result<Loaded, ProjectError> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes))?;
    let manifest: Manifest = {
        let mut s = String::new();
        zip.by_name("manifest.json")
            .map_err(|_| ProjectError::Invalid("missing manifest".into()))?
            .read_to_string(&mut s)?;
        serde_json::from_str(&s)?
    };
    if manifest.format != FORMAT_ID {
        return Err(ProjectError::Invalid(format!(
            "unknown format '{}'",
            manifest.format
        )));
    }
    if manifest.format_version > FORMAT_VERSION {
        return Err(ProjectError::TooNew(manifest.format_version));
    }
    let mut s = String::new();
    zip.by_name("document.json")
        .map_err(|_| ProjectError::Invalid("missing document".into()))?
        .read_to_string(&mut s)?;
    let value: serde_json::Value = serde_json::from_str(&s)?;
    let value = migrate(value, manifest.format_version)?;
    let mut doc: Document = serde_json::from_value(value)?;
    doc.format_version = FORMAT_VERSION;
    // Built-in materials added to the app after this project was made.
    for m in hds_core::materials::builtin_materials() {
        doc.materials.entry(m.id.clone()).or_insert(m);
    }
    let mut assets = AssetMap::new();
    let mut warnings = Vec::new();
    for (id, meta) in &doc.assets {
        let read = |rel: &str| -> Option<Vec<u8>> {
            let mut z = zip.clone();
            let mut f = z.by_name(&format!("assets/{id}/{rel}")).ok()?;
            let mut v = Vec::with_capacity(f.size() as usize);
            f.read_to_end(&mut v).ok()?;
            Some(v)
        };
        match hds_assets::store::decode(read) {
            Ok(m) => {
                assets.insert(id.clone(), std::sync::Arc::new(m));
            }
            Err(e) => warnings.push(format!("\"{}\" could not be loaded: {e}", meta.name)),
        }
    }
    Ok(Loaded {
        doc,
        assets,
        warnings,
    })
}

/// Upgrade raw JSON from `from` to the current schema. Each future version
/// adds one step here; steps must never be removed.
fn migrate(value: serde_json::Value, from: u32) -> Result<serde_json::Value, ProjectError> {
    match from {
        1 => Ok(value),
        v => Err(ProjectError::Invalid(format!(
            "unsupported format version {v}"
        ))),
    }
}

/// Atomically save to `path`, keeping the previous version as `.bak`.
pub fn save(
    doc: &Document,
    assets: &AssetMap,
    path: &Path,
    app_version: &str,
) -> Result<(), ProjectError> {
    let bytes = to_bytes(doc, assets, app_version)?;
    let tmp = path.with_extension("hds.tmp");
    {
        let mut f = File::create(&tmp)?;
        f.write_all(&bytes)?;
        f.sync_all()?;
    }
    if path.exists() {
        let _ = fs::copy(path, path.with_extension("hds.bak"));
    }
    fs::rename(&tmp, path)?;
    Ok(())
}

pub fn load(path: &Path) -> Result<Loaded, ProjectError> {
    from_bytes(&fs::read(path)?)
}

/// Autosave / crash-recovery location inside the app data directory.
pub fn recovery_path(app_data_dir: &Path) -> PathBuf {
    app_data_dir.join("recovery").join("autosave.hds")
}

/// Information stored next to the recovery file.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryInfo {
    pub original_path: Option<String>,
    pub project_name: String,
    #[ts(type = "number")]
    pub saved_unix: u64,
}

pub fn write_recovery(
    app_data_dir: &Path,
    doc: &Document,
    assets: &AssetMap,
    original: Option<&Path>,
    app_version: &str,
) -> Result<(), ProjectError> {
    let p = recovery_path(app_data_dir);
    fs::create_dir_all(p.parent().unwrap())?;
    save(doc, assets, &p, app_version)?;
    let info = RecoveryInfo {
        original_path: original.map(|o| o.display().to_string()),
        project_name: doc.meta.name.clone(),
        saved_unix: hds_core::now_unix(),
    };
    fs::write(p.with_extension("json"), serde_json::to_vec_pretty(&info)?)?;
    Ok(())
}

pub fn read_recovery(app_data_dir: &Path) -> Option<(RecoveryInfo, Loaded)> {
    let p = recovery_path(app_data_dir);
    let info: RecoveryInfo =
        serde_json::from_slice(&fs::read(p.with_extension("json")).ok()?).ok()?;
    let doc = load(&p).ok()?;
    Some((info, doc))
}

pub fn clear_recovery(app_data_dir: &Path) {
    let p = recovery_path(app_data_dir);
    let _ = fs::remove_file(&p);
    let _ = fs::remove_file(p.with_extension("json"));
    let _ = fs::remove_file(p.with_extension("hds.bak"));
}

/// Most-recently-used project list persisted as JSON.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RecentProjects {
    pub entries: Vec<RecentEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct RecentEntry {
    pub path: String,
    pub name: String,
    #[ts(type = "number")]
    pub opened_unix: u64,
}

impl RecentProjects {
    pub const MAX: usize = 12;

    pub fn load(file: &Path) -> Self {
        fs::read(file)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }
    pub fn save(&self, file: &Path) -> Result<(), ProjectError> {
        if let Some(d) = file.parent() {
            fs::create_dir_all(d)?;
        }
        fs::write(file, serde_json::to_vec_pretty(self)?)?;
        Ok(())
    }
    pub fn touch(&mut self, path: &Path, name: &str) {
        let p = path.display().to_string();
        self.entries.retain(|e| e.path != p);
        self.entries.insert(
            0,
            RecentEntry {
                path: p,
                name: name.into(),
                opened_unix: hds_core::now_unix(),
            },
        );
        self.entries.truncate(Self::MAX);
    }
    /// Drop entries whose files no longer exist.
    pub fn prune(&mut self) {
        self.entries.retain(|e| Path::new(&e.path).exists());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hds_core::{execute, Command, DVec2, WallKind};

    fn sample() -> Document {
        let mut d = Document::new("Sample house");
        let l = d.levels[0].id;
        execute(
            &mut d,
            Command::AddWalls {
                level: l,
                points: vec![
                    DVec2::new(0.0, 0.0),
                    DVec2::new(6.0, 0.0),
                    DVec2::new(6.0, 5.0),
                    DVec2::new(0.0, 5.0),
                ],
                closed: true,
                kind: WallKind::Exterior,
                thickness: None,
            },
        )
        .unwrap();
        d
    }

    fn tmpdir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("hds-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn roundtrip_bytes() {
        let d = sample();
        let back = from_bytes(&to_bytes(&d, &AssetMap::new(), "test").unwrap()).unwrap();
        assert_eq!(d, back.doc);
        assert!(back.assets.is_empty() && back.warnings.is_empty());
    }

    #[test]
    fn save_load_file_with_backup() {
        let dir = tmpdir("save");
        let p = dir.join("house.hds");
        let mut d = sample();
        save(&d, &AssetMap::new(), &p, "test").unwrap();
        d.meta.name = "Renamed".into();
        save(&d, &AssetMap::new(), &p, "test").unwrap();
        assert_eq!(load(&p).unwrap().doc.meta.name, "Renamed");
        assert_eq!(
            load(&p.with_extension("hds.bak")).unwrap().doc.meta.name,
            "Sample house"
        );
        assert!(!p.with_extension("hds.tmp").exists());
    }

    #[test]
    fn rejects_newer_and_garbage() {
        assert!(matches!(
            from_bytes(b"not a zip"),
            Err(ProjectError::Invalid(_))
        ));
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut z = zip::ZipWriter::new(&mut buf);
            z.start_file("manifest.json", zip::write::SimpleFileOptions::default())
                .unwrap();
            z.write_all(br#"{"format":"home-design-studio","formatVersion":999,"appVersion":"x","savedUnix":0}"#).unwrap();
            z.finish().unwrap();
        }
        assert!(matches!(
            from_bytes(&buf.into_inner()),
            Err(ProjectError::TooNew(999))
        ));
    }

    #[test]
    fn recovery_cycle() {
        let dir = tmpdir("recovery");
        let d = sample();
        write_recovery(&dir, &d, &AssetMap::new(), None, "test").unwrap();
        let (info, back) = read_recovery(&dir).unwrap();
        assert_eq!(info.project_name, "Sample house");
        assert_eq!(back.doc, d);
        clear_recovery(&dir);
        assert!(read_recovery(&dir).is_none());
    }

    /// A placed imported model travels inside the package, textures too.
    #[test]
    fn imported_models_are_stored_in_the_package() {
        use hds_assets::model::{
            normalize, ModelMaterial, ModelTexture, RawModel, RawVertex, UpAxis,
        };
        use hds_core::{asset_material_id, Material, MaterialCategory, ProjectAsset};
        let mut raw = RawModel::default();
        raw.textures.push(ModelTexture {
            file: "oak.jpg".into(),
            bytes: vec![0xFF, 0xD8, 1, 2, 3],
        });
        let m = raw.add_material(ModelMaterial {
            name: "Oak".into(),
            color: [1.0; 4],
            texture: Some(0),
            double_sided: true,
        });
        let v = |x: f64, y: f64, z: f64| RawVertex {
            p: glam::DVec3::new(x, y, z),
            n: None,
            uv: [0.0, 0.0],
        };
        raw.push_tri(m, [v(0.0, 0.0, 0.0), v(1.0, 0.0, 0.0), v(0.0, 1.0, 0.0)]);
        let model = std::sync::Arc::new(normalize(raw, UpAxis::Y, 1.0).unwrap().0);
        let id = "8f0c1c39-0000-4000-8000-000000000001".to_string();
        let mut d = sample();
        let l = d.levels[0].id;
        let mid = asset_material_id(&id, 0);
        let asset = ProjectAsset {
            id: id.clone(),
            name: "Stool".into(),
            format: "dae".into(),
            file_name: "stool.zip".into(),
            sha256: "abc".into(),
            native_size: model.size,
            license: "3D Warehouse General Model License".into(),
            license_note: None,
            author: None,
            source_url: None,
            triangles: 1,
            materials: vec![mid.clone()],
        };
        let mat = Material {
            id: mid.clone(),
            name: "Oak".into(),
            category: MaterialCategory::Imported,
            color: "#ffffff".into(),
            roughness: 0.8,
            metalness: 0.0,
            opacity: 1.0,
            texture: Some(format!("asset:{id}/oak.jpg")),
            texture_scale: 1.0,
            texture_rotation: 0.0,
            texture_offset: [0.0, 0.0],
            double_sided: true,
        };
        execute(
            &mut d,
            Command::PlaceAsset {
                asset,
                materials: vec![mat],
                level: l,
                position: DVec2::new(1.0, 1.0),
                rotation: 0.0,
                size: glam::DVec3::new(1.0, 0.5, 1.0),
                elevation: 0.0,
            },
        )
        .unwrap();
        let mut assets = AssetMap::new();
        assets.insert(id.clone(), model.clone());
        let bytes = to_bytes(&d, &assets, "test").unwrap();
        let back = from_bytes(&bytes).unwrap();
        assert_eq!(back.doc, d);
        assert_eq!(back.assets.get(&id).map(|m| &**m), Some(&*model));
        assert_eq!(
            back.assets[&id].textures[0].bytes,
            vec![0xFF, 0xD8, 1, 2, 3]
        );
        assert!(back.warnings.is_empty());
        // Without the data the project still opens, with a warning.
        let back = from_bytes(&to_bytes(&d, &AssetMap::new(), "test").unwrap()).unwrap();
        assert!(back.assets.is_empty());
        assert_eq!(back.warnings.len(), 1);
        assert!(back.warnings[0].contains("Stool"));
    }

    #[test]
    fn recent_list_dedupes_and_orders() {
        let mut r = RecentProjects::default();
        r.touch(Path::new("/a.hds"), "A");
        r.touch(Path::new("/b.hds"), "B");
        r.touch(Path::new("/a.hds"), "A");
        assert_eq!(r.entries.len(), 2);
        assert_eq!(r.entries[0].name, "A");
    }

    #[test]
    fn phase4_documents_without_roofs_still_load() {
        // Strip everything Phase 5 added, as an older file would look.
        let mut v = serde_json::to_value(sample()).unwrap();
        let o = v.as_object_mut().unwrap();
        o.remove("roofs");
        o.remove("balconies");
        let s = o.get_mut("settings").unwrap().as_object_mut().unwrap();
        for k in ["windowFrameMaterial", "doorMaterial", "facadeStyle"] {
            s.remove(k);
        }
        let doc: Document = serde_json::from_value(v).unwrap();
        assert!(doc.roofs.is_empty() && doc.balconies.is_empty());
        assert_eq!(
            doc.settings.window_frame_material,
            hds_core::materials::DEFAULT_FRAME_MATERIAL
        );
        assert_eq!(doc.settings.facade_style, None);
    }
}
