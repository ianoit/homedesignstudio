//! 3D model export of the generated building: glTF 2.0 (binary `.glb` or
//! `.gltf` + `.bin` + images), Wavefront OBJ + MTL, and binary STL.
//!
//! glTF and OBJ are Y-up in metres (the app's own frame). STL is Z-up in
//! millimetres at a chosen model scale (1:100 prints a 10 m house 10 cm
//! long). Built-in procedural textures come as PNGs rendered by the UI (the
//! patterns are drawn there); without them the material colour is used.
//! Texture tiling and rotation are baked into the exported UVs.
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;

use hds_assets::AssetMap;
use hds_building::{ElementKind, SceneElement};
use hds_core::{Document, LevelId, Material};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum ModelFormat {
    Glb,
    Gltf,
    Obj,
    Stl,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase", default)]
pub struct ModelOptions {
    pub format: ModelFormat,
    /// Floors to include (`null`: every visible floor).
    #[ts(type = "string[] | null")]
    pub levels: Option<Vec<LevelId>>,
    pub furniture: bool,
    pub ceilings: bool,
    pub roofs: bool,
    /// STL only: scale denominator (1 = full size, 100 = 1:100).
    pub stl_scale: u32,
}

impl Default for ModelOptions {
    fn default() -> Self {
        ModelOptions {
            format: ModelFormat::Glb,
            levels: None,
            furniture: true,
            ceilings: false,
            roofs: true,
            stl_scale: 100,
        }
    }
}

/// A file to write next to the chosen path (the first one is the main file).
#[derive(Debug, Clone, PartialEq)]
pub struct ExportFile {
    pub name: String,
    pub bytes: Vec<u8>,
}

/// Procedural texture images (PNG) by `"<pattern>|<#rrggbb>"`.
pub type PatternImages = HashMap<String, Vec<u8>>;

#[derive(Debug, Clone, PartialEq)]
pub struct ModelExport {
    pub files: Vec<ExportFile>,
    pub warnings: Vec<String>,
    pub triangles: usize,
}

fn srgb_to_linear(c: f64) -> f64 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn hex_rgb(hex: &str) -> [f64; 3] {
    let c = crate::drawing::Rgb::parse(hex).unwrap_or(crate::drawing::Rgb(204, 204, 204));
    [c.0 as f64 / 255.0, c.1 as f64 / 255.0, c.2 as f64 / 255.0]
}

/// How one element's surface looks in the export.
#[derive(Debug, Clone, PartialEq)]
struct Look {
    name: String,
    color: [f64; 3],
    opacity: f64,
    roughness: f64,
    metalness: f64,
    double_sided: bool,
    emissive: Option<[f64; 3]>,
    texture: Option<Tex>,
}

#[derive(Debug, Clone, PartialEq)]
enum Tex {
    /// Procedural pattern: image key, tile size (m), rotation (degrees).
    Pattern {
        key: String,
        scale: f64,
        rotation: f64,
        offset: [f64; 2],
    },
    /// The user's own picture, tiled like a pattern.
    Image {
        asset: String,
        file: String,
        scale: f64,
        /// Height of the picture over its width.
        aspect: f64,
        rotation: f64,
        offset: [f64; 2],
    },
    /// Image from an imported model: asset id, file.
    Asset { asset: String, file: String },
}

fn look(doc: &Document, el: &SceneElement) -> Look {
    let m: Option<&Material> = doc.materials.get(&el.material);
    let base = m
        .map(|m| m.color.clone())
        .unwrap_or_else(|| "#cccccc".into());
    let glow = el.kind == ElementKind::LampGlow;
    let color = if glow {
        base.clone()
    } else {
        el.color.clone().unwrap_or(base.clone())
    };
    let texture = m.and_then(|m| {
        let t = m.texture.as_deref()?;
        if glow {
            return None;
        }
        if let Some(p) = t.strip_prefix("procedural:") {
            Some(Tex::Pattern {
                key: format!("{p}|{color}"),
                scale: m.texture_scale.max(0.01),
                rotation: m.texture_rotation,
                offset: m.texture_offset,
            })
        } else if let Some(rest) = t.strip_prefix("image:") {
            let (asset, file) = rest.split_once('/')?;
            Some(Tex::Image {
                asset: asset.into(),
                file: file.into(),
                scale: m.texture_scale.max(0.01),
                aspect: doc
                    .assets
                    .get(asset)
                    .map(|a| a.native_size[1] / a.native_size[0])
                    .filter(|a| a.is_finite() && *a > 0.0)
                    .unwrap_or(1.0),
                rotation: m.texture_rotation,
                offset: m.texture_offset,
            })
        } else if let Some(rest) = t.strip_prefix("asset:") {
            let (asset, file) = rest.split_once('/')?;
            Some(Tex::Asset {
                asset: asset.into(),
                file: file.into(),
            })
        } else {
            None
        }
    });
    Look {
        name: m
            .map(|m| m.name.clone())
            .unwrap_or_else(|| el.material.clone()),
        color: hex_rgb(&color),
        opacity: m.map(|m| m.opacity).unwrap_or(1.0),
        roughness: m.map(|m| m.roughness).unwrap_or(0.8),
        metalness: m.map(|m| m.metalness).unwrap_or(0.0),
        double_sided: m.is_some_and(|m| m.double_sided) || el.kind == ElementKind::Glass,
        emissive: if glow {
            el.color.as_deref().map(hex_rgb)
        } else {
            None
        },
        texture,
    }
}

/// UVs as an image lookup with v = 0 at the *bottom* of the image (OBJ and
/// the 3D view); glTF flips v.
fn uvs_for(el: &SceneElement, tex: &Option<Tex>) -> Vec<[f32; 2]> {
    let uv = &el.mesh.uvs;
    (0..uv.len() / 2)
        .map(|i| {
            let (u, v) = (uv[2 * i] as f64, uv[2 * i + 1] as f64);
            match tex {
                Some(
                    Tex::Pattern {
                        scale,
                        rotation,
                        offset: [ox, oy],
                        ..
                    }
                    | Tex::Image {
                        scale,
                        rotation,
                        offset: [ox, oy],
                        ..
                    },
                ) => {
                    // Three.js texture transform: repeat 1/scale, rotation
                    // about 0, then the shift (metres along the texture).
                    let aspect = match tex {
                        Some(Tex::Image { aspect, .. }) => *aspect,
                        _ => 1.0,
                    };
                    let (s, c) = rotation.to_radians().sin_cos();
                    [
                        ((c * u + s * v - ox) / scale) as f32,
                        ((-s * u + c * v - oy) / (scale * aspect)) as f32,
                    ]
                }
                _ => [u as f32, v as f32],
            }
        })
        .collect()
}

/// Elements to export, in a stable order.
fn select<'a>(
    elements: &'a [SceneElement],
    doc: &Document,
    o: &ModelOptions,
) -> Vec<&'a SceneElement> {
    let visible: Vec<LevelId> = match &o.levels {
        Some(l) => l.clone(),
        None => doc
            .levels
            .iter()
            .filter(|l| l.visible)
            .map(|l| l.id)
            .collect(),
    };
    let mut out: Vec<&SceneElement> = elements
        .iter()
        .filter(|e| visible.contains(&e.level))
        .filter(|e| !e.mesh.indices.is_empty())
        .filter(|e| match e.kind {
            ElementKind::Furniture | ElementKind::LampGlow => o.furniture,
            ElementKind::Ceiling => o.ceilings,
            _ => true,
        })
        .filter(|e| o.roofs || !e.key.starts_with("roof:"))
        .filter(|e| o.format != ModelFormat::Stl || e.kind != ElementKind::Glass)
        .collect();
    out.sort_by(|a, b| a.key.cmp(&b.key));
    out
}

