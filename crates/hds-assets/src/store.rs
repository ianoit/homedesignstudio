//! On-disk form of a normalised model, shared by the library folder and
//! the `.hds` package (`assets/<id>/…`):
//!
//! - `model.json` — sizes, materials, texture file names, plan pieces.
//! - `model.bin`  — little-endian mesh arrays, part after part.
//! - `textures/<file>` — image bytes as imported.
use serde::{Deserialize, Serialize};

use crate::model::{Model, ModelMaterial, ModelPart, ModelTexture, PlanPart};
use crate::AssetError;

const MAGIC: &[u8; 4] = b"HDSM";
const VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Header {
    version: u32,
    size: [f64; 3],
    materials: Vec<ModelMaterial>,
    textures: Vec<ModelTexture>,
    plan: Vec<PlanPart>,
    /// (material, vertex count, index count) per part.
    parts: Vec<(u32, u32, u32)>,
}

/// Files of a model as `(relative path, bytes)`.
pub fn encode(model: &Model) -> Vec<(String, Vec<u8>)> {
    let header = Header {
        version: VERSION,
        size: model.size,
        materials: model.materials.clone(),
        textures: model.textures.clone(),
        plan: model.plan.clone(),
        parts: model
            .parts
            .iter()
            .map(|p| {
                (
                    p.material,
                    p.mesh.vertex_count() as u32,
                    p.mesh.indices.len() as u32,
                )
            })
            .collect(),
    };
    let mut bin = Vec::with_capacity(8 + model.vertex_count() * 32 + model.triangle_count() * 12);
    bin.extend_from_slice(MAGIC);
    bin.extend_from_slice(&VERSION.to_le_bytes());
    for p in &model.parts {
        for v in p
            .mesh
            .positions
            .iter()
            .chain(&p.mesh.normals)
            .chain(&p.mesh.uvs)
        {
            bin.extend_from_slice(&v.to_le_bytes());
        }
        for i in &p.mesh.indices {
            bin.extend_from_slice(&i.to_le_bytes());
        }
    }
    let mut out = vec![
        (
            "model.json".to_string(),
            serde_json::to_vec(&header).expect("model header serialises"),
        ),
        ("model.bin".to_string(), bin),
    ];
    for t in &model.textures {
        out.push((format!("textures/{}", t.file), t.bytes.clone()));
    }
    out
}

/// Read a model back; `read` returns a file by relative path.
pub fn decode(read: impl Fn(&str) -> Option<Vec<u8>>) -> Result<Model, AssetError> {
    let bad = |m: &str| AssetError::Parse(format!("stored model is damaged ({m})"));
    let header: Header =
        serde_json::from_slice(&read("model.json").ok_or_else(|| bad("model.json missing"))?)
            .map_err(|e| bad(&e.to_string()))?;
    if header.version > VERSION {
        return Err(bad("made by a newer version"));
    }
    let bin = read("model.bin").ok_or_else(|| bad("model.bin missing"))?;
    if bin.len() < 8 || &bin[0..4] != MAGIC {
        return Err(bad("model.bin header"));
    }
    let mut at = 8usize;
    let mut words = |n: usize| -> Result<Vec<[u8; 4]>, AssetError> {
        let end = at + n * 4;
        let s = bin.get(at..end).ok_or_else(|| bad("model.bin truncated"))?;
        at = end;
        Ok(s.chunks_exact(4)
            .map(|c| [c[0], c[1], c[2], c[3]])
            .collect())
    };
    let mut parts = Vec::with_capacity(header.parts.len());
    for &(material, nv, ni) in &header.parts {
        let (nv, ni) = (nv as usize, ni as usize);
        let positions = words(nv * 3)?.into_iter().map(f32::from_le_bytes).collect();
        let normals = words(nv * 3)?.into_iter().map(f32::from_le_bytes).collect();
        let uvs = words(nv * 2)?.into_iter().map(f32::from_le_bytes).collect();
        let indices: Vec<u32> = words(ni)?.into_iter().map(u32::from_le_bytes).collect();
        if indices.iter().any(|&i| i as usize >= nv)
            || material as usize >= header.materials.len().max(1)
        {
            return Err(bad("index out of range"));
        }
        parts.push(ModelPart {
            material,
            mesh: hds_geometry::mesh::Mesh {
                positions,
                normals,
                uvs,
                indices,
            },
        });
    }
    let mut textures = header.textures;
    for t in &mut textures {
        t.bytes = read(&format!("textures/{}", t.file)).unwrap_or_default();
    }
    Ok(Model {
        parts,
        materials: header.materials,
        textures,
        size: header.size,
        plan: header.plan,
    })
}

/// Write a model into a folder.
pub fn write_dir(model: &Model, dir: &std::path::Path) -> Result<(), AssetError> {
    for (rel, bytes) in encode(model) {
        let p = dir.join(&rel);
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(p, bytes)?;
    }
    Ok(())
}

pub fn read_dir(dir: &std::path::Path) -> Result<Model, AssetError> {
    decode(|rel| std::fs::read(dir.join(rel)).ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{normalize, RawModel, RawVertex, UpAxis};
    use glam::DVec3;

    #[test]
    fn round_trip() {
        let mut raw = RawModel::default();
        raw.textures.push(ModelTexture {
            file: "wood.png".into(),
            bytes: vec![0x89, b'P', b'N', b'G', 1, 2, 3],
        });
        let m = raw.add_material(ModelMaterial {
            name: "Wood".into(),
            color: [1.0; 4],
            texture: Some(0),
            double_sided: true,
        });
        let v = |x, y, z| RawVertex {
            p: DVec3::new(x, y, z),
            n: None,
            uv: [x as f32, z as f32],
        };
        raw.push_tri(m, [v(0.0, 0.0, 0.0), v(0.0, 0.0, 1.0), v(1.0, 0.0, 0.0)]);
        let (model, _) = normalize(raw, UpAxis::Y, 1.0).unwrap();
        let files: std::collections::HashMap<String, Vec<u8>> =
            encode(&model).into_iter().collect();
        assert!(files.contains_key("textures/wood.png"));
        let back = decode(|p| files.get(p).cloned()).unwrap();
        assert_eq!(back, model);
        // Damage is reported, not a panic.
        let mut broken = files.clone();
        broken.get_mut("model.bin").unwrap().truncate(20);
        assert!(decode(|p| broken.get(p).cloned()).is_err());
    }
}
