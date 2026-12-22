//! The normalised model every importer produces.
//!
//! Frame: Y-up, metres, front facing +Z (the plan's +y, down the screen),
//! origin at the centre of the bottom of the bounding box. One mesh part per
//! material. Texture coordinates use the OpenGL convention (v up).
use std::collections::HashMap;

use glam::{DMat4, DVec2, DVec3};
use hds_geometry::mesh::Mesh;
use hds_geometry::solids::convex_hull;
use serde::{Deserialize, Serialize};

use crate::AssetError;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelMaterial {
    pub name: String,
    /// sRGB colour and alpha, 0..1.
    pub color: [f32; 4],
    /// Index into [`Model::textures`].
    pub texture: Option<u32>,
    pub double_sided: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelTexture {
    /// File name inside the asset's `textures/` folder.
    pub file: String,
    #[serde(skip)]
    pub bytes: Vec<u8>,
}

/// One material group.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelPart {
    pub material: u32,
    pub mesh: Mesh,
}

/// A convex piece of the plan footprint: hull in plan coordinates (x, z of
/// the model) with its height range.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanPart {
    pub hull: Vec<[f64; 2]>,
    pub z0: f64,
    pub z1: f64,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Model {
    pub parts: Vec<ModelPart>,
    pub materials: Vec<ModelMaterial>,
    pub textures: Vec<ModelTexture>,
    /// Width (x), depth (z), height (y) in metres.
    pub size: [f64; 3],
    /// Plan footprint pieces (connected parts of the model).
    pub plan: Vec<PlanPart>,
}

impl Model {
    pub fn triangle_count(&self) -> usize {
        self.parts.iter().map(|p| p.mesh.triangle_count()).sum()
    }
    pub fn vertex_count(&self) -> usize {
        self.parts.iter().map(|p| p.mesh.vertex_count()).sum()
    }
}

/// Which source axis points up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpAxis {
    Y,
    /// Z-up files (SketchUp, CAD, 3D printing). Front faces −Y.
    Z,
}

/// A vertex in source coordinates (node transforms already applied).
#[derive(Debug, Clone, Copy)]
pub struct RawVertex {
    pub p: DVec3,
    pub n: Option<DVec3>,
    pub uv: [f32; 2],
}

/// What importers build: triangles per material, in source units and axes.
#[derive(Debug, Default)]
pub struct RawModel {
    pub materials: Vec<ModelMaterial>,
    pub textures: Vec<ModelTexture>,
    /// Triangle corners per material index.
    pub tris: HashMap<u32, Vec<RawVertex>>,
    pub warnings: Vec<String>,
}

impl RawModel {
    pub fn push_tri(&mut self, material: u32, v: [RawVertex; 3]) {
        self.tris.entry(material).or_default().extend(v);
    }

    /// Add a material, returning its index.
    pub fn add_material(&mut self, m: ModelMaterial) -> u32 {
        self.materials.push(m);
        (self.materials.len() - 1) as u32
    }

    /// Index of a fallback grey material (created on first use).
    pub fn default_material(&mut self) -> u32 {
        if let Some(i) = self
            .materials
            .iter()
            .position(|m| m.name == DEFAULT_MATERIAL)
        {
            return i as u32;
        }
        self.add_material(ModelMaterial {
            name: DEFAULT_MATERIAL.into(),
            color: [0.8, 0.8, 0.8, 1.0],
            texture: None,
            double_sided: true,
        })
    }

    pub fn warn(&mut self, w: impl Into<String>) {
        let w = w.into();
        if !self.warnings.contains(&w) {
            self.warnings.push(w);
        }
    }
}

pub const DEFAULT_MATERIAL: &str = "Default";

/// Transform a normal by a node matrix (inverse transpose).
pub fn transform_normal(m: &DMat4, n: DVec3) -> DVec3 {
    let nm = glam::DMat3::from_mat4(*m).inverse().transpose();
    (nm * n).normalize_or_zero()
}

/// Largest number of plan pieces kept per model.
const MAX_PLAN_PARTS: usize = 160;

