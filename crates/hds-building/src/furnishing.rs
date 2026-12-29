//! Furniture, lamps, fences, canopies and pergolas: scene specs, plan
//! symbols, lights and collision checks.
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, OnceLock};

use hds_core::materials as mats;
use hds_core::{Document, Fence, Furniture, Level, LevelId, Mount, Structure, StructureKind};
use hds_geometry::exterior::{build_fence, build_structure, StructureParams};
use hds_geometry::furniture::{self as fu, FurnitureKind, ACCENT, GLOW, MAIN, SLOT_COUNT};
use hds_geometry::solids::Part;
use hds_geometry::{polygon, DVec2, DVec3};
use serde::{Deserialize, Serialize};

use crate::scene::{rect_outline, ElementKind, ElementSpec, Output, Spec};

/// Imported model data by asset id (meshes and textures are not part of
/// the document JSON).
pub type Assets = hds_assets::AssetMap;

/// Per-axis scale (x, height, depth) from a stored model to an item size
/// (width, depth, height).
pub fn asset_scale(model: &hds_assets::Model, size: DVec3) -> DVec3 {
    let k = |want: f64, have: f64| if have > 1e-9 { want / have } else { 1.0 };
    DVec3::new(
        k(size.x, model.size[0]),
        k(size.z, model.size[2]),
        k(size.y, model.size[1]),
    )
}

/// Collision parts of an imported model at an item size (local frame).
fn imported_parts(model: &hds_assets::Model, size: DVec3) -> Vec<Part> {
    let s = asset_scale(model, size);
    model
        .plan
        .iter()
        .map(|p| Part {
            hull: p
                .hull
                .iter()
                .map(|q| DVec2::new(q[0] * s.x, q[1] * s.z))
                .collect(),
            z0: p.z0 * s.y,
            z1: p.z1 * s.y,
        })
        .collect()
}

fn model_of<'a>(assets: &'a Assets, f: &Furniture) -> Option<&'a Arc<hds_assets::Model>> {
    f.asset.as_ref().and_then(|a| assets.get(a))
}

/// Rotate a local plan point by `deg` (clockwise on screen) and move it.
fn place(p: DVec2, center: DVec2, deg: f64) -> DVec2 {
    let (s, c) = deg.to_radians().sin_cos();
    center + DVec2::new(p.x * c - p.y * s, p.x * s + p.y * c)
}

/// World height of the bottom of an item.
pub fn furniture_bottom(level: &Level, f: &Furniture) -> f64 {
    match fu::spec(f.kind).mount {
        Mount::Ceiling => level.elevation + level.height - f.elevation - f.size.z,
        Mount::Floor | Mount::Wall => level.elevation + f.elevation,
    }
}

fn material_or(doc: &Document, id: &str) -> String {
    if doc.materials.contains_key(id) {
        id.to_string()
    } else {
        mats::DEFAULT_WALL_MATERIAL.to_string()
    }
}