fn texture_bytes<'a>(
    tex: &Tex,
    patterns: &'a PatternImages,
    assets: &'a AssetMap,
) -> Option<(&'a [u8], &'static str)> {
    match tex {
        Tex::Pattern { key, .. } => patterns.get(key).map(|b| (b.as_slice(), "image/png")),
        Tex::Asset { asset, file } | Tex::Image { asset, file, .. } => {
            let m = assets.get(asset)?;
            let t = m.textures.iter().find(|t| &t.file == file)?;
            let mime = if t.bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
                "image/png"
            } else {
                "image/jpeg"
            };
            Some((t.bytes.as_slice(), mime))
        }
    }
}

pub fn export_model(
    elements: &[SceneElement],
    doc: &Document,
    assets: &AssetMap,
    patterns: &PatternImages,
    o: &ModelOptions,
    base: &str,
) -> ModelExport {
    let els = select(elements, doc, o);
    let triangles = els.iter().map(|e| e.mesh.indices.len() / 3).sum();
    let mut warnings = Vec::new();
    let mut missing: Vec<String> = Vec::new();
    let looks: Vec<Look> = els
        .iter()
        .map(|e| {
            let mut l = look(doc, e);
            if let Some(t) = &l.texture {
                if o.format != ModelFormat::Stl && texture_bytes(t, patterns, assets).is_none() {
                    let what = match t {
                        Tex::Pattern { key, .. } => key.split('|').next().unwrap_or("").to_string(),
                        Tex::Asset { file, .. } | Tex::Image { file, .. } => file.clone(),
                    };
                    if !missing.contains(&what) {
                        missing.push(what);
                    }
                    // Fall back to the plain colour.
                    l.texture = None;
                }
            }
            l
        })
        .collect();
    if !missing.is_empty() {
        warnings.push(format!(
            "Exported without these textures (plain colours instead): {}.",
            missing.join(", ")
        ));
    }
    let files = match o.format {
        ModelFormat::Glb | ModelFormat::Gltf => gltf(
            &els,
            &looks,
            doc,
            patterns,
            assets,
            o.format == ModelFormat::Glb,
            base,
        ),
        ModelFormat::Obj => obj(&els, &looks, doc, patterns, assets, base),
        ModelFormat::Stl => vec![ExportFile {
            name: format!("{base}.stl"),
            bytes: stl(&els, doc, o.stl_scale),
        }],
    };
    ModelExport {
        files,
        warnings,
        triangles,
    }
}