/// Convert to the app frame, centre on the bottom, weld, and derive the plan
/// footprint. `unit` is metres per source unit.
pub fn normalize(raw: RawModel, up: UpAxis, unit: f64) -> Result<(Model, Vec<String>), AssetError> {
    let RawModel {
        materials,
        textures,
        tris,
        mut warnings,
    } = raw;
    let axis = |p: DVec3| match up {
        UpAxis::Y => p,
        UpAxis::Z => DVec3::new(p.x, p.z, -p.y),
    };
    // Convert, drop degenerate triangles, fill missing normals.
    let mut groups: Vec<(u32, Vec<RawVertex>)> = Vec::new();
    let mut min = DVec3::splat(f64::INFINITY);
    let mut max = DVec3::splat(f64::NEG_INFINITY);
    let mut keys: Vec<u32> = tris.keys().copied().collect();
    keys.sort_unstable();
    let mut tris = tris;
    let mut dropped = 0usize;
    for k in keys {
        let src = tris.remove(&k).unwrap_or_default();
        let mut out = Vec::with_capacity(src.len());
        for t in src.chunks_exact(3) {
            let p = [
                axis(t[0].p) * unit,
                axis(t[1].p) * unit,
                axis(t[2].p) * unit,
            ];
            if p.iter().any(|q| !q.is_finite()) {
                dropped += 1;
                continue;
            }
            let face = (p[1] - p[0]).cross(p[2] - p[0]);
            let len = face.length();
            if len < 1e-14 {
                dropped += 1;
                continue;
            }
            let face = face / len;
            for i in 0..3 {
                let n = t[i]
                    .n
                    .map(axis)
                    .filter(|n| n.is_finite() && n.length_squared() > 1e-12)
                    .map(|n| n.normalize())
                    .unwrap_or(face);
                min = min.min(p[i]);
                max = max.max(p[i]);
                out.push(RawVertex {
                    p: p[i],
                    n: Some(n),
                    uv: t[i].uv,
                });
            }
        }
        if !out.is_empty() {
            groups.push((k, out));
        }
    }
    if groups.is_empty() {
        return Err(AssetError::Empty);
    }
    if dropped > 0 {
        warnings.push(format!(
            "Skipped {dropped} degenerate or invalid triangles."
        ));
    }
    let shift = DVec3::new(-(min.x + max.x) * 0.5, -min.y, -(min.z + max.z) * 0.5);
    let size = max - min;

    // Keep only used materials, renumbered.
    let mut remap: HashMap<u32, u32> = HashMap::new();
    let mut used_materials = Vec::new();
    for (k, _) in &groups {
        let m = materials
            .get(*k as usize)
            .cloned()
            .unwrap_or(ModelMaterial {
                name: DEFAULT_MATERIAL.into(),
                color: [0.8, 0.8, 0.8, 1.0],
                texture: None,
                double_sided: true,
            });
        remap.insert(*k, used_materials.len() as u32);
        used_materials.push(m);
    }
    // Keep only used textures, renumbered.
    let mut tex_remap: HashMap<u32, u32> = HashMap::new();
    let mut used_textures: Vec<ModelTexture> = Vec::new();
    for m in &mut used_materials {
        if let Some(t) = m.texture {
            match textures.get(t as usize) {
                Some(tex) if !tex.bytes.is_empty() => {
                    let n = *tex_remap.entry(t).or_insert_with(|| {
                        used_textures.push(tex.clone());
                        (used_textures.len() - 1) as u32
                    });
                    m.texture = Some(n);
                }
                _ => m.texture = None,
            }
        }
    }
    // Unique texture file names.
    let mut seen = std::collections::HashSet::new();
    for (i, t) in used_textures.iter_mut().enumerate() {
        let ext = texture_ext(&t.bytes);
        let stem: String = std::path::Path::new(&t.file)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("texture")
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .take(48)
            .collect();
        let mut name = format!("{stem}.{ext}");
        if !seen.insert(name.to_ascii_lowercase()) {
            name = format!("{stem}-{i}.{ext}");
            seen.insert(name.to_ascii_lowercase());
        }
        t.file = name;
    }

    // Weld and build meshes.
    let mut parts = Vec::with_capacity(groups.len());
    let mut uf = PosUnion::default();
    for (k, verts) in &groups {
        let mut mesh = Mesh::default();
        let mut index: HashMap<[u32; 8], u32> = HashMap::with_capacity(verts.len());
        for v in verts {
            let p = v.p + shift;
            let n = v.n.unwrap_or(DVec3::Y);
            let key = [
                (p.x as f32).to_bits(),
                (p.y as f32).to_bits(),
                (p.z as f32).to_bits(),
                (n.x as f32).to_bits(),
                (n.y as f32).to_bits(),
                (n.z as f32).to_bits(),
                v.uv[0].to_bits(),
                v.uv[1].to_bits(),
            ];
            let i = *index.entry(key).or_insert_with(|| {
                mesh.positions.extend([p.x as f32, p.y as f32, p.z as f32]);
                mesh.normals.extend([n.x as f32, n.y as f32, n.z as f32]);
                mesh.uvs.extend(v.uv);
                (mesh.positions.len() / 3 - 1) as u32
            });
            mesh.indices.push(i);
        }
        for t in mesh.indices.chunks_exact(3) {
            let ids: Vec<usize> = t
                .iter()
                .map(|&i| uf.id(&mesh.positions, i as usize))
                .collect();
            uf.union(ids[0], ids[1]);
            uf.union(ids[0], ids[2]);
        }
        parts.push(ModelPart {
            material: remap[k],
            mesh,
        });
    }
    let plan = plan_parts(&mut uf);
    if !warnings.is_empty() {
        warnings.sort();
        warnings.dedup();
    }
    let model = Model {
        parts,
        materials: used_materials,
        textures: used_textures,
        size: [size.x, size.z, size.y],
        plan,
    };
    Ok((model, warnings))
}

