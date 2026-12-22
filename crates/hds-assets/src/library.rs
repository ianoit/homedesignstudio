//! The local asset library: imported models stored in the app data folder
//! so they stay available offline and across projects.
//!
//! ```text
//! library/
//!   index.json                 entries + folders
//!   assets/<id>/entry.json     copy of the entry (index can be rebuilt)
//!   assets/<id>/model.json …   normalised model (see `store`)
//!   assets/<id>/thumbnail.png
//!   assets/<id>/source/<file>  the original download, kept as imported
//! ```
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{
    import_file, sha256_hex, store, thumbnail, AssetError, ImportInfo, ImportOptions, Model, Units,
};

pub const THUMBNAIL_SIZE: u32 = 256;
const INDEX_VERSION: u32 = 1;

/// Licence of an asset, as declared by the user (or found in the download).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum License {
    #[default]
    Unknown,
    /// Made by the user.
    OwnWork,
    /// 3D Warehouse General Model License: use in your designs, no resale
    /// or redistribution of the model on its own.
    Warehouse3d,
    Cc0,
    CcBy,
    CcBySa,
    /// Bought or licensed royalty-free for use in designs.
    RoyaltyFree,
    Other,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct AssetEntry {
    pub id: String,
    pub name: String,
    pub category: String,
    pub tags: Vec<String>,
    pub favorite: bool,
    /// User folder (`None` = top level).
    pub folder: Option<String>,
    pub license: License,
    /// Licence text found in the file, or the user's notes.
    pub license_note: Option<String>,
    pub author: Option<String>,
    /// Where the model was downloaded from.
    pub source_url: Option<String>,
    /// Original file name and size in bytes.
    pub file_name: String,
    #[ts(type = "number")]
    pub file_size: u64,
    /// SHA-256 of the original file (duplicate detection).
    pub sha256: String,
    #[ts(type = "number")]
    pub added_unix: u64,
    #[ts(type = "number | null")]
    pub last_used_unix: Option<u64>,
    /// Size used when placing: width, depth, height in metres.
    pub size: [f64; 3],
    /// Size of the stored model (as imported).
    pub native_size: [f64; 3],
    pub triangles: u32,
    pub materials: u32,
    pub textures: u32,
    pub import: ImportInfo,
    /// Top-view outlines at `native_size` (width along x, depth along y).
    #[serde(default)]
    pub symbol: Vec<Vec<[f64; 2]>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct Index {
    version: u32,
    assets: Vec<AssetEntry>,
    folders: Vec<String>,
}

/// Optional details given at import time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default, ts_rs::TS)]
#[ts(optional_fields)]
#[serde(rename_all = "camelCase", default)]
pub struct ImportMeta {
    pub name: Option<String>,
    pub category: Option<String>,
    pub folder: Option<String>,
    pub license: Option<License>,
    pub source_url: Option<String>,
    pub author: Option<String>,
    pub units: Option<Units>,
}

/// Edits to an entry. Empty strings clear optional text fields.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default, ts_rs::TS)]
#[ts(optional_fields)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct AssetPatch {
    pub name: Option<String>,
    pub category: Option<String>,
    pub tags: Option<Vec<String>>,
    pub favorite: Option<bool>,
    pub folder: Option<String>,
    pub license: Option<License>,
    pub license_note: Option<String>,
    pub author: Option<String>,
    pub source_url: Option<String>,
    pub size: Option<[f64; 3]>,
    /// Reinterpret the file's units (rescales `size`).
    pub units: Option<Units>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct ImportOutcome {
    pub entry: AssetEntry,
    /// The same file was already in the library; nothing was added.
    pub duplicate: bool,
}

/// Suggested categories (users may type their own).
pub const CATEGORIES: &[&str] = &[
    "Furniture",
    "Lighting",
    "Kitchen",
    "Bathroom",
    "Decor",
    "Plants",
    "Outdoor",
    "Vehicles",
    "People",
    "Building parts",
    "Other",
];

pub struct Library {
    root: PathBuf,
    index: Index,
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn opt(s: String) -> Option<String> {
    let t = s.trim();
    (!t.is_empty()).then(|| t.to_string())
}

/// "modern_sofa-02" → "Modern sofa 02".
pub fn pretty_name(stem: &str) -> String {
    let s: String = stem
        .chars()
        .map(|c| {
            if c == '_' || c == '-' || c == '.' {
                ' '
            } else {
                c
            }
        })
        .collect();
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => "Imported model".into(),
    }
}

/// Category guessed from words in the name.
pub fn guess_category(name: &str) -> &'static str {
    let n = name.to_lowercase();
    let words: Vec<&str> = n
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    // Whole words, plurals and compounds ("armchair"), not substrings ("carpet" is no car).
    let has = |keys: &[&str]| {
        keys.iter().any(|k| {
            words
                .iter()
                .any(|w| w.ends_with(k) || w.strip_suffix('s').is_some_and(|s| s.ends_with(k)))
        })
    };
    if has(&["lamp", "light", "chandelier", "sconce", "lantern"]) {
        "Lighting"
    } else if has(&[
        "plant", "tree", "flower", "bush", "palm", "pot", "grass", "shrub",
    ]) {
        "Plants"
    } else if has(&[
        "car", "vehicle", "bike", "bicycle", "motor", "truck", "scooter",
    ]) {
        "Vehicles"
    } else if has(&[
        "kitchen",
        "fridge",
        "refrigerator",
        "oven",
        "stove",
        "microwave",
        "sink",
    ]) {
        "Kitchen"
    } else if has(&["toilet", "bath", "shower", "basin", "vanity"]) {
        "Bathroom"
    } else if has(&[
        "sofa", "chair", "table", "bed", "desk", "cabinet", "shelf", "wardrobe", "couch", "stool",
        "bench", "dresser",
    ]) {
        "Furniture"
    } else if has(&["person", "people", "man", "woman", "human", "child"]) {
        "People"
    } else if has(&["door", "window", "stair", "railing", "column", "roof"]) {
        "Building parts"
    } else if has(&[
        "vase", "frame", "art", "rug", "carpet", "curtain", "mirror", "clock", "book",
    ]) {
        "Decor"
    } else {
        "Other"
    }
}

