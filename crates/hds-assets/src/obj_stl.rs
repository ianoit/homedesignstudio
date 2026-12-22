//! Wavefront OBJ (+ MTL) and STL (ASCII and binary) importers.
use std::collections::HashMap;
use std::io::BufReader;

use glam::DVec3;

use crate::files::Files;
use crate::model::{ModelMaterial, ModelTexture, RawModel, RawVertex};
use crate::AssetError;

pub fn import_obj(bytes: &[u8], files: &Files) -> Result<RawModel, AssetError> {
    let opts = tobj::LoadOptions {
        triangulate: true,
        single_index: false,
        ignore_points: true,
        ignore_lines: true,
    };
    let missing = std::cell::RefCell::new(Vec::<String>::new());
    let (models, materials) = tobj::load_obj_buf(&mut BufReader::new(bytes), &opts, |p| {
        let name = p.to_string_lossy().to_string();
        match files.read(&name) {
            Some(b) => tobj::load_mtl_buf(&mut BufReader::new(&b[..])),
            None => {
                missing.borrow_mut().push(name);
                Err(tobj::LoadError::OpenFileFailed)
            }
        }
    })
    .map_err(|e| AssetError::Parse(format!("invalid OBJ ({e})")))?;
    let mut raw = RawModel::default();
    for m in missing.into_inner() {
        raw.warn(format!("Material library not found: {m}"));
    }
    let materials = materials.unwrap_or_default();
    let mut tex_cache: HashMap<String, Option<u32>> = HashMap::new();
    let mut mat_index = Vec::with_capacity(materials.len());
    for m in &materials {
        let d = m.diffuse.unwrap_or([0.8, 0.8, 0.8]);
        let mut texture = None;
        if let Some(t) = m
            .diffuse_texture
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
        {
            // `map_Kd -s 1 1 1 file.png`: the file name is the last token.
            let file = t.split_whitespace().last().unwrap_or(t).to_string();
            texture = *tex_cache
                .entry(file.clone())
                .or_insert_with(|| match files.read(&file) {
                    Some(bytes) => {
                        raw.textures.push(ModelTexture {
                            file: file
                                .rsplit(['/', '\\'])
                                .next()
                                .unwrap_or("texture")
                                .to_string(),
                            bytes,
                        });
                        Some((raw.textures.len() - 1) as u32)
                    }
                    None => {
                        raw.warn(format!("Texture not found: {file}"));
                        None
                    }
                });
        }
        let color = if texture.is_some() {
            [1.0, 1.0, 1.0]
        } else {
            d
        };
        mat_index.push(raw.add_material(ModelMaterial {
            name: if m.name.is_empty() {
                "Material".into()
            } else {
                m.name.clone()
            },
            color: [
                color[0],
                color[1],
                color[2],
                m.dissolve.unwrap_or(1.0).clamp(0.05, 1.0),
            ],
            texture,
            double_sided: true,
        }));
    }
    let mut tris = 0usize;
    for model in &models {
        let mesh = &model.mesh;
        let mat = match mesh.material_id.and_then(|i| mat_index.get(i)) {
            Some(&i) => i,
            None => raw.default_material(),
        };
        tris += mesh.indices.len() / 3;
        if tris > crate::dae::MAX_TRIANGLES {
            return Err(AssetError::TooLarge(tris));
        }
        let vert = |k: usize| -> Option<RawVertex> {
            let i = *mesh.indices.get(k)? as usize;
            let p = DVec3::new(
                *mesh.positions.get(i * 3)? as f64,
                *mesh.positions.get(i * 3 + 1)? as f64,
                *mesh.positions.get(i * 3 + 2)? as f64,
            );
            let n = mesh.normal_indices.get(k).and_then(|&ni| {
                let ni = ni as usize;
                Some(DVec3::new(
                    *mesh.normals.get(ni * 3)? as f64,
                    *mesh.normals.get(ni * 3 + 1)? as f64,
                    *mesh.normals.get(ni * 3 + 2)? as f64,
                ))
            });
            let uv = mesh
                .texcoord_indices
                .get(k)
                .and_then(|&ti| {
                    Some([
                        *mesh.texcoords.get(ti as usize * 2)?,
                        *mesh.texcoords.get(ti as usize * 2 + 1)?,
                    ])
                })
                .unwrap_or([0.0, 0.0]);
            Some(RawVertex { p, n, uv })
        };
        for k in (0..mesh.indices.len()).step_by(3) {
            match (vert(k), vert(k + 1), vert(k + 2)) {
                (Some(a), Some(b), Some(c)) => raw.push_tri(mat, [a, b, c]),
                _ => raw.warn("Some OBJ faces referenced missing vertices and were skipped."),
            }
        }
    }
    Ok(raw)
}

/// STL has no materials or units; everything gets one grey material.
pub fn import_stl(bytes: &[u8]) -> Result<RawModel, AssetError> {
    let mut raw = RawModel::default();
    let mat = raw.default_material();
    let binary_len = |n: usize| 84 + n * 50;
    let is_binary = bytes.len() >= 84 && {
        let n = u32::from_le_bytes([bytes[80], bytes[81], bytes[82], bytes[83]]) as usize;
        bytes.len() == binary_len(n)
    };
    if is_binary {
        let n = u32::from_le_bytes([bytes[80], bytes[81], bytes[82], bytes[83]]) as usize;
        if n > crate::dae::MAX_TRIANGLES {
            return Err(AssetError::TooLarge(n));
        }
        let f = |o: usize| {
            f32::from_le_bytes([bytes[o], bytes[o + 1], bytes[o + 2], bytes[o + 3]]) as f64
        };
        for t in 0..n {
            let o = 84 + t * 50;
            let v =
                |k: usize| DVec3::new(f(o + 12 + k * 12), f(o + 16 + k * 12), f(o + 20 + k * 12));
            let vx = |p| RawVertex {
                p,
                n: None,
                uv: [0.0, 0.0],
            };
            raw.push_tri(mat, [vx(v(0)), vx(v(1)), vx(v(2))]);
        }
        return Ok(raw);
    }
    let text =
        std::str::from_utf8(bytes).map_err(|_| AssetError::Parse("not a valid STL file".into()))?;
    if !text.trim_start().starts_with("solid") {
        return Err(AssetError::Parse("not a valid STL file".into()));
    }
    let mut corners = Vec::with_capacity(3);
    for line in text.lines() {
        let mut it = line.split_whitespace();
        match it.next() {
            Some("vertex") => {
                let v: Vec<f64> = it.filter_map(|t| t.parse().ok()).collect();
                if v.len() != 3 {
                    return Err(AssetError::Parse("malformed STL vertex".into()));
                }
                corners.push(RawVertex {
                    p: DVec3::new(v[0], v[1], v[2]),
                    n: None,
                    uv: [0.0, 0.0],
                });
            }
            Some("endloop") => {
                // Fan-triangulate facets with more than three vertices.
                for k in 1..corners.len().saturating_sub(1) {
                    raw.push_tri(mat, [corners[0], corners[k], corners[k + 1]]);
                }
                corners.clear();
            }
            _ => {}
        }
    }
    Ok(raw)
}
