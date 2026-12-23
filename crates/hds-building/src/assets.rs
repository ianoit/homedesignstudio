//! Library assets → project: the metadata and materials an imported model
//! brings into a document when it is placed.
use hds_assets::library::{AssetEntry, License};
use hds_assets::Model;
use hds_core::{asset_material_id, Command, LevelId, Material, MaterialCategory, ProjectAsset};
use hds_geometry::{DVec2, DVec3};

pub fn license_label(l: License) -> &'static str {
    match l {
        License::Unknown => "Unknown",
        License::OwnWork => "Own work",
        License::Warehouse3d => "3D Warehouse General Model License",
        License::Cc0 => "CC0 (public domain)",
        License::CcBy => "CC BY",
        License::CcBySa => "CC BY-SA",
        License::RoyaltyFree => "Royalty-free",
        License::Other => "Other",
    }
}

fn hex(c: [f32; 4]) -> String {
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", b(c[0]), b(c[1]), b(c[2]))
}

/// Document materials of a model: `asset:<id>:<n>`, textures referenced as
/// `asset:<id>/<file>` with model UVs (scale 1).
pub fn asset_materials(id: &str, model: &Model) -> Vec<Material> {
    model
        .materials
        .iter()
        .enumerate()
        .map(|(i, m)| Material {
            id: asset_material_id(id, i),
            name: m.name.clone(),
            category: MaterialCategory::Imported,
            color: hex(m.color),
            roughness: 0.75,
            metalness: 0.0,
            opacity: m.color[3].clamp(0.05, 1.0) as f64,
            texture: m
                .texture
                .and_then(|t| model.textures.get(t as usize))
                .map(|t| format!("asset:{id}/{}", t.file)),
            texture_scale: 1.0,
            texture_rotation: 0.0,
            texture_offset: [0.0, 0.0],
            double_sided: m.double_sided,
        })
        .collect()
}

pub fn project_asset(entry: &AssetEntry, model: &Model) -> ProjectAsset {
    ProjectAsset {
        id: entry.id.clone(),
        name: entry.name.clone(),
        format: entry.import.format.clone(),
        file_name: entry.file_name.clone(),
        sha256: entry.sha256.clone(),
        native_size: model.size,
        license: license_label(entry.license).into(),
        license_note: entry.license_note.clone(),
        author: entry.author.clone(),
        source_url: entry.source_url.clone(),
        triangles: model.triangle_count() as u32,
        materials: (0..model.materials.len())
            .map(|i| asset_material_id(&entry.id, i))
            .collect(),
    }
}

/// The command that places a library asset at its library size.
pub fn place_command(
    entry: &AssetEntry,
    model: &Model,
    level: LevelId,
    position: DVec2,
    rotation: f64,
) -> Command {
    Command::PlaceAsset {
        asset: project_asset(entry, model),
        materials: asset_materials(&entry.id, model),
        level,
        position,
        rotation,
        size: DVec3::new(entry.size[0], entry.size[1], entry.size[2]),
        elevation: 0.0,
    }
}

/// Largest picture accepted as a texture (bytes and pixels per side).
const MAX_TEXTURE_BYTES: usize = 40 << 20;
const MAX_TEXTURE_SIDE: usize = 8192;

/// Turn a PNG or JPEG file into a tiled material: the picture as a project
/// asset (no geometry, one texture) and the command that adds both.
/// `tile` is the width of one repeat in metres.
pub fn image_material(
    file_name: &str,
    bytes: Vec<u8>,
    category: hds_core::MaterialCategory,
    tile: f64,
) -> Result<(String, Model, Command), String> {
    if bytes.len() > MAX_TEXTURE_BYTES {
        return Err("The picture is larger than 40 MB. Save a smaller version first.".into());
    }
    let img = hds_assets::thumbnail::decode_image(&bytes)
        .ok_or("This file is not a PNG or JPEG picture the app can read.")?;
    if img.width.max(img.height) > MAX_TEXTURE_SIDE {
        return Err(format!(
            "The picture is {} × {} pixels. Use one of at most {MAX_TEXTURE_SIDE} pixels per side.",
            img.width, img.height
        ));
    }
    let sha = hds_assets::sha256_hex(&bytes);
    let id = format!("img-{}", &sha[..16]);
    let file = if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        "texture.png"
    } else {
        "texture.jpg"
    };
    let stem = std::path::Path::new(file_name)
        .file_stem()
        .map(|s| {
            s.to_string_lossy()
                .replace(['_', '-'], " ")
                .trim()
                .to_string()
        })
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "My texture".into());
    let asset = ProjectAsset {
        id: id.clone(),
        name: stem.clone(),
        format: "image".into(),
        file_name: file_name.into(),
        sha256: sha,
        native_size: [img.width as f64, img.height as f64, 0.0],
        license: String::new(),
        license_note: None,
        author: None,
        source_url: None,
        triangles: 0,
        materials: vec![],
    };
    let material = Material {
        id: format!("custom-{}", hds_core::FurnitureId::new()),
        name: stem,
        category,
        color: "#ffffff".into(),
        roughness: 0.8,
        metalness: 0.0,
        opacity: 1.0,
        texture: Some(hds_core::image_texture_ref(&id, file)),
        texture_scale: tile,
        texture_rotation: 0.0,
        texture_offset: [0.0, 0.0],
        double_sided: false,
    };
    let model = Model {
        textures: vec![hds_assets::model::ModelTexture {
            file: file.into(),
            bytes,
        }],
        ..Default::default()
    };
    Ok((id, model, Command::AddImageMaterial { asset, material }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use hds_assets::model::{normalize, ModelMaterial, ModelTexture, RawModel, RawVertex, UpAxis};

    #[test]
    fn materials_reference_textures_and_keep_opacity() {
        let mut raw = RawModel::default();
        raw.textures.push(ModelTexture {
            file: "oak.png".into(),
            bytes: vec![0x89, b'P', b'N', b'G'],
        });
        let a = raw.add_material(ModelMaterial {
            name: "Oak".into(),
            color: [1.0, 1.0, 1.0, 1.0],
            texture: Some(0),
            double_sided: true,
        });
        let b = raw.add_material(ModelMaterial {
            name: "Glass".into(),
            color: [0.5, 0.6, 0.7, 0.3],
            texture: None,
            double_sided: false,
        });
        let v = |x: f64, y: f64| RawVertex {
            p: DVec3::new(x, y, 0.0),
            n: None,
            uv: [0.0, 0.0],
        };
        raw.push_tri(a, [v(0.0, 0.0), v(1.0, 0.0), v(0.0, 1.0)]);
        raw.push_tri(b, [v(2.0, 0.0), v(3.0, 0.0), v(2.0, 1.0)]);
        let (model, _) = normalize(raw, UpAxis::Y, 1.0).unwrap();
        let m = asset_materials("abc", &model);
        assert_eq!(m[0].id, "asset:abc:0");
        assert_eq!(m[0].texture.as_deref(), Some("asset:abc/oak.png"));
        assert_eq!(m[1].color, "#8099b3");
        assert!((m[1].opacity - 0.3).abs() < 1e-6);
        assert!(m.iter().all(|m| m.category == MaterialCategory::Imported));
    }
}