/// File extension for texture bytes (by magic number).
pub fn texture_ext(bytes: &[u8]) -> &'static str {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        "png"
    } else if bytes.starts_with(&[0xFF, 0xD8]) {
        "jpg"
    } else if bytes.len() > 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        "webp"
    } else if bytes.starts_with(b"BM") {
        "bmp"
    } else if bytes.starts_with(b"GIF8") {
        "gif"
    } else {
        "bin"
    }
}

/// Union-find over welded vertex positions (1/10 mm grid) to find the
/// connected pieces of a model.
#[derive(Default)]
struct PosUnion {
    ids: HashMap<[i64; 3], usize>,
    parent: Vec<usize>,
    pts: Vec<DVec3>,
}

impl PosUnion {
    fn id(&mut self, pos: &[f32], i: usize) -> usize {
        let p = DVec3::new(
            pos[i * 3] as f64,
            pos[i * 3 + 1] as f64,
            pos[i * 3 + 2] as f64,
        );
        let key = [
            (p.x * 1e4).round() as i64,
            (p.y * 1e4).round() as i64,
            (p.z * 1e4).round() as i64,
        ];
        if let Some(&id) = self.ids.get(&key) {
            return id;
        }
        let id = self.parent.len();
        self.parent.push(id);
        self.pts.push(p);
        self.ids.insert(key, id);
        id
    }
    fn find(&mut self, mut a: usize) -> usize {
        while self.parent[a] != a {
            self.parent[a] = self.parent[self.parent[a]];
            a = self.parent[a];
        }
        a
    }
    fn union(&mut self, a: usize, b: usize) {
        let (a, b) = (self.find(a), self.find(b));
        if a != b {
            self.parent[a.max(b)] = a.min(b);
        }
    }
}

fn plan_parts(uf: &mut PosUnion) -> Vec<PlanPart> {
    let mut comps: HashMap<usize, (Vec<DVec2>, f64, f64)> = HashMap::new();
    for i in 0..uf.pts.len() {
        let r = uf.find(i);
        let p = uf.pts[i];
        let e = comps
            .entry(r)
            .or_insert_with(|| (Vec::new(), f64::INFINITY, f64::NEG_INFINITY));
        e.0.push(DVec2::new(p.x, p.z));
        e.1 = e.1.min(p.y);
        e.2 = e.2.max(p.y);
    }
    let mut parts: Vec<(f64, PlanPart)> = comps
        .into_values()
        .filter_map(|(pts, z0, z1)| {
            let hull = footprint_hull(&pts)?;
            let area = hds_geometry::polygon::area(&hull);
            Some((
                area,
                PlanPart {
                    hull: hull.iter().map(|p| [p.x, p.y]).collect(),
                    z0,
                    z1,
                },
            ))
        })
        .collect();
    parts.sort_by(|a, b| b.0.total_cmp(&a.0));
    if parts.len() > MAX_PLAN_PARTS {
        // Fold the smallest pieces into one hull so nothing is lost.
        let rest: Vec<PlanPart> = parts
            .split_off(MAX_PLAN_PARTS - 1)
            .into_iter()
            .map(|p| p.1)
            .collect();
        let pts: Vec<DVec2> = rest
            .iter()
            .flat_map(|p| p.hull.iter().map(|q| DVec2::new(q[0], q[1])))
            .collect();
        if let Some(h) = footprint_hull(&pts) {
            let z0 = rest.iter().map(|p| p.z0).fold(f64::INFINITY, f64::min);
            let z1 = rest.iter().map(|p| p.z1).fold(f64::NEG_INFINITY, f64::max);
            parts.push((
                0.0,
                PlanPart {
                    hull: h.iter().map(|p| [p.x, p.y]).collect(),
                    z0,
                    z1,
                },
            ));
        }
    }
    parts.into_iter().map(|p| p.1).collect()
}