pub fn furniture_spec(
    doc: &Document,
    level: &Level,
    f: &Furniture,
    assets: &Assets,
) -> ElementSpec {
    let key = format!("furniture:{}", f.id);
    if f.kind == FurnitureKind::Imported {
        let model = model_of(assets, f).cloned();
        let mats = f
            .asset
            .as_ref()
            .and_then(|a| doc.assets.get(a))
            .map(|a| a.materials.clone())
            .unwrap_or_default();
        let outputs = model
            .as_ref()
            .map(|m| {
                m.parts
                    .iter()
                    .enumerate()
                    .map(|(i, p)| {
                        let material = mats
                            .get(p.material as usize)
                            .map(|id| material_or(doc, id))
                            .unwrap_or_else(|| material_or(doc, "paint-white"));
                        Output {
                            key: format!("{key}:{i}"),
                            kind: ElementKind::Furniture,
                            material,
                            color: None,
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();
        return ElementSpec {
            key,
            entity: f.id.to_string(),
            level: level.id,
            outputs,
            spec: Spec::Imported {
                asset: f.asset.clone().unwrap_or_default(),
                loaded: model.is_some(),
                scale: model
                    .as_ref()
                    .map(|m| asset_scale(m, f.size))
                    .unwrap_or(DVec3::ONE),
                model,
                angle: f.rotation.to_radians(),
                offset: DVec3::new(f.position.x, furniture_bottom(level, f), f.position.y),
            },
        };
    }
    let glow = f.light.as_ref().filter(|l| l.on).map(|l| l.color.clone());
    let outputs = (0..SLOT_COUNT)
        .map(|slot| {
            let (material, color, kind) = match slot {
                MAIN => (
                    material_or(doc, &f.material),
                    f.color.clone(),
                    ElementKind::Furniture,
                ),
                ACCENT => (
                    material_or(doc, &f.accent_material),
                    None,
                    ElementKind::Furniture,
                ),
                GLOW => (
                    material_or(doc, fu::slot_material(slot).unwrap()),
                    glow.clone(),
                    ElementKind::LampGlow,
                ),
                _ => (
                    material_or(doc, fu::slot_material(slot).unwrap()),
                    None,
                    ElementKind::Furniture,
                ),
            };
            Output {
                key: format!("{key}:{slot}"),
                kind,
                material,
                color,
            }
        })
        .collect();
    ElementSpec {
        key,
        entity: f.id.to_string(),
        level: level.id,
        outputs,
        spec: Spec::Furniture {
            kind: f.kind,
            size: f.size,
            angle: f.rotation.to_radians(),
            offset: DVec3::new(f.position.x, furniture_bottom(level, f), f.position.y),
        },
    }
}

pub fn fence_spec(doc: &Document, level: &Level, f: &Fence) -> ElementSpec {
    let key = format!("fence:{}", f.id);
    ElementSpec {
        key: key.clone(),
        entity: f.id.to_string(),
        level: level.id,
        outputs: vec![Output {
            key,
            kind: ElementKind::Fence,
            material: material_or(doc, &f.material),
            color: None,
        }],
        spec: Spec::Fence {
            points: f.points.clone(),
            height: f.height,
            style: f.style,
            spacing: f.post_spacing,
            base: level.elevation,
        },
    }
}

pub fn structure_params(s: &Structure) -> StructureParams {
    StructureParams {
        kind: s.kind,
        size: s.size,
        height: s.height,
        thickness: s.thickness,
        pitch: s.pitch,
        posts: s.posts,
        spacing: s.spacing,
    }
}

pub fn structure_spec(doc: &Document, level: &Level, s: &Structure) -> ElementSpec {
    let key = format!("structure:{}", s.id);
    ElementSpec {
        key: key.clone(),
        entity: s.id.to_string(),
        level: level.id,
        outputs: vec![
            Output {
                key: key.clone(),
                kind: ElementKind::Structure,
                material: material_or(doc, &s.material),
                color: None,
            },
            Output {
                key: format!("{key}:cover"),
                kind: ElementKind::Structure,
                material: material_or(doc, &s.cover_material),
                color: None,
            },
        ],
        spec: Spec::Structure {
            params: structure_params(s),
            angle: s.rotation.to_radians(),
            offset: DVec3::new(s.center.x, level.elevation, s.center.y),
        },
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum PlanItemKind {
    Furniture,
    Fence,
    Canopy,
    Pergola,
}

/// Plan drawing of a furniture item, fence or structure, in world plan
/// coordinates (the top view of its 3D model).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct PlanItem {
    pub id: String,
    pub level: LevelId,
    pub kind: PlanItemKind,
    /// Footprint used for selection (empty for fences: pick their line).
    #[ts(as = "Vec<[f64; 2]>")]
    pub outline: Vec<DVec2>,
    /// Closed outlines of the visible parts.
    #[ts(as = "Vec<Vec<[f64; 2]>>")]
    pub shapes: Vec<Vec<DVec2>>,
    /// Open lines (fence line, duvet fold, slope arrow, …).
    #[ts(as = "Vec<Vec<[f64; 2]>>")]
    pub lines: Vec<Vec<DVec2>>,
    /// Hangs from the ceiling or high on a wall: drawn dashed.
    pub overhead: bool,
    /// What this item runs into: other item ids, or `"wall"` / `"column"`.
    pub clashes: Vec<String>,
}

pub fn plan_items(doc: &Document, assets: &Assets) -> Vec<PlanItem> {
    let clashes = furniture_clashes(doc, assets);
    let mut out = Vec::new();
    // Drawn from the floor up, so that a rug does not cover the table on it.
    let top = |f: &Furniture| match fu::spec(f.kind).mount {
        Mount::Ceiling => f64::INFINITY,
        _ => f.elevation + f.size.z,
    };
    let mut furniture: Vec<&Furniture> = doc.furniture.values().collect();
    furniture.sort_by(|a, b| top(a).total_cmp(&top(b)));
    for f in furniture {
        let pl = |poly: &Vec<DVec2>| {
            poly.iter()
                .map(|p| place(*p, f.position, f.rotation))
                .collect::<Vec<_>>()
        };
        if f.kind == FurnitureKind::Imported {
            // Top view: the outlines of the model's separate pieces.
            let shapes: Vec<Vec<DVec2>> = match model_of(assets, f) {
                Some(m) => imported_parts(m, f.size)
                    .iter()
                    .map(|p| pl(&p.hull))
                    .collect(),
                None => vec![rect_outline(
                    f.position,
                    DVec2::new(f.size.x, f.size.y),
                    f.rotation,
                )],
            };
            out.push(PlanItem {
                id: f.id.to_string(),
                level: f.level,
                kind: PlanItemKind::Furniture,
                outline: rect_outline(f.position, DVec2::new(f.size.x, f.size.y), f.rotation),
                shapes,
                lines: vec![],
                overhead: f.elevation >= 1.2,
                clashes: clashes.get(&f.id.to_string()).cloned().unwrap_or_default(),
            });
            continue;
        }
        let kit = fu::build(f.kind, f.size);
        let spec = fu::spec(f.kind);
        out.push(PlanItem {
            id: f.id.to_string(),
            level: f.level,
            kind: PlanItemKind::Furniture,
            outline: rect_outline(f.position, DVec2::new(f.size.x, f.size.y), f.rotation),
            shapes: kit.symbol.closed.iter().map(pl).collect(),
            lines: kit.symbol.open.iter().map(pl).collect(),
            overhead: spec.mount == Mount::Ceiling
                || (spec.mount == Mount::Wall && f.elevation >= 1.2),
            clashes: clashes.get(&f.id.to_string()).cloned().unwrap_or_default(),
        });
    }
    for f in doc.fences.values() {
        let kit = build_fence(&f.points, f.height, f.style, f.post_spacing);
        out.push(PlanItem {
            id: f.id.to_string(),
            level: f.level,
            kind: PlanItemKind::Fence,
            outline: vec![],
            shapes: kit.symbol.closed,
            lines: kit.symbol.open,
            overhead: false,
            clashes: vec![],
        });
    }
    for s in doc.structures.values() {
        let kit = build_structure(&structure_params(s));
        let pl = |poly: &Vec<DVec2>| {
            poly.iter()
                .map(|p| place(*p, s.center, s.rotation))
                .collect::<Vec<_>>()
        };
        out.push(PlanItem {
            id: s.id.to_string(),
            level: s.level,
            kind: if s.kind == StructureKind::Canopy {
                PlanItemKind::Canopy
            } else {
                PlanItemKind::Pergola
            },
            outline: rect_outline(s.center, s.size, s.rotation),
            shapes: kit.symbol.closed.iter().map(pl).collect(),
            lines: kit.symbol.open.iter().map(pl).collect(),
            overhead: s.kind == StructureKind::Canopy,
            clashes: vec![],
        });
    }
    out
}

/// A switched-on lamp, in 3D world coordinates (Y up).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct LightInfo {
    pub id: String,
    pub level: LevelId,
    #[ts(as = "[f64; 3]")]
    pub position: DVec3,
    pub color: String,
    pub intensity: f64,
    pub range: f64,
    pub kind: LightKind,
    /// Spotlights: full cone angle in degrees (they point straight down).
    pub beam: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum LightKind {
    Point,
    Spot,
    Panel,
}

pub fn lights(doc: &Document) -> Vec<LightInfo> {
    let mut out = Vec::new();
    for f in doc.furniture.values() {
        let (Some(l), Some(level)) = (f.light.as_ref(), doc.level(f.level)) else {
            continue;
        };
        if !l.on {
            continue;
        }
        let Some(e) = fu::light_emitter(f.kind, f.size) else {
            continue;
        };
        let p = place(DVec2::new(e.x, e.y), f.position, f.rotation);
        let (kind, beam) = match fu::light_shape(f.kind) {
            fu::LightShape::Point => (LightKind::Point, 0.0),
            fu::LightShape::Spot { beam } => (LightKind::Spot, l.beam.unwrap_or(beam)),
            fu::LightShape::Panel => (LightKind::Panel, 0.0),
        };
        out.push(LightInfo {
            id: f.id.to_string(),
            level: f.level,
            position: DVec3::new(p.x, furniture_bottom(level, f) + e.z, p.y),
            color: l.color.clone(),
            intensity: l.intensity,
            range: l.range,
            kind,
            beam,
        });
    }
    out
}

/// Separating-axis test for two convex polygons, shrunk by `tol` so that
/// touching shapes do not count.
pub fn convex_overlap(a: &[DVec2], b: &[DVec2], tol: f64) -> bool {
    for poly in [a, b] {
        for i in 0..poly.len() {
            let e = poly[(i + 1) % poly.len()] - poly[i];
            let n = DVec2::new(-e.y, e.x).normalize_or_zero();
            if n == DVec2::ZERO {
                continue;
            }
            let proj = |p: &[DVec2]| {
                p.iter()
                    .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), q| {
                        (lo.min(q.dot(n)), hi.max(q.dot(n)))
                    })
            };
            let (a0, a1) = proj(a);
            let (b0, b1) = proj(b);
            if a1 - tol <= b0 || b1 - tol <= a0 {
                return false;
            }
        }
    }
    true
}

/// Collision parts of a catalog item at a size, cached: building the solids
/// for every item on every edit would redo the same work.
fn item_parts(kind: FurnitureKind, size: DVec3) -> Arc<Vec<Part>> {
    type Cache = Mutex<HashMap<(FurnitureKind, [u64; 3]), Arc<Vec<Part>>>>;
    static CACHE: OnceLock<Cache> = OnceLock::new();
    let key = (kind, [size.x.to_bits(), size.y.to_bits(), size.z.to_bits()]);
    let cache = CACHE.get_or_init(Default::default);
    if let Some(p) = cache.lock().unwrap().get(&key) {
        return p.clone();
    }
    let parts = Arc::new(fu::build(kind, size).parts);
    let mut c = cache.lock().unwrap();
    if c.len() > 1024 {
        c.clear();
    }
    c.insert(key, parts.clone());
    parts
}

/// A collision volume in world coordinates.
struct Volume {
    hull: Vec<DVec2>,
    z0: f64,
    z1: f64,
}

/// For each item that runs into something: what it runs into. Only items
/// marked `collides` in the catalog take part. Items are tested by their
/// solid parts (legs, tops, backs, …), not their bounding boxes, so a chair
/// pushed under a table or a stool under a counter is fine while its seat
/// running into the table top is not.
pub fn furniture_clashes(doc: &Document, assets: &Assets) -> BTreeMap<String, Vec<String>> {
    const TOUCH: f64 = 0.005;
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let vertical = |a0: f64, a1: f64, b0: f64, b1: f64| a1 - TOUCH > b0 && b1 - TOUCH > a0;
    let hits = |a: &Volume, b: &Volume, tol: f64| {
        vertical(a.z0, a.z1, b.z0, b.z1) && convex_overlap(&a.hull, &b.hull, tol)
    };
    for level in &doc.levels {
        // (item, bounding volume, solid parts)
        let items: Vec<(&Furniture, Volume, Vec<Volume>)> = doc
            .furniture
            .values()
            .filter(|f| f.level == level.id && fu::spec(f.kind).collides)
            .map(|f| {
                let bottom = furniture_bottom(level, f);
                let bound = Volume {
                    hull: rect_outline(f.position, DVec2::new(f.size.x, f.size.y), f.rotation),
                    z0: bottom,
                    z1: bottom + f.size.z + fu::extra_height(f.kind),
                };
                let parts = match model_of(assets, f) {
                    Some(m) => Arc::new(imported_parts(m, f.size)),
                    None => item_parts(f.kind, f.size),
                };
                let parts = parts
                    .iter()
                    .map(|p| Volume {
                        hull: p
                            .hull
                            .iter()
                            .map(|q| place(*q, f.position, f.rotation))
                            .collect(),
                        z0: bottom + p.z0,
                        z1: bottom + p.z1,
                    })
                    .collect();
                (f, bound, parts)
            })
            .collect();
        let walls: Vec<Volume> = doc
            .walls_on(level.id)
            .map(|w| {
                let c = (w.start + w.end) * 0.5;
                let ang = (w.end - w.start).to_angle().to_degrees();
                Volume {
                    hull: rect_outline(c, DVec2::new(w.length(), w.thickness), ang),
                    z0: level.elevation,
                    z1: level.elevation + w.effective_height(level),
                }
            })
            .collect();
        let columns: Vec<Volume> = doc
            .columns
            .values()
            .filter(|c| c.level == level.id)
            .map(|c| Volume {
                hull: crate::scene::column_outline(c),
                z0: level.elevation,
                z1: level.elevation + c.height.unwrap_or(level.height),
            })
            .filter(|v| polygon::area(&v.hull) > 0.0)
            .collect();
        // Any solid part of the item against `other` (a convex volume).
        let any_part = |parts: &[Volume], bound: &Volume, other: &Volume, tol: f64| {
            hits(bound, other, tol) && parts.iter().any(|p| hits(p, other, tol))
        };
        // Sweep and prune: only items whose boxes overlap along x (and then
        // along y) go on to the exact tests. Results keep the item order.
        let aabb = |v: &Volume| polygon::bbox(&v.hull);
        let boxes: Vec<(DVec2, DVec2)> = items.iter().map(|(_, b, _)| aabb(b)).collect();
        let wall_boxes: Vec<(DVec2, DVec2)> = walls.iter().map(aabb).collect();
        let mut order: Vec<usize> = (0..items.len()).collect();
        order.sort_by(|a, b| boxes[*a].0.x.total_cmp(&boxes[*b].0.x));
        let near = |a: &(DVec2, DVec2), b: &(DVec2, DVec2)| {
            a.0.x <= b.1.x + TOUCH
                && b.0.x <= a.1.x + TOUCH
                && a.0.y <= b.1.y + TOUCH
                && b.0.y <= a.1.y + TOUCH
        };
        let mut pairs: Vec<Vec<usize>> = vec![Vec::new(); items.len()];
        for (k, &i) in order.iter().enumerate() {
            for &j in &order[k + 1..] {
                if boxes[j].0.x > boxes[i].1.x + TOUCH {
                    break;
                }
                if near(&boxes[i], &boxes[j]) {
                    pairs[i].push(j);
                    pairs[j].push(i);
                }
            }
        }
        for (i, (f, bound, parts)) in items.iter().enumerate() {
            let mut found = Vec::new();
            let mut cands = std::mem::take(&mut pairs[i]);
            cands.sort_unstable();
            for j in cands {
                let (g, gb, gparts) = &items[j];
                if hits(bound, gb, TOUCH) && parts.iter().any(|p| any_part(gparts, gb, p, TOUCH)) {
                    found.push(g.id.to_string());
                }
            }
            if walls
                .iter()
                .zip(&wall_boxes)
                .any(|(w, wb)| near(&boxes[i], wb) && any_part(parts, bound, w, TOUCH * 2.0))
            {
                found.push("wall".into());
            }
            if columns.iter().any(|c| any_part(parts, bound, c, TOUCH)) {
                found.push("column".into());
            }
            if !found.is_empty() {
                out.insert(f.id.to_string(), found);
            }
        }
    }
    out
}

pub fn catalog() -> Vec<fu::CatalogItem> {
    fu::catalog()
}

pub fn is_lamp(kind: FurnitureKind) -> bool {
    fu::spec(kind).light.is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Engine;
    use hds_core::commands::{Command, FurniturePatch};
    use hds_core::{FenceStyle, WallKind};

    fn v(x: f64, y: f64) -> DVec2 {
        DVec2::new(x, y)
    }

    fn engine() -> (Engine, LevelId) {
        let d = Document::new("t");
        let l = d.levels[0].id;
        let mut e = Engine::new(d, None);
        e.execute(Command::AddWalls {
            level: l,
            points: vec![v(0.0, 0.0), v(6.0, 0.0), v(6.0, 5.0), v(0.0, 5.0)],
            closed: true,
            kind: WallKind::Exterior,
            thickness: None,
        })
        .unwrap();
        (e, l)
    }

    fn add(e: &mut Engine, l: LevelId, kind: FurnitureKind, p: DVec2, rot: f64) -> String {
        let before: Vec<_> = e.document().furniture.keys().copied().collect();
        e.execute(Command::AddFurniture {
            level: l,
            kind,
            position: p,
            rotation: rot,
        })
        .unwrap();
        e.document()
            .furniture
            .keys()
            .find(|k| !before.contains(k))
            .unwrap()
            .to_string()
    }

    fn bounds(els: &[crate::SceneElement], id: &str) -> (DVec3, DVec3) {
        let mut lo = DVec3::splat(f64::INFINITY);
        let mut hi = DVec3::splat(f64::NEG_INFINITY);
        for el in els.iter().filter(|el| el.entity == id) {
            let (a, b) = el.mesh.bounds().unwrap();
            lo = lo.min(a);
            hi = hi.max(b);
        }
        (lo, hi)
    }

    #[test]
    fn furniture_is_placed_rotated_and_mounted() {
        let (mut e, l) = engine();
        let sofa = add(&mut e, l, FurnitureKind::Sofa, v(3.0, 2.5), 90.0);
        let lamp = add(&mut e, l, FurnitureKind::CeilingLamp, v(2.0, 2.0), 0.0);
        let mirror = add(&mut e, l, FurnitureKind::Mirror, v(1.0, 0.2), 0.0);
        let scene = e.full_scene().upserts;
        // Turned 90°: the 2.1 m width now runs along plan y (3D z).
        let (lo, hi) = bounds(&scene, &sofa);
        assert!(
            (hi.x - lo.x - 0.9).abs() < 1e-3 && (hi.z - lo.z - 2.1).abs() < 1e-3,
            "{lo} {hi}"
        );
        assert!(lo.y.abs() < 1e-4 && (hi.y - 0.85).abs() < 1e-3);
        // Ceiling lamp hangs from the 3 m ceiling.
        let (lo, hi) = bounds(&scene, &lamp);
        assert!((hi.y - 3.0).abs() < 1e-3 && (lo.y - 2.85).abs() < 1e-3);
        // Mirror sits 1.1 m up the wall.
        let (lo, _) = bounds(&scene, &mirror);
        assert!((lo.y - 1.1).abs() < 1e-3);
        // Material slots: the sofa uses its own fabric and accent wood.
        let mats: Vec<&str> = scene
            .iter()
            .filter(|el| el.entity == sofa)
            .map(|el| el.material.as_str())
            .collect();
        assert!(mats.contains(&"fabric-grey") && mats.contains(&"wood-walnut"));
    }

    #[test]
    fn lamps_emit_light_and_glow_only_when_on() {
        let (mut e, l) = engine();
        let id = add(&mut e, l, FurnitureKind::FloorLamp, v(1.0, 1.0), 0.0);
        let snap = e.snapshot();
        assert_eq!(snap.lights.len(), 1);
        let light = &snap.lights[0];
        assert!((light.position.y - (1.6 - 0.15)).abs() < 1e-9 && light.position.x == 1.0);
        let glow = |e: &mut Engine| {
            e.full_scene()
                .upserts
                .into_iter()
                .find(|el| el.entity == id && el.kind == crate::ElementKind::LampGlow)
                .unwrap()
        };
        assert!(glow(&mut e).color.is_some());
        let fid = *e.document().furniture.keys().next().unwrap();
        let up = e
            .execute(Command::UpdateFurniture {
                id: fid,
                patch: FurniturePatch {
                    light_on: Some(false),
                    ..Default::default()
                },
            })
            .unwrap();
        assert!(up.snapshot.lights.is_empty());
        // Switching off only touches this lamp's meshes.
        assert!(up.scene.upserts.iter().all(|el| el.entity == id));
        assert!(glow(&mut e).color.is_none());
    }

    #[test]
    fn moving_one_item_rebuilds_only_that_item() {
        let (mut e, l) = engine();
        add(&mut e, l, FurnitureKind::Bookshelf, v(1.0, 0.5), 0.0);
        let chair = add(&mut e, l, FurnitureKind::Chair, v(3.0, 3.0), 0.0);
        let id = e
            .document()
            .furniture
            .values()
            .find(|f| f.id.to_string() == chair)
            .unwrap()
            .id;
        let up = e
            .execute(Command::UpdateFurniture {
                id,
                patch: FurniturePatch {
                    position: Some(v(3.5, 3.0)),
                    ..Default::default()
                },
            })
            .unwrap();
        assert!(!up.scene.upserts.is_empty());
        assert!(
            up.scene.upserts.iter().all(|el| el.entity == chair),
            "only the chair is re-meshed"
        );
    }

    #[test]
    fn clashes_with_furniture_walls_and_columns() {
        let (mut e, l) = engine();
        let a = add(&mut e, l, FurnitureKind::Chair, v(2.0, 2.0), 0.0);
        let b = add(&mut e, l, FurnitureKind::Chair, v(2.3, 2.0), 0.0);
        // Exactly touching (0.45 m wide chairs, 0.45 m apart): no clash.
        let c = add(&mut e, l, FurnitureKind::Chair, v(4.0, 2.0), 0.0);
        let d = add(&mut e, l, FurnitureKind::Chair, v(4.45, 2.0), 0.0);
        // Through the wall at x = 6.
        let w = add(&mut e, l, FurnitureKind::Desk, v(5.8, 4.0), 0.0);
        // Rugs are walked on: no clash; a wall cabinet above a base cabinet: no clash.
        add(&mut e, l, FurnitureKind::Rug, v(2.0, 2.0), 0.0);
        let base = add(&mut e, l, FurnitureKind::KitchenCabinet, v(3.0, 0.4), 0.0);
        let upper = add(&mut e, l, FurnitureKind::WallCabinet, v(3.0, 0.25), 0.0);
        let clashes = furniture_clashes(e.document(), &Assets::new());
        assert_eq!(clashes.get(&a), Some(&vec![b.clone()]));
        assert_eq!(clashes.get(&b), Some(&vec![a.clone()]));
        assert!(!clashes.contains_key(&c) && !clashes.contains_key(&d));
        assert_eq!(clashes.get(&w), Some(&vec!["wall".to_string()]));
        assert!(
            !clashes.contains_key(&base) && !clashes.contains_key(&upper),
            "{clashes:?}"
        );
        // The snapshot carries them for the plan.
        let item = e.snapshot().items.into_iter().find(|i| i.id == w).unwrap();
        assert_eq!(item.clashes, vec!["wall".to_string()]);
        // A chair pushed under a dining table fits between the legs and
        // below the top; pulled too far in, its back runs into the top.
        let table = add(&mut e, l, FurnitureKind::DiningTable, v(2.0, 6.5), 0.0);
        let tucked = add(&mut e, l, FurnitureKind::Chair, v(1.6, 6.95), 180.0);
        let clashes = furniture_clashes(e.document(), &Assets::new());
        assert!(
            !clashes.contains_key(&table) && !clashes.contains_key(&tucked),
            "{clashes:?}"
        );
        let pushed = add(&mut e, l, FurnitureKind::Chair, v(2.4, 6.5), 90.0);
        assert_eq!(
            furniture_clashes(e.document(), &Assets::new()).get(&pushed),
            Some(&vec![table.clone()])
        );
        // A column in the way.
        e.execute(Command::AddColumn {
            level: l,
            position: v(2.0, 4.0),
            size: None,
            shape: hds_core::ColumnShape::Round,
        })
        .unwrap();
        let p = add(&mut e, l, FurnitureKind::Plant, v(2.2, 4.0), 0.0);
        assert_eq!(
            furniture_clashes(e.document(), &Assets::new()).get(&p),
            Some(&vec!["column".to_string()])
        );
    }

    #[test]
    fn plan_items_are_top_views_in_world_coordinates() {
        let (mut e, l) = engine();
        let bed = add(&mut e, l, FurnitureKind::DoubleBed, v(3.0, 2.5), 180.0);
        add(&mut e, l, FurnitureKind::PendantLamp, v(3.0, 2.5), 0.0);
        e.execute(Command::AddFence {
            level: l,
            points: vec![v(-2.0, -2.0), v(8.0, -2.0)],
            style: FenceStyle::Picket,
        })
        .unwrap();
        let snap = e.snapshot();
        let item = snap.items.iter().find(|i| i.id == bed).unwrap();
        // Every symbol shape lies inside the footprint.
        for s in &item.shapes {
            for p in s {
                assert!(
                    polygon::contains_point(&item.outline, *p)
                        || item.outline.iter().any(|q| q.distance(*p) < 1e-6)
                        || {
                            let (lo, hi) = polygon::bbox(&item.outline);
                            p.x >= lo.x - 1e-6
                                && p.x <= hi.x + 1e-6
                                && p.y >= lo.y - 1e-6
                                && p.y <= hi.y + 1e-6
                        }
                );
            }
        }
        // Turned 180°: the headboard (local back, -y) is now at +y.
        let head_y = item
            .shapes
            .iter()
            .flatten()
            .map(|p| p.y)
            .fold(f64::NEG_INFINITY, f64::max);
        assert!((head_y - (2.5 + 2.15 / 2.0)).abs() < 1e-6);
        assert!(
            snap.items
                .iter()
                .any(|i| i.kind == PlanItemKind::Furniture && i.overhead),
            "pendant lamp is overhead"
        );
        let fence = snap
            .items
            .iter()
            .find(|i| i.kind == PlanItemKind::Fence)
            .unwrap();
        assert_eq!(fence.lines, vec![vec![v(-2.0, -2.0), v(8.0, -2.0)]]);
        assert!(fence.shapes.len() >= 6, "posts every ≤ 2 m");
    }

    /// Two 0.5 m cubes 1 m apart (a 2 × 0.5 × 0.5 m model in two pieces).
    fn two_blocks() -> Arc<hds_assets::Model> {
        use hds_assets::model::{normalize, ModelMaterial, RawModel, RawVertex, UpAxis};
        let mut raw = RawModel::default();
        let a = raw.add_material(ModelMaterial {
            name: "Red".into(),
            color: [0.8, 0.1, 0.1, 1.0],
            texture: None,
            double_sided: false,
        });
        let b = raw.add_material(ModelMaterial {
            name: "Blue".into(),
            color: [0.1, 0.1, 0.8, 1.0],
            texture: None,
            double_sided: false,
        });
        for (m, x0) in [(a, 0.0), (b, 1.5)] {
            let p = |x: f64, y: f64, z: f64| RawVertex {
                p: DVec3::new(x0 + x * 0.5, y * 0.5, z * 0.5),
                n: None,
                uv: [0.0, 0.0],
            };
            let c = [
                p(0., 0., 0.),
                p(1., 0., 0.),
                p(1., 1., 0.),
                p(0., 1., 0.),
                p(0., 0., 1.),
                p(1., 0., 1.),
                p(1., 1., 1.),
                p(0., 1., 1.),
            ];
            for f in [
                [0, 3, 2, 1],
                [4, 5, 6, 7],
                [0, 1, 5, 4],
                [2, 3, 7, 6],
                [1, 2, 6, 5],
                [0, 4, 7, 3],
            ] {
                raw.push_tri(m, [c[f[0]], c[f[1]], c[f[2]]]);
                raw.push_tri(m, [c[f[0]], c[f[2]], c[f[3]]]);
            }
        }
        Arc::new(normalize(raw, UpAxis::Y, 1.0).unwrap().0)
    }

    fn place_asset(
        e: &mut Engine,
        l: LevelId,
        id: &str,
        model: &hds_assets::Model,
        at: DVec2,
        rot: f64,
        size: DVec3,
    ) -> String {
        use hds_core::{asset_material_id, Material, MaterialCategory, ProjectAsset};
        let materials: Vec<Material> = model
            .materials
            .iter()
            .enumerate()
            .map(|(i, m)| Material {
                id: asset_material_id(id, i),
                name: m.name.clone(),
                category: MaterialCategory::Imported,
                color: "#cc2222".into(),
                roughness: 0.8,
                metalness: 0.0,
                opacity: 1.0,
                texture: None,
                texture_scale: 1.0,
                texture_rotation: 0.0,
                texture_offset: [0.0, 0.0],
                double_sided: true,
            })
            .collect();
        let asset = ProjectAsset {
            id: id.into(),
            name: "Blocks".into(),
            format: "dae".into(),
            file_name: "blocks.dae".into(),
            sha256: "x".into(),
            native_size: model.size,
            license: "Own work".into(),
            license_note: None,
            author: None,
            source_url: None,
            triangles: model.triangle_count() as u32,
            materials: materials.iter().map(|m| m.id.clone()).collect(),
        };
        let before: Vec<_> = e.document().furniture.keys().copied().collect();
        e.execute(Command::PlaceAsset {
            asset,
            materials,
            level: l,
            position: at,
            rotation: rot,
            size,
            elevation: 0.0,
        })
        .unwrap();
        e.document()
            .furniture
            .keys()
            .find(|k| !before.contains(k))
            .unwrap()
            .to_string()
    }

    #[test]
    fn imported_models_render_scaled_with_their_own_plan_and_parts() {
        let (mut e, l) = engine();
        let model = two_blocks();
        assert_eq!(model.size, [2.0, 0.5, 0.5]);
        e.insert_asset("blocks".into(), model.clone());
        e.full_scene();
        // Twice as wide and tall, turned 90°: runs along y.
        let id = place_asset(
            &mut e,
            l,
            "blocks",
            &model,
            v(3.0, 2.5),
            90.0,
            DVec3::new(4.0, 0.5, 1.0),
        );
        let scene = e.full_scene();
        let parts: Vec<_> = scene.upserts.iter().filter(|el| el.entity == id).collect();
        assert_eq!(parts.len(), 2);
        let blocks = "blocks";
        assert_eq!(parts[0].material, hds_core::asset_material_id(blocks, 0));
        let (lo, hi) = bounds(&scene.upserts, &id);
        assert!(
            (lo.x - 2.75).abs() < 1e-5 && (hi.x - 3.25).abs() < 1e-5,
            "{lo} {hi}"
        );
        assert!(
            (lo.z - 0.5).abs() < 1e-5 && (hi.z - 4.5).abs() < 1e-5,
            "{lo} {hi}"
        );
        assert!(lo.y.abs() < 1e-5 && (hi.y - 1.0).abs() < 1e-5);
        for el in &parts {
            assert!(el.mesh.volume() > 0.0, "closed and outward after scaling");
        }
        let snap = e.snapshot();
        let item = snap.items.iter().find(|i| i.id == id).unwrap();
        assert_eq!(item.shapes.len(), 2, "two pieces on the plan");
        assert!(snap.missing_assets.is_empty());
        // A plant in the 2 m gap between the pieces does not clash; one on a
        // piece does.
        let gap = add(&mut e, l, FurnitureKind::Plant, v(3.0, 2.5), 0.0);
        let on = add(&mut e, l, FurnitureKind::Plant, v(3.0, 1.0), 0.0);
        let clashes = furniture_clashes(e.document(), e.assets());
        assert!(!clashes.contains_key(&gap), "{clashes:?}");
        assert_eq!(clashes.get(&on), Some(&vec![id.clone()]));
        // Undo removes the item and the asset metadata; redo brings both back.
        let undo_to = e.document().furniture.len() - 2;
        e.undo();
        e.undo();
        e.undo();
        assert_eq!(e.document().furniture.len(), undo_to - 1);
        assert!(e.document().assets.is_empty());
        assert!(!e
            .document()
            .materials
            .contains_key(&hds_core::asset_material_id(blocks, 0)));
        e.redo();
        assert!(e.document().assets.contains_key(blocks));
        // Purging keeps used models and removes unused ones.
        assert!(matches!(
            e.execute(Command::PurgeUnusedAssets),
            Err(hds_core::CoreError::NoOp)
        ));
        e.execute(Command::DeleteElements {
            walls: vec![],
            openings: vec![],
            room_tags: vec![],
            columns: vec![],
            annotations: vec![],
            stairs: vec![],
            roofs: vec![],
            balconies: vec![],
            furniture: e
                .document()
                .furniture
                .keys()
                .filter(|k| k.to_string() == id)
                .copied()
                .collect(),
            fences: vec![],
            structures: vec![],
        })
        .unwrap();
        e.execute(Command::PurgeUnusedAssets).unwrap();
        assert!(e.document().assets.is_empty());
    }

    #[test]
    fn imported_items_without_data_show_an_outline_only() {
        let (mut e, l) = engine();
        let model = two_blocks();
        e.insert_asset("blocks".into(), model.clone());
        let id = place_asset(
            &mut e,
            l,
            "blocks",
            &model,
            v(3.0, 2.5),
            0.0,
            DVec3::new(2.0, 0.5, 0.5),
        );
        let doc = e.document().clone();
        let mut e = Engine::new(doc, None);
        let scene = e.full_scene();
        assert!(scene.upserts.iter().all(|el| el.entity != id));
        let snap = e.snapshot();
        assert_eq!(snap.missing_assets, vec!["blocks".to_string()]);
        assert_eq!(
            snap.items.iter().find(|i| i.id == id).unwrap().shapes.len(),
            1
        );
        // Data arrives: the next patch builds it.
        e.insert_asset("blocks".into(), model);
        let scene = e.full_scene();
        assert_eq!(scene.upserts.iter().filter(|el| el.entity == id).count(), 2);
        // Imported items can't be added as catalog furniture.
        assert!(e
            .execute(Command::AddFurniture {
                level: l,
                kind: FurnitureKind::Imported,
                position: v(1.0, 1.0),
                rotation: 0.0
            })
            .is_err());
    }

    #[test]
    fn a_rug_is_drawn_below_the_table_on_it() {
        for _ in 0..8 {
            // Ids are random: the order must not depend on them.
            let mut e = Engine::new(Document::new("T"), None);
            let level = e.document().levels[0].id;
            for kind in [
                FurnitureKind::CeilingLamp,
                FurnitureKind::CoffeeTable,
                FurnitureKind::Rug,
            ] {
                e.execute(Command::AddFurniture {
                    level,
                    kind,
                    position: DVec2::new(2.0, 2.0),
                    rotation: 0.0,
                })
                .unwrap();
            }
            let s = e.snapshot();
            let kinds: Vec<_> = s
                .items
                .iter()
                .map(|i| {
                    let f = s
                        .document
                        .furniture
                        .values()
                        .find(|f| f.id.to_string() == i.id);
                    f.unwrap().kind
                })
                .collect();
            assert_eq!(
                kinds,
                [
                    FurnitureKind::Rug,
                    FurnitureKind::CoffeeTable,
                    FurnitureKind::CeilingLamp
                ]
            );
        }
    }
}