impl Library {
    /// Open (or create) the library at `root`. A damaged index is rebuilt
    /// from the per-asset `entry.json` files.
    pub fn open(root: &Path) -> Result<Self, AssetError> {
        fs::create_dir_all(root.join("assets"))?;
        let index = match fs::read(root.join("index.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<Index>(&b).ok())
        {
            Some(i) => i,
            None => {
                let mut i = Index {
                    version: INDEX_VERSION,
                    ..Default::default()
                };
                if let Ok(rd) = fs::read_dir(root.join("assets")) {
                    for e in rd.flatten() {
                        if let Some(entry) = fs::read(e.path().join("entry.json"))
                            .ok()
                            .and_then(|b| serde_json::from_slice::<AssetEntry>(&b).ok())
                        {
                            i.assets.push(entry);
                        }
                    }
                }
                i.assets.sort_by_key(|a| a.added_unix);
                i
            }
        };
        Ok(Self {
            root: root.to_path_buf(),
            index,
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }
    pub fn entries(&self) -> &[AssetEntry] {
        &self.index.assets
    }
    pub fn folders(&self) -> Vec<String> {
        let mut f = self.index.folders.clone();
        for a in &self.index.assets {
            if let Some(x) = &a.folder {
                if !f.contains(x) {
                    f.push(x.clone());
                }
            }
        }
        f.sort_by_key(|s| s.to_lowercase());
        f
    }
    pub fn entry(&self, id: &str) -> Option<&AssetEntry> {
        self.index.assets.iter().find(|a| a.id == id)
    }
    fn dir(&self, id: &str) -> PathBuf {
        self.root.join("assets").join(id)
    }

    fn save(&self) -> Result<(), AssetError> {
        let tmp = self.root.join("index.json.tmp");
        fs::write(
            &tmp,
            serde_json::to_vec_pretty(&self.index).expect("index serialises"),
        )?;
        fs::rename(tmp, self.root.join("index.json"))?;
        Ok(())
    }

    fn save_entry(&self, e: &AssetEntry) -> Result<(), AssetError> {
        fs::write(
            self.dir(&e.id).join("entry.json"),
            serde_json::to_vec_pretty(e).expect("entry serialises"),
        )?;
        self.save()
    }

    /// Import a file. Files already in the library (same SHA-256) are not
    /// imported again: the existing entry comes back with `duplicate`.
    pub fn import(
        &mut self,
        path: &Path,
        opts: &ImportOptions,
        meta: ImportMeta,
    ) -> Result<ImportOutcome, AssetError> {
        let bytes = fs::read(path)?;
        let sha = sha256_hex(&bytes);
        if let Some(e) = self.index.assets.iter().find(|a| a.sha256 == sha) {
            return Ok(ImportOutcome {
                entry: e.clone(),
                duplicate: true,
            });
        }
        let mut opts = opts.clone();
        if let Some(u) = meta.units {
            opts.units = u;
        }
        let imported = import_file(path, &opts)?;
        let id = uuid::Uuid::new_v4().to_string();
        let dir = self.dir(&id);
        let result = (|| -> Result<AssetEntry, AssetError> {
            store::write_dir(&imported.model, &dir)?;
            fs::write(
                dir.join("thumbnail.png"),
                thumbnail::render_png(&imported.model, THUMBNAIL_SIZE),
            )?;
            let file_name = path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "model".into());
            fs::create_dir_all(dir.join("source"))?;
            fs::write(dir.join("source").join(&file_name), &bytes)?;
            let stem = path
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            let name = meta
                .name
                .clone()
                .and_then(opt)
                .unwrap_or_else(|| pretty_name(&stem));
            let m = &imported.model;
            Ok(AssetEntry {
                id: id.clone(),
                category: meta
                    .category
                    .clone()
                    .and_then(opt)
                    .unwrap_or_else(|| guess_category(&name).to_string()),
                name,
                tags: Vec::new(),
                favorite: false,
                folder: meta.folder.clone().and_then(opt),
                license: meta.license.unwrap_or_default(),
                license_note: imported.info.license_text.clone(),
                author: meta
                    .author
                    .clone()
                    .and_then(opt)
                    .or_else(|| imported.info.author.clone()),
                source_url: meta.source_url.clone().and_then(opt),
                file_name,
                file_size: bytes.len() as u64,
                sha256: sha.clone(),
                added_unix: now(),
                last_used_unix: None,
                size: m.size,
                native_size: m.size,
                triangles: m.triangle_count() as u32,
                materials: m.materials.len() as u32,
                textures: m.textures.len() as u32,
                import: imported.info.clone(),
                symbol: m
                    .plan
                    .iter()
                    .take(48)
                    .map(|p| {
                        p.hull
                            .iter()
                            .map(|q| [(q[0] * 1e4).round() / 1e4, (q[1] * 1e4).round() / 1e4])
                            .collect()
                    })
                    .collect(),
            })
        })();
        let entry = match result {
            Ok(e) => e,
            Err(e) => {
                let _ = fs::remove_dir_all(&dir);
                return Err(e);
            }
        };
        self.index.assets.push(entry.clone());
        self.save_entry(&entry)?;
        Ok(ImportOutcome {
            entry,
            duplicate: false,
        })
    }

    pub fn update(&mut self, id: &str, p: AssetPatch) -> Result<AssetEntry, AssetError> {
        let e = self
            .index
            .assets
            .iter_mut()
            .find(|a| a.id == id)
            .ok_or_else(|| AssetError::Parse("asset not found in the library".into()))?;
        if let Some(v) = p.name.and_then(opt) {
            e.name = v;
        }
        if let Some(v) = p.category.and_then(opt) {
            e.category = v;
        }
        if let Some(v) = p.tags {
            let mut t: Vec<String> = v
                .into_iter()
                .filter_map(opt)
                .map(|s| s.to_lowercase())
                .collect();
            t.sort();
            t.dedup();
            e.tags = t;
        }
        if let Some(v) = p.favorite {
            e.favorite = v;
        }
        if let Some(v) = p.folder {
            e.folder = opt(v);
        }
        if let Some(v) = p.license {
            e.license = v;
        }
        if let Some(v) = p.license_note {
            e.license_note = opt(v);
        }
        if let Some(v) = p.author {
            e.author = opt(v);
        }
        if let Some(v) = p.source_url {
            e.source_url = opt(v);
        }
        if let Some(u) = p.units.and_then(Units::metres) {
            let k = u / e.import.unit_metres.max(1e-12);
            e.size = e.native_size.map(|s| s * k);
            e.import.units = p.units.unwrap();
            e.import.units_from_file = false;
        }
        if let Some(s) = p.size {
            if s.iter().any(|v| !v.is_finite() || *v <= 0.0 || *v > 1000.0) {
                return Err(AssetError::Parse(
                    "sizes must be between 0 and 1000 m".into(),
                ));
            }
            e.size = s;
        }
        let e = e.clone();
        self.save_entry(&e)?;
        Ok(e)
    }

    /// Mark an asset as just used (for "Recently used").
    pub fn touch(&mut self, id: &str) -> Result<(), AssetError> {
        if let Some(e) = self.index.assets.iter_mut().find(|a| a.id == id) {
            e.last_used_unix = Some(now());
            let e = e.clone();
            self.save_entry(&e)?;
        }
        Ok(())
    }

    pub fn delete(&mut self, id: &str) -> Result<(), AssetError> {
        let before = self.index.assets.len();
        self.index.assets.retain(|a| a.id != id);
        if self.index.assets.len() == before {
            return Err(AssetError::Parse("asset not found in the library".into()));
        }
        let _ = fs::remove_dir_all(self.dir(id));
        self.save()
    }

    pub fn add_folder(&mut self, name: &str) -> Result<(), AssetError> {
        let n = name.trim();
        if n.is_empty() {
            return Err(AssetError::Parse("folder names cannot be empty".into()));
        }
        if !self.folders().iter().any(|f| f == n) {
            self.index.folders.push(n.to_string());
        }
        self.save()
    }

    /// Rename a folder (`to = None` removes it; its assets move to the top).
    pub fn rename_folder(&mut self, from: &str, to: Option<&str>) -> Result<(), AssetError> {
        let to = to.map(str::trim).filter(|t| !t.is_empty());
        self.index.folders.retain(|f| f != from);
        if let Some(t) = to {
            if !self.index.folders.iter().any(|f| f == t) {
                self.index.folders.push(t.to_string());
            }
        }
        let ids: Vec<String> = self
            .index
            .assets
            .iter()
            .filter(|a| a.folder.as_deref() == Some(from))
            .map(|a| a.id.clone())
            .collect();
        for id in ids {
            let e = self.index.assets.iter_mut().find(|a| a.id == id).unwrap();
            e.folder = to.map(str::to_string);
            let e = e.clone();
            fs::write(
                self.dir(&e.id).join("entry.json"),
                serde_json::to_vec_pretty(&e).expect("entry serialises"),
            )?;
        }
        self.save()
    }

    pub fn model(&self, id: &str) -> Result<Model, AssetError> {
        store::read_dir(&self.dir(id))
    }

    pub fn thumbnail(&self, id: &str) -> Result<Vec<u8>, AssetError> {
        Ok(fs::read(self.dir(id).join("thumbnail.png"))?)
    }

    /// The original file as imported.
    pub fn source_file(&self, id: &str) -> Option<PathBuf> {
        let e = self.entry(id)?;
        Some(self.dir(id).join("source").join(&e.file_name)).filter(|p| p.is_file())
    }
}