/// File name of a texture image: derived from what it shows, so exports of
/// different formats into one folder never overwrite each other's images.
fn texture_file(base: &str, key: &str, ext: &str) -> String {
    let stem = key.rsplit_once('.').map(|(s, _)| s).unwrap_or(key);
    let clean: String = stem
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    format!("{base}_{}.{ext}", clean.trim_matches('_'))
}

struct Bin {
    data: Vec<u8>,
    views: Vec<Value>,
}

impl Bin {
    fn push(&mut self, bytes: &[u8], target: Option<u32>) -> usize {
        while !self.data.len().is_multiple_of(4) {
            self.data.push(0);
        }
        let offset = self.data.len();
        self.data.extend_from_slice(bytes);
        let mut v = json!({"buffer": 0, "byteOffset": offset, "byteLength": bytes.len()});
        if let Some(t) = target {
            v["target"] = json!(t);
        }
        self.views.push(v);
        self.views.len() - 1
    }
}

fn f32_bytes(v: impl IntoIterator<Item = f32>) -> Vec<u8> {
    v.into_iter().flat_map(|x| x.to_le_bytes()).collect()
}

#[allow(clippy::too_many_arguments)]
fn gltf(
    els: &[&SceneElement],
    looks: &[Look],
    doc: &Document,
    patterns: &PatternImages,
    assets: &AssetMap,
    binary: bool,
    base: &str,
) -> Vec<ExportFile> {
    let mut bin = Bin {
        data: Vec::new(),
        views: Vec::new(),
    };
    let mut accessors: Vec<Value> = Vec::new();
    let mut meshes: Vec<Value> = Vec::new();
    let mut materials: Vec<Value> = Vec::new();
    let mut material_index: Vec<(Look, usize)> = Vec::new();
    let mut images: Vec<Value> = Vec::new();
    let mut textures: Vec<Value> = Vec::new();
    let mut texture_index: HashMap<String, usize> = HashMap::new();
    let mut extra_files: Vec<ExportFile> = Vec::new();
    let mut nodes: Vec<Value> = Vec::new();
    let mut by_level: BTreeMap<usize, Vec<usize>> = BTreeMap::new();

    for (el, lk) in els.iter().zip(looks) {
        // Material (shared between identical looks).
        let mi = match material_index.iter().find(|(l, _)| l == lk) {
            Some((_, i)) => *i,
            None => {
                let mut pbr = json!({
                    "baseColorFactor": [srgb_to_linear(lk.color[0]), srgb_to_linear(lk.color[1]), srgb_to_linear(lk.color[2]), lk.opacity],
                    "metallicFactor": lk.metalness,
                    "roughnessFactor": lk.roughness,
                });
                if let Some(t) = &lk.texture {
                    let key = match t {
                        Tex::Pattern { key, .. } => key.clone(),
                        Tex::Asset { asset, file } | Tex::Image { asset, file, .. } => {
                            format!("{asset}/{file}")
                        }
                    };
                    let ti = match texture_index.get(&key) {
                        Some(i) => *i,
                        None => {
                            let (bytes, mime) =
                                texture_bytes(t, patterns, assets).expect("checked before");
                            let ext = if mime == "image/png" { "png" } else { "jpg" };
                            let img = if binary {
                                let view = bin.push(bytes, None);
                                json!({"bufferView": view, "mimeType": mime})
                            } else {
                                let name = texture_file(base, &key, ext);
                                extra_files.push(ExportFile {
                                    name: name.clone(),
                                    bytes: bytes.to_vec(),
                                });
                                json!({"uri": name})
                            };
                            images.push(img);
                            textures.push(json!({"source": images.len() - 1, "sampler": 0}));
                            texture_index.insert(key, textures.len() - 1);
                            textures.len() - 1
                        }
                    };
                    pbr["baseColorTexture"] = json!({"index": ti});
                    if matches!(t, Tex::Pattern { .. }) {
                        // The pattern image carries the colour.
                        pbr["baseColorFactor"] = json!([1.0, 1.0, 1.0, lk.opacity]);
                    }
                }
                let mut m = json!({"name": lk.name, "pbrMetallicRoughness": pbr, "doubleSided": lk.double_sided});
                if lk.opacity < 0.999 {
                    m["alphaMode"] = json!("BLEND");
                } else if let Some(Tex::Asset { file, .. }) = &lk.texture {
                    if file.to_lowercase().ends_with(".png") {
                        m["alphaMode"] = json!("MASK");
                    }
                }
                if let Some(e) = lk.emissive {
                    m["emissiveFactor"] = json!([
                        srgb_to_linear(e[0]),
                        srgb_to_linear(e[1]),
                        srgb_to_linear(e[2])
                    ]);
                }
                materials.push(m);
                material_index.push((lk.clone(), materials.len() - 1));
                materials.len() - 1
            }
        };
        // Geometry.
        let pos = &el.mesh.positions;
        let mut lo = [f32::INFINITY; 3];
        let mut hi = [f32::NEG_INFINITY; 3];
        for p in pos.chunks(3) {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        let count = pos.len() / 3;
        let pv = bin.push(&f32_bytes(pos.iter().copied()), Some(34962));
        accessors.push(json!({"bufferView": pv, "componentType": 5126, "count": count, "type": "VEC3", "min": lo, "max": hi}));
        let pa = accessors.len() - 1;
        let nv = bin.push(&f32_bytes(el.mesh.normals.iter().copied()), Some(34962));
        accessors
            .push(json!({"bufferView": nv, "componentType": 5126, "count": count, "type": "VEC3"}));
        let na = accessors.len() - 1;
        let uv: Vec<f32> = uvs_for(el, &lk.texture)
            .into_iter()
            .flat_map(|[u, v]| [u, 1.0 - v])
            .collect();
        let uvv = bin.push(&f32_bytes(uv), Some(34962));
        accessors.push(
            json!({"bufferView": uvv, "componentType": 5126, "count": count, "type": "VEC2"}),
        );
        let ua = accessors.len() - 1;
        let iv = bin.push(
            &el.mesh
                .indices
                .iter()
                .flat_map(|i| i.to_le_bytes())
                .collect::<Vec<u8>>(),
            Some(34963),
        );
        accessors.push(json!({"bufferView": iv, "componentType": 5125, "count": el.mesh.indices.len(), "type": "SCALAR"}));
        let ia = accessors.len() - 1;
        meshes.push(json!({
            "name": el.key,
            "primitives": [{"attributes": {"POSITION": pa, "NORMAL": na, "TEXCOORD_0": ua}, "indices": ia, "material": mi}]
        }));
        nodes.push(json!({"name": el.key, "mesh": meshes.len() - 1}));
        let li = doc
            .levels
            .iter()
            .position(|l| l.id == el.level)
            .unwrap_or(0);
        by_level.entry(li).or_default().push(nodes.len() - 1);
    }
    // One node per floor, under one root.
    let mut level_nodes = Vec::new();
    for (li, children) in by_level {
        let name = doc
            .levels
            .get(li)
            .map(|l| l.name.clone())
            .unwrap_or_else(|| "Floor".into());
        nodes.push(json!({"name": name, "children": children}));
        level_nodes.push(nodes.len() - 1);
    }
    nodes.push(json!({"name": doc.meta.name, "children": level_nodes}));
    let root = nodes.len() - 1;
    while !bin.data.len().is_multiple_of(4) {
        bin.data.push(0);
    }
    let mut gl = json!({
        "asset": {"version": "2.0", "generator": "Home Design Studio"},
        "scene": 0,
        "scenes": [{"name": doc.meta.name, "nodes": [root]}],
        "nodes": nodes,
        "meshes": meshes,
        "materials": materials,
        "accessors": accessors,
        "bufferViews": bin.views,
        "buffers": [{"byteLength": bin.data.len()}],
    });
    if !textures.is_empty() {
        gl["images"] = json!(images);
        gl["textures"] = json!(textures);
        gl["samplers"] =
            json!([{"magFilter": 9729, "minFilter": 9987, "wrapS": 10497, "wrapT": 10497}]);
    }
    if binary {
        let mut js = serde_json::to_vec(&gl).expect("json");
        while !js.len().is_multiple_of(4) {
            js.push(b' ');
        }
        let total = 12 + 8 + js.len() + 8 + bin.data.len();
        let mut out = Vec::with_capacity(total);
        out.extend_from_slice(b"glTF");
        out.extend_from_slice(&2u32.to_le_bytes());
        out.extend_from_slice(&(total as u32).to_le_bytes());
        out.extend_from_slice(&(js.len() as u32).to_le_bytes());
        out.extend_from_slice(b"JSON");
        out.extend_from_slice(&js);
        out.extend_from_slice(&(bin.data.len() as u32).to_le_bytes());
        out.extend_from_slice(b"BIN\0");
        out.extend_from_slice(&bin.data);
        vec![ExportFile {
            name: format!("{base}.glb"),
            bytes: out,
        }]
    } else {
        let bin_name = format!("{base}.bin");
        gl["buffers"][0]["uri"] = json!(bin_name);
        let mut files = vec![
            ExportFile {
                name: format!("{base}.gltf"),
                bytes: serde_json::to_vec_pretty(&gl).expect("json"),
            },
            ExportFile {
                name: bin_name,
                bytes: bin.data,
            },
        ];
        files.extend(extra_files);
        files
    }
}

fn obj(
    els: &[&SceneElement],
    looks: &[Look],
    doc: &Document,
    patterns: &PatternImages,
    assets: &AssetMap,
    base: &str,
) -> Vec<ExportFile> {
    let mut o = String::new();
    let mut mtl = String::new();
    let mut files = Vec::new();
    let mut mat_names: Vec<(Look, String)> = Vec::new();
    let mut tex_files: HashMap<String, String> = HashMap::new();
    let _ = writeln!(
        o,
        "# {} - exported by Home Design Studio\n# Units: metres, Y up\nmtllib {base}.mtl",
        doc.meta.name
    );
    let (mut vi, mut ti) = (1usize, 1usize);
    for (el, lk) in els.iter().zip(looks) {
        let name = match mat_names.iter().find(|(l, _)| l == lk) {
            Some((_, n)) => n.clone(),
            None => {
                let n = format!(
                    "m{}_{}",
                    mat_names.len() + 1,
                    lk.name
                        .chars()
                        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                        .collect::<String>()
                );
                let lin = |c: f64| srgb_to_linear(c);
                let _ = writeln!(mtl, "newmtl {n}");
                if lk
                    .texture
                    .as_ref()
                    .is_some_and(|t| matches!(t, Tex::Pattern { .. }))
                {
                    let _ = writeln!(mtl, "Kd 1 1 1");
                } else {
                    let _ = writeln!(
                        mtl,
                        "Kd {:.4} {:.4} {:.4}",
                        lin(lk.color[0]),
                        lin(lk.color[1]),
                        lin(lk.color[2])
                    );
                }
                let _ = writeln!(
                    mtl,
                    "Ka 0 0 0\nKs {0:.3} {0:.3} {0:.3}\nNs {1:.1}\nd {2:.3}\nillum 2",
                    0.04 + lk.metalness * 0.5,
                    (1.0 - lk.roughness).powi(2) * 900.0 + 4.0,
                    lk.opacity
                );
                if let Some(e) = lk.emissive {
                    let _ = writeln!(mtl, "Ke {:.4} {:.4} {:.4}", lin(e[0]), lin(e[1]), lin(e[2]));
                }
                if let Some(t) = &lk.texture {
                    let key = match t {
                        Tex::Pattern { key, .. } => key.clone(),
                        Tex::Asset { asset, file } | Tex::Image { asset, file, .. } => {
                            format!("{asset}/{file}")
                        }
                    };
                    let file = tex_files.entry(key.clone()).or_insert_with(|| {
                        let (bytes, mime) =
                            texture_bytes(t, patterns, assets).expect("checked before");
                        let f = texture_file(
                            base,
                            &key,
                            if mime == "image/png" { "png" } else { "jpg" },
                        );
                        files.push(ExportFile {
                            name: f.clone(),
                            bytes: bytes.to_vec(),
                        });
                        f
                    });
                    let _ = writeln!(mtl, "map_Kd {file}");
                }
                mtl.push('\n');
                mat_names.push((lk.clone(), n.clone()));
                n
            }
        };
        let _ = writeln!(o, "o {}\nusemtl {name}", el.key.replace(':', "_"));
        for p in el.mesh.positions.chunks(3) {
            let _ = writeln!(o, "v {:.5} {:.5} {:.5}", p[0], p[1], p[2]);
        }
        let uvs = uvs_for(el, &lk.texture);
        for [u, v] in &uvs {
            let _ = writeln!(o, "vt {u:.5} {v:.5}");
        }
        for n in el.mesh.normals.chunks(3) {
            let _ = writeln!(o, "vn {:.4} {:.4} {:.4}", n[0], n[1], n[2]);
        }
        for t in el.mesh.indices.chunks(3) {
            let f = |i: u32| {
                let (a, b) = (vi + i as usize, ti + i as usize);
                format!("{a}/{b}/{a}")
            };
            let _ = writeln!(o, "f {} {} {}", f(t[0]), f(t[1]), f(t[2]));
        }
        vi += el.mesh.positions.len() / 3;
        ti += uvs.len();
    }
    let mut out = vec![
        ExportFile {
            name: format!("{base}.obj"),
            bytes: o.into_bytes(),
        },
        ExportFile {
            name: format!("{base}.mtl"),
            bytes: mtl.into_bytes(),
        },
    ];
    out.extend(files);
    out
}

fn stl(els: &[&SceneElement], doc: &Document, scale: u32) -> Vec<u8> {
    let k = 1000.0 / scale.max(1) as f32;
    // Y-up metres → Z-up millimetres: (x, y, z) → (x, −z, y).
    let map = |p: &[f32]| [p[0] * k, -p[2] * k, p[1] * k];
    let tris: usize = els.iter().map(|e| e.mesh.indices.len() / 3).sum();
    let mut out = Vec::with_capacity(84 + tris * 50);
    let mut header = format!(
        "{} - Home Design Studio, mm, 1:{}",
        doc.meta.name,
        scale.max(1)
    )
    .into_bytes();
    header.resize(80, b' ');
    out.extend_from_slice(&header);
    out.extend_from_slice(&(tris as u32).to_le_bytes());
    for e in els {
        let p = &e.mesh.positions;
        for t in e.mesh.indices.chunks(3) {
            let v: Vec<[f32; 3]> = t
                .iter()
                .map(|&i| map(&p[i as usize * 3..i as usize * 3 + 3]))
                .collect();
            let a = glam::Vec3::from(v[0]);
            let n = (glam::Vec3::from(v[1]) - a)
                .cross(glam::Vec3::from(v[2]) - a)
                .normalize_or_zero();
            for x in [n.to_array(), v[0], v[1], v[2]] {
                for c in x {
                    out.extend_from_slice(&c.to_le_bytes());
                }
            }
            out.extend_from_slice(&[0, 0]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn texture_files_are_named_after_their_content() {
        assert_eq!(
            super::texture_file("house", "brick|#a0522d", "png"),
            "house_brick__a0522d.png"
        );
        assert_eq!(
            super::texture_file("house", "1f2e/Wood Grain.jpg", "jpg"),
            "house_1f2e_Wood_Grain.jpg"
        );
    }
}