/// Convex hull of plan points; flat pieces (a panel seen edge-on) become a
/// 1 cm wide strip so they still show and collide.
fn footprint_hull(pts: &[DVec2]) -> Option<Vec<DVec2>> {
    if pts.is_empty() {
        return None;
    }
    let hull = convex_hull(pts);
    if hull.len() >= 3 && hds_geometry::polygon::area(&hull) > 1e-6 {
        return Some(hull);
    }
    // Degenerate: widest pair of points, thickened.
    let (mut a, mut b) = (pts[0], pts[0]);
    for &p in pts {
        if (p - a).length_squared() > (b - a).length_squared() {
            b = p;
        }
    }
    for &p in pts {
        if (p - b).length_squared() > (a - b).length_squared() {
            a = p;
        }
    }
    let d = b - a;
    let half = 0.005;
    let (dir, nrm) = if d.length() < 1e-9 {
        (DVec2::X, DVec2::Y)
    } else {
        (d.normalize(), d.normalize().perp())
    };
    let (a, b) = (a - dir * half, b + dir * half);
    Some(vec![
        a - nrm * half,
        b - nrm * half,
        b + nrm * half,
        a + nrm * half,
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(x: f64, y: f64, z: f64) -> RawVertex {
        RawVertex {
            p: DVec3::new(x, y, z),
            n: None,
            uv: [0.0, 0.0],
        }
    }

    #[test]
    fn z_up_inches_become_metres_on_the_floor() {
        let mut raw = RawModel::default();
        let m = raw.default_material();
        // Triangle standing 10 in above a Z-up origin, 20 in tall.
        raw.push_tri(
            m,
            [v(0.0, 0.0, 10.0), v(40.0, 0.0, 10.0), v(0.0, 0.0, 30.0)],
        );
        raw.push_tri(
            m,
            [v(0.0, 0.0, 10.0), v(0.0, 20.0, 10.0), v(40.0, 0.0, 10.0)],
        );
        let (model, _) = normalize(raw, UpAxis::Z, 0.0254).unwrap();
        let s = model.size;
        assert!(
            (s[0] - 1.016).abs() < 1e-9
                && (s[1] - 0.508).abs() < 1e-9
                && (s[2] - 0.508).abs() < 1e-9,
            "{s:?}"
        );
        let b = model.parts[0].mesh.bounds().unwrap();
        assert!(b.0.y.abs() < 1e-6, "bottom on the floor");
        assert!(
            (b.0.x + b.1.x).abs() < 1e-6 && (b.0.z + b.1.z).abs() < 1e-6,
            "centred"
        );
        // Z-up +Y (back) becomes −Z in the app frame: the second triangle's
        // far corner is at the back.
        assert!(b.0.z < -0.25);
    }

    #[test]
    fn welding_and_plan_pieces() {
        let mut raw = RawModel::default();
        let m = raw.default_material();
        // Two separate unit squares (two triangles each), 1 m apart.
        for x0 in [0.0, 2.0] {
            let (a, b, c, d) = (
                v(x0, 0.0, 0.0),
                v(x0 + 1.0, 0.0, 0.0),
                v(x0 + 1.0, 0.0, 1.0),
                v(x0, 0.0, 1.0),
            );
            raw.push_tri(m, [a, c, b]);
            raw.push_tri(m, [a, d, c]);
        }
        let (model, _) = normalize(raw, UpAxis::Y, 1.0).unwrap();
        assert_eq!(
            model.parts[0].mesh.vertex_count(),
            8,
            "shared corners welded"
        );
        assert_eq!(model.plan.len(), 2, "two separate pieces");
        for p in &model.plan {
            assert!(
                (hds_geometry::polygon::area(
                    &p.hull
                        .iter()
                        .map(|q| DVec2::new(q[0], q[1]))
                        .collect::<Vec<_>>()
                ) - 1.0)
                    .abs()
                    < 1e-9
            );
        }
    }

    #[test]
    fn empty_models_are_rejected() {
        let mut raw = RawModel::default();
        let m = raw.default_material();
        raw.push_tri(m, [v(0.0, 0.0, 0.0), v(1.0, 0.0, 0.0), v(2.0, 0.0, 0.0)]);
        assert!(matches!(
            normalize(raw, UpAxis::Y, 1.0),
            Err(AssetError::Empty)
        ));
    }
}
