//! glTF 2.0 importer (`.gltf` with external or embedded buffers, `.glb`).
//! Reads triangle primitives of the default scene with node transforms,
//! base colour factors and base colour textures. Compressed geometry
//! extensions (Draco, meshopt) are rejected with a clear message.
use base64::Engine as _;
use glam::{DMat4, DVec3};

use crate::files::Files;
use crate::model::{transform_normal, ModelMaterial, ModelTexture, RawModel, RawVertex};
use crate::AssetError;

#[derive(Debug, Clone, Default)]
pub struct GltfInfo {
    pub generator: Option<String>,
    pub copyright: Option<String>,
}

fn data_uri(uri: &str) -> Option<Vec<u8>> {
    let rest = uri.strip_prefix("data:")?;
    let (meta, data) = rest.split_once(',')?;
    if meta.ends_with(";base64") {
        base64::engine::general_purpose::STANDARD
            .decode(data.trim())
            .ok()
    } else {
        Some(data.as_bytes().to_vec())
    }
}

fn linear_to_srgb(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

pub fn import(bytes: &[u8], files: &Files) -> Result<(RawModel, GltfInfo), AssetError> {
    let g = gltf::Gltf::from_slice(bytes).map_err(|e| match e {
        gltf::Error::Validation(v) if v.iter().any(|(_, err)| matches!(err, gltf::json::validation::Error::Unsupported)) => AssetError::Parse(
            "this glTF uses an extension that is not supported (e.g. Draco or meshopt compression). Re-export it without mesh compression.".into(),
        ),
        other => AssetError::Parse(format!("invalid glTF ({other})")),
    })?;
    let info = GltfInfo {
        generator: g.document.as_json().asset.generator.clone(),
        copyright: g.document.as_json().asset.copyright.clone(),
    };
    let mut raw = RawModel::default();
    if let Some(ext) = g.document.extensions_required().next() {
        return Err(AssetError::Parse(format!("this glTF requires the extension {ext}, which is not supported. Re-export it without that extension.")));
    }
    // Buffers.
    let mut buffers: Vec<Vec<u8>> = Vec::new();
    for b in g.document.buffers() {
        let data = match b.source() {
            gltf::buffer::Source::Bin => g
                .blob
                .clone()
                .ok_or_else(|| AssetError::Parse("GLB binary chunk is missing".into()))?,
            gltf::buffer::Source::Uri(uri) => data_uri(uri)
                .or_else(|| files.read(uri))
                .ok_or_else(|| AssetError::Parse(format!("buffer file not found: {uri}")))?,
        };
        if data.len() < b.length() {
            return Err(AssetError::Parse(
                "a glTF buffer is shorter than declared".into(),
            ));
        }
        buffers.push(data);
    }
    // Images (lazily, by index).
    let mut image_tex: Vec<Option<Option<u32>>> = vec![None; g.document.images().len()];
    let mut load_image = |raw: &mut RawModel, img: gltf::Image| -> Option<u32> {
        if let Some(t) = image_tex[img.index()] {
            return t;
        }
        let (bytes, label) = match img.source() {
            gltf::image::Source::View { view, .. } => {
                let buf = &buffers[view.buffer().index()];
                let s = view.offset();
                (
                    buf.get(s..s + view.length()).map(<[u8]>::to_vec),
                    img.name().unwrap_or("texture").to_string(),
                )
            }
            gltf::image::Source::Uri { uri, .. } => (
                data_uri(uri).or_else(|| files.read(uri)),
                crate::files::clean_reference(uri)
                    .rsplit('/')
                    .next()
                    .unwrap_or("texture")
                    .to_string(),
            ),
        };
        let t = match bytes {
            Some(b) => {
                raw.textures.push(ModelTexture {
                    file: label,
                    bytes: b,
                });
                Some((raw.textures.len() - 1) as u32)
            }
            None => {
                raw.warn(format!("Texture not found: {label}"));
                None
            }
        };
        image_tex[img.index()] = Some(t);
        t
    };
    // Materials.
    let mut mats: Vec<u32> = Vec::new();
    for m in g.document.materials() {
        let pbr = m.pbr_metallic_roughness();
        let f = pbr.base_color_factor();
        let tex = pbr
            .base_color_texture()
            .and_then(|t| load_image(&mut raw, t.texture().source()));
        let opacity = if m.alpha_mode() == gltf::material::AlphaMode::Blend {
            f[3]
        } else {
            1.0
        };
        let mat = ModelMaterial {
            name: m.name().unwrap_or("Material").to_string(),
            color: [
                linear_to_srgb(f[0]),
                linear_to_srgb(f[1]),
                linear_to_srgb(f[2]),
                opacity,
            ],
            texture: tex,
            double_sided: m.double_sided(),
        };
        mats.push(raw.add_material(mat));
    }
    let scene = g
        .document
        .default_scene()
        .or_else(|| g.document.scenes().next())
        .ok_or(AssetError::Empty)?;
    let mut stack: Vec<(gltf::Node, DMat4, usize)> =
        scene.nodes().map(|n| (n, DMat4::IDENTITY, 0)).collect();
    let mut tri_count = 0usize;
    while let Some((node, parent, depth)) = stack.pop() {
        if depth > 64 {
            continue;
        }
        let local =
            DMat4::from_cols_array_2d(&node.transform().matrix().map(|c| c.map(|v| v as f64)));
        let m = parent * local;
        let flip = m.determinant() < 0.0;
        if let Some(mesh) = node.mesh() {
            for prim in mesh.primitives() {
                if prim.mode() != gltf::mesh::Mode::Triangles {
                    raw.warn("Points, lines and triangle strips in glTF primitives are skipped.");
                    continue;
                }
                let reader = prim.reader(|b| buffers.get(b.index()).map(Vec::as_slice));
                let Some(pos) = reader.read_positions() else {
                    continue;
                };
                let pos: Vec<[f32; 3]> = pos.collect();
                let nrm: Option<Vec<[f32; 3]>> = reader.read_normals().map(Iterator::collect);
                let uvs: Option<Vec<[f32; 2]>> =
                    reader.read_tex_coords(0).map(|t| t.into_f32().collect());
                let idx: Vec<u32> = match reader.read_indices() {
                    Some(i) => i.into_u32().collect(),
                    None => (0..pos.len() as u32).collect(),
                };
                let mat = match prim.material().index() {
                    Some(i) => mats[i],
                    None => raw.default_material(),
                };
                tri_count += idx.len() / 3;
                if tri_count > crate::dae::MAX_TRIANGLES {
                    return Err(AssetError::TooLarge(tri_count));
                }
                let vert = |i: u32| -> Option<RawVertex> {
                    let i = i as usize;
                    let p = pos.get(i)?;
                    let n = nrm.as_ref().and_then(|n| n.get(i)).map(|n| {
                        transform_normal(&m, DVec3::new(n[0] as f64, n[1] as f64, n[2] as f64))
                    });
                    // glTF puts the texture origin top-left; flip to v-up.
                    let uv = uvs
                        .as_ref()
                        .and_then(|u| u.get(i))
                        .map(|u| [u[0], 1.0 - u[1]])
                        .unwrap_or([0.0, 0.0]);
                    Some(RawVertex {
                        p: m.transform_point3(DVec3::new(p[0] as f64, p[1] as f64, p[2] as f64)),
                        n,
                        uv,
                    })
                };
                for t in idx.chunks_exact(3) {
                    let (Some(a), Some(b), Some(c)) = (vert(t[0]), vert(t[1]), vert(t[2])) else {
                        raw.warn("Some glTF indices were out of range and skipped.");
                        continue;
                    };
                    raw.push_tri(mat, if flip { [a, c, b] } else { [a, b, c] });
                }
            }
        }
        for c in node.children() {
            stack.push((c, m, depth + 1));
        }
    }
    Ok((raw, info))
}
