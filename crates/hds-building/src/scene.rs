//! 3D scene generation from the parametric model.
//!
//! Generation is split into two steps:
//! 1. Build lightweight, serialisable *specs* for every element group on a
//!    level (cheap: joins and parameters only). One spec may produce several
//!    meshes (e.g. a wall's core and its two faces with different finishes).
//! 2. Hash each spec and build meshes only for specs whose hash changed.
//!
//! This makes edits incremental: moving one wall re-meshes that wall, its
//! neighbours (their mitres change) and the rooms touching it — nothing else.
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use hds_core::materials as mats;
use hds_core::{Balcony, Column, ColumnShape, Document, Level, LevelId, OpeningKind, Roof};
use hds_geometry::mesh::Mesh;
use hds_geometry::polygon;
use hds_geometry::roof::{build_roof, RoofParams};
use hds_geometry::wall::{compute_footprints, extrude_wall_split, Footprint, OpeningCut, WallSeg};
use hds_geometry::{DVec2, DVec3};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::rooms::Room;

/// Thickness of the floor finish layer on top of the structural slab.
const FINISH_THICKNESS: f64 = 0.01;
/// Gap between a ceiling and the slab above, so the two faces do not flicker.
const CEILING_GAP: f64 = 0.005;
const FRAME: f64 = 0.05;
const FRAME_DEPTH: f64 = 0.07;
const RAIL_SIZE: f64 = 0.04;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum ElementKind {
    Wall,
    Floor,
    Slab,
    Ceiling,
    Frame,
    Glass,
    DoorLeaf,
    Column,
    Stair,
    Railing,
    Roof,
    Balcony,
    Furniture,
    /// Glowing part of a lamp (emissive when `color` is set).
    LampGlow,
    Fence,
    /// Canopy or pergola.
    Structure,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct SceneElement {
    /// Unique key, e.g. `wall:<id>:left` or `opening:<id>:glass`.
    pub key: String,
    pub kind: ElementKind,
    /// Id of the model entity this mesh represents (for picking).
    pub entity: String,
    pub level: LevelId,
    pub material: String,
    pub color: Option<String>,
    pub mesh: Mesh,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct ScenePatch {
    /// When true the client must drop everything it has before applying.
    pub full: bool,
    pub upserts: Vec<SceneElement>,
    pub removed: Vec<String>,
}

/// Pure geometric description of an element group; hashing it detects changes.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "t")]
pub enum Spec {
    /// Outputs: [core (top/bottom/caps/reveals), left face, right face].
    Wall {
        seg: WallSeg,
        fp: Footprint,
        base: f64,
        height: f64,
        cuts: Vec<OpeningCut>,
    },
    /// `poly - cuts` extruded. Output: [prism].
    Slab {
        poly: Vec<DVec2>,
        cuts: Vec<Vec<DVec2>>,
        bottom: f64,
        top: f64,
    },
    /// Downward-facing `poly - cuts`. Output: [surface].
    Ceiling {
        poly: Vec<DVec2>,
        cuts: Vec<Vec<DVec2>>,
        h: f64,
    },
    /// Outputs: [steps, railing].
    Stair {
        steps: Vec<(Vec<DVec2>, f64)>,
        rails: Vec<(DVec3, DVec3)>,
        base: f64,
    },
    /// Outputs: [cover, gable walls]. Built in local space, then rotated by
    /// `angle` (radians) about the vertical axis and moved to `offset`.
    Roof {
        params: RoofParams,
        outline: Option<Vec<DVec2>>,
        angle: f64,
        offset: DVec3,
    },
    /// Outputs: [slab, railing]. Rails are absolute 3D segments.
    Balcony {
        poly: Vec<DVec2>,
        bottom: f64,
        top: f64,
        rails: Vec<(DVec3, DVec3)>,
    },
    /// Outputs: one mesh per furniture material slot, built locally then
    /// rotated by `angle` and moved to `offset` (bottom centre).
    Furniture {
        kind: hds_geometry::furniture::FurnitureKind,
        size: DVec3,
        angle: f64,
        offset: DVec3,
    },
    /// Outputs: one mesh per part of an imported model, scaled per axis
    /// (`scale` = x, height, depth), rotated by `angle`, moved to `offset`.
    /// `loaded` is false while the model data is missing (no meshes).
    Imported {
        asset: String,
        loaded: bool,
        #[serde(skip)]
        model: Option<std::sync::Arc<hds_assets::Model>>,
        scale: DVec3,
        angle: f64,
        offset: DVec3,
    },
    /// Output: [fence]. Plan coordinates, from `base` up.
    Fence {
        points: Vec<DVec2>,
        height: f64,
        style: hds_geometry::exterior::FenceStyle,
        spacing: f64,
        base: f64,
    },
    /// Outputs: [frame, cover].
    Structure {
        params: hds_geometry::exterior::StructureParams,
        angle: f64,
        offset: DVec3,
    },
    /// Output: [part].
    OpeningPart {
        part: Part,
        center: DVec2,
        dir: DVec2,
        width: f64,
        depth: f64,
        bottom: f64,
        top: f64,
    },
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
pub enum Part {
    WindowFrame,
    WindowGlass,
    DoorFrame,
    DoorLeaf,
    GarageLeaf,
}

/// Rendering metadata of one output mesh.
#[derive(Debug, Clone, Serialize)]
pub struct Output {
    pub key: String,
    pub kind: ElementKind,
    pub material: String,
    pub color: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ElementSpec {
    /// Group key used for change tracking.
    pub key: String,
    pub entity: String,
    pub level: LevelId,
    pub outputs: Vec<Output>,
    pub spec: Spec,
}

impl ElementSpec {
    pub fn content_hash(&self) -> u64 {
        let mut h = DefaultHasher::new();
        serde_json::to_string(self)
            .expect("spec serialises")
            .hash(&mut h);
        h.finish()
    }

    /// Build all output meshes (one geometry evaluation per group).
    pub fn build(&self) -> Vec<SceneElement> {
        let meshes: Vec<Mesh> = match &self.spec {
            Spec::Wall {
                seg,
                fp,
                base,
                height,
                cuts,
            } => {
                let (mut l, mut r, mut core) = (Mesh::default(), Mesh::default(), Mesh::default());
                extrude_wall_split(seg, fp, *base, *height, cuts, &mut l, &mut r, &mut core);
                vec![core, l, r]
            }
            Spec::Slab {
                poly,
                cuts,
                bottom,
                top,
            } => {
                let mut m = Mesh::default();
                m.add_prism_minus(poly, cuts, *bottom, *top);
                vec![m]
            }
            Spec::Ceiling { poly, cuts, h } => {
                let mut m = Mesh::default();
                m.add_horizontal_minus(poly, cuts, *h, false);
                vec![m]
            }
            Spec::Stair { steps, rails, base } => {
                let mut m = Mesh::default();
                for (poly, top) in steps {
                    m.add_prism(poly, *base, base + top);
                }
                let mut r = Mesh::default();
                let lift = DVec3::new(0.0, *base, 0.0);
                for (a, b) in rails {
                    r.add_bar(*a + lift, *b + lift, RAIL_SIZE);
                }
                vec![m, r]
            }
            Spec::Roof {
                params,
                outline,
                angle,
                offset,
            } => {
                let mut r = build_roof(params, outline.as_deref());
                r.cover.rotate_translate(*angle, *offset);
                r.gables.rotate_translate(*angle, *offset);
                vec![r.cover, r.gables]
            }
            Spec::Balcony {
                poly,
                bottom,
                top,
                rails,
            } => {
                let mut m = Mesh::default();
                m.add_prism(poly, *bottom, *top);
                let mut r = Mesh::default();
                for (a, b) in rails {
                    r.add_bar(*a, *b, RAIL_SIZE);
                }
                vec![m, r]
            }
            Spec::Furniture {
                kind,
                size,
                angle,
                offset,
            } => {
                let mut kit = hds_geometry::furniture::build(*kind, *size);
                for m in &mut kit.meshes {
                    m.rotate_translate(*angle, *offset);
                }
                kit.meshes
            }
            Spec::Imported {
                model,
                scale,
                angle,
                offset,
                ..
            } => match model {
                Some(m) => m
                    .parts
                    .iter()
                    .map(|p| {
                        let mut mesh = p.mesh.clone();
                        scale_mesh(&mut mesh, *scale);
                        mesh.rotate_translate(*angle, *offset);
                        mesh
                    })
                    .collect(),
                None => Vec::new(),
            },
            Spec::Fence {
                points,
                height,
                style,
                spacing,
                base,
            } => {
                let mut kit =
                    hds_geometry::exterior::build_fence(points, *height, *style, *spacing);
                kit.meshes[0].rotate_translate(0.0, DVec3::new(0.0, *base, 0.0));
                kit.meshes
            }
            Spec::Structure {
                params,
                angle,
                offset,
            } => {
                let mut kit = hds_geometry::exterior::build_structure(params);
                for m in &mut kit.meshes {
                    m.rotate_translate(*angle, *offset);
                }
                kit.meshes
            }
            Spec::OpeningPart {
                part,
                center,
                dir,
                width,
                depth,
                bottom,
                top,
            } => {
                let mut m = Mesh::default();
                build_opening_part(&mut m, *part, *center, *dir, *width, *depth, *bottom, *top);
                vec![m]
            }
        };
        debug_assert_eq!(meshes.len(), self.outputs.len());
        self.outputs
            .iter()
            .zip(meshes)
            .map(|(o, mesh)| SceneElement {
                key: o.key.clone(),
                kind: o.kind,
                entity: self.entity.clone(),
                level: self.level,
                material: o.material.clone(),
                color: o.color.clone(),
                mesh,
            })
            .collect()
    }
}

/// Scale a mesh per axis; normals follow the inverse scale. Mirroring
/// (negative scale) is not used, so winding stays valid.
pub fn scale_mesh(m: &mut Mesh, s: DVec3) {
    if s == DVec3::ONE {
        return;
    }
    let (sx, sy, sz) = (s.x as f32, s.y as f32, s.z as f32);
    for p in m.positions.chunks_mut(3) {
        p[0] *= sx;
        p[1] *= sy;
        p[2] *= sz;
    }
    for n in m.normals.chunks_mut(3) {
        let (x, y, z) = (n[0] / sx, n[1] / sy, n[2] / sz);
        let l = (x * x + y * y + z * z).sqrt().max(1e-12);
        n[0] = x / l;
        n[1] = y / l;
        n[2] = z / l;
    }
}

fn out(
    key: String,
    kind: ElementKind,
    material: impl Into<String>,
    color: Option<String>,
) -> Output {
    Output {
        key,
        kind,
        material: material.into(),
        color,
    }
}

#[allow(clippy::too_many_arguments)]
fn build_opening_part(
    m: &mut Mesh,
    part: Part,
    c: DVec2,
    d: DVec2,
    w: f64,
    depth: f64,
    bottom: f64,
    top: f64,
) {
    let hw = w * 0.5;
    let hd = depth * 0.5;
    match part {
        Part::WindowFrame | Part::DoorFrame => {
            let f = FRAME.min(hw * 0.5);
            m.add_oriented_box(c - d * (hw - f * 0.5), d, f * 0.5, hd, bottom, top);
            m.add_oriented_box(c + d * (hw - f * 0.5), d, f * 0.5, hd, bottom, top);
            m.add_oriented_box(c, d, hw - f, hd, top - f, top);
            if part == Part::WindowFrame {
                m.add_oriented_box(c, d, hw - f, hd, bottom, bottom + f);
            }
        }
        Part::WindowGlass => {
            let f = FRAME.min(hw * 0.5);
            m.add_oriented_box(c, d, hw - f, 0.006, bottom + f, top - f);
        }
        Part::DoorLeaf => {
            let f = FRAME.min(hw * 0.5);
            m.add_oriented_box(c, d, hw - f, 0.02, bottom, top - f);
        }
        Part::GarageLeaf => {
            // Sectional panels: a flat leaf with raised horizontal ribs at
            // each panel joint (about 0.5 m apart) on both faces.
            let f = FRAME.min(hw * 0.5);
            let (lb, lt) = (bottom, top - f);
            m.add_oriented_box(c, d, hw - f, 0.02, lb, lt);
            let panels = ((lt - lb) / 0.5).round().max(1.0) as usize;
            let ph = (lt - lb) / panels as f64;
            for i in 1..panels {
                let y = lb + ph * i as f64;
                m.add_oriented_box(c, d, hw - f, 0.03, y - 0.015, y + 0.015);
            }
        }
    }
}

/// Plan outline of a column (rotation is clockwise on screen, i.e. +angle in
/// plan coordinates whose y axis points down).
pub fn column_outline(c: &Column) -> Vec<DVec2> {
    let a = c.rotation.to_radians();
    let (sin, cos) = a.sin_cos();
    let rot = |p: DVec2| c.position + DVec2::new(p.x * cos - p.y * sin, p.x * sin + p.y * cos);
    let (hx, hy) = (c.size.x * 0.5, c.size.y * 0.5);
    match c.shape {
        ColumnShape::Rectangular => [(-hx, -hy), (hx, -hy), (hx, hy), (-hx, hy)]
            .iter()
            .map(|&(x, y)| rot(DVec2::new(x, y)))
            .collect(),
        ColumnShape::Round => (0..24)
            .map(|i| {
                let t = i as f64 / 24.0 * std::f64::consts::TAU;
                rot(DVec2::new(hx * t.cos(), hy * t.sin()))
            })
            .collect(),
    }
}

/// Whether the left / right face of a wall looks into a detected room.
/// Samples just beyond each face at several points along the wall.
pub fn side_faces_room(seg: &WallSeg, rooms: &[Room]) -> [bool; 2] {
    let n = seg.normal();
    let probe = seg.thickness * 0.5 + 0.02;
    let mut out = [false; 2];
    for (i, sign) in [1.0, -1.0].into_iter().enumerate() {
        out[i] = [0.25, 0.5, 0.75].iter().any(|t| {
            let p = seg.start + (seg.end - seg.start) * *t + n * (probe * sign);
            rooms
                .iter()
                .any(|r| polygon::contains_point(&r.geometry.boundary, p))
        });
    }
    out
}

/// Plan outline of a rectangle with centre, size and rotation (degrees,
/// clockwise on screen).
pub fn rect_outline(center: DVec2, size: DVec2, rotation: f64) -> Vec<DVec2> {
    let (sin, cos) = rotation.to_radians().sin_cos();
    let (hx, hy) = (size.x * 0.5, size.y * 0.5);
    [(-hx, -hy), (hx, -hy), (hx, hy), (-hx, hy)]
        .iter()
        .map(|&(x, y)| center + DVec2::new(x * cos - y * sin, x * sin + y * cos))
        .collect()
}

fn roof_params(doc: &Document, r: &Roof) -> RoofParams {
    let wall_t = doc
        .walls_on(r.level)
        .filter(|w| w.kind == hds_core::WallKind::Exterior)
        .map(|w| w.thickness)
        .fold(0.0, f64::max);
    let wall_t = if wall_t > 0.0 {
        wall_t
    } else {
        doc.settings.exterior_wall_thickness
    };
    RoofParams {
        shape: r.shape,
        length: r.size.x,
        width: r.size.y,
        pitch: r.pitch,
        overhang: r.overhang,
        thickness: r.thickness,
        wall_thickness: wall_t,
    }
}

/// Plan information of a roof, in world plan coordinates.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct RoofInfo {
    pub id: hds_core::RoofId,
    pub level: LevelId,
    /// Outer wall-face outline the roof is built on.
    #[ts(as = "Vec<[f64; 2]>")]
    pub walls: Vec<DVec2>,
    /// Eave outline (walls + overhang).
    #[ts(as = "Vec<[f64; 2]>")]
    pub eave: Vec<DVec2>,
    /// Ridge, hip, valley and slope-break lines.
    #[ts(as = "Vec<[[f64; 2]; 2]>")]
    pub lines: Vec<[DVec2; 2]>,
    /// Up-slope arrow of a shed roof.
    #[ts(as = "Option<[[f64; 2]; 2]>")]
    pub arrow: Option<[DVec2; 2]>,
    /// Height of the highest point above the floor's wall top.
    pub ridge_height: f64,
}

pub fn roof_info(doc: &Document, r: &Roof) -> RoofInfo {
    let built = build_roof(&roof_params(doc, r), r.outline.as_deref());
    let (s, c) = r.rotation.to_radians().sin_cos();
    let w = |p: DVec2| r.center + DVec2::new(p.x * c - p.y * s, p.x * s + p.y * c);
    let walls = match &r.outline {
        Some(o) => o.iter().map(|p| w(*p)).collect(),
        None => rect_outline(r.center, r.size, r.rotation),
    };
    RoofInfo {
        id: r.id,
        level: r.level,
        walls,
        eave: built.plan.eave.iter().map(|p| w(*p)).collect(),
        lines: built
            .plan
            .lines
            .iter()
            .map(|(a, b)| [w(*a), w(*b)])
            .collect(),
        arrow: built.plan.arrow.map(|(a, b)| [w(a), w(b)]),
        ridge_height: built.ridge_height,
    }
}

pub fn roof_spec(doc: &Document, level: &Level, r: &Roof) -> ElementSpec {
    let params = roof_params(doc, r);
    let key = format!("roof:{}", r.id);
    let gable = doc.settings.default_exterior_material.clone();
    ElementSpec {
        key: key.clone(),
        entity: r.id.to_string(),
        level: level.id,
        outputs: vec![
            out(
                key.clone(),
                ElementKind::Roof,
                r.material.clone(),
                r.color.clone(),
            ),
            out(format!("{key}:gables"), ElementKind::Roof, gable, None),
        ],
        spec: Spec::Roof {
            params,
            outline: r.outline.clone(),
            angle: r.rotation.to_radians(),
            offset: DVec3::new(
                r.center.x,
                level.elevation + level.height + r.base_offset,
                r.center.y,
            ),
        },
    }
}

/// Railing segments (posts, top and mid rails) along balcony edges that are
/// not against a wall of the same floor.
pub fn balcony_rails(
    doc: &Document,
    b: &Balcony,
    poly: &[DVec2],
    base: f64,
) -> Vec<(DVec3, DVec3)> {
    if !b.railing {
        return vec![];
    }
    let walls: Vec<_> = doc.walls_on(b.level).collect();
    let against_wall = |p: DVec2| {
        walls.iter().any(|w| {
            hds_geometry::segment::point_segment_distance(p, w.start, w.end)
                <= w.thickness * 0.5 + 0.06
        })
    };
    let inset = 0.04;
    let c = polygon::centroid(poly);
    let h = b.railing_height;
    let mut rails = Vec::new();
    let p3 = |p: DVec2, y: f64| DVec3::new(p.x, y, p.y);
    for i in 0..poly.len() {
        let (a, e) = (poly[i], poly[(i + 1) % poly.len()]);
        if [0.25, 0.5, 0.75]
            .iter()
            .all(|t| against_wall(a + (e - a) * *t))
        {
            continue;
        }
        // Pull the rail line slightly inside the slab edge.
        let (a, e) = (
            a + (c - a).normalize_or_zero() * inset,
            e + (c - e).normalize_or_zero() * inset,
        );
        let len = a.distance(e);
        let posts = (len / 1.2).ceil().max(1.0) as usize;
        for k in 0..=posts {
            let p = a + (e - a) * (k as f64 / posts as f64);
            rails.push((p3(p, base), p3(p, base + h)));
        }
        rails.push((p3(a, base + h), p3(e, base + h)));
        rails.push((p3(a, base + h * 0.5), p3(e, base + h * 0.5)));
    }
    rails
}

/// Build all element specs for one level.
pub fn level_specs(
    doc: &Document,
    level: &Level,
    rooms: &[Room],
    assets: &crate::furnishing::Assets,
) -> Vec<ElementSpec> {
    let mut specs = Vec::new();
    let walls: Vec<_> = doc.walls_on(level.id).collect();
    let segs: Vec<WallSeg> = walls
        .iter()
        .map(|w| WallSeg {
            start: w.start,
            end: w.end,
            thickness: w.thickness,
        })
        .collect();
    let fps = compute_footprints(&segs, hds_core::commands::NODE_MERGE_DISTANCE);
    let base = level.elevation;
    let material_or = |id: &str, fallback: &'static str| -> String {
        if doc.materials.contains_key(id) {
            id.to_string()
        } else {
            fallback.to_string()
        }
    };
    let frame_mat = &material_or(
        &doc.settings.window_frame_material,
        mats::DEFAULT_FRAME_MATERIAL,
    );
    let door_mat = &material_or(&doc.settings.door_material, mats::DEFAULT_DOOR_MATERIAL);
    for ((w, seg), fp) in walls.iter().zip(&segs).zip(&fps) {
        let height = w.effective_height(level);
        let ops: Vec<_> = doc.openings_on_wall(w.id).collect();
        let cuts: Vec<OpeningCut> = ops
            .iter()
            .map(|o| OpeningCut {
                center: o.offset,
                width: o.width,
                sill: o.sill,
                height: o.height,
            })
            .collect();
        let exterior = w
            .exterior_material
            .clone()
            .unwrap_or_else(|| doc.settings.default_exterior_material.clone());
        let [left_inside, right_inside] = side_faces_room(seg, rooms);
        // The colour override is an interior paint colour.
        let face = |suffix: &str, inside: bool| {
            if inside {
                out(
                    format!("wall:{}{suffix}", w.id),
                    ElementKind::Wall,
                    w.material.clone(),
                    w.color.clone(),
                )
            } else {
                out(
                    format!("wall:{}{suffix}", w.id),
                    ElementKind::Wall,
                    exterior.clone(),
                    None,
                )
            }
        };
        specs.push(ElementSpec {
            key: format!("wall:{}", w.id),
            entity: w.id.to_string(),
            level: level.id,
            outputs: vec![
                face("", true),
                face(":left", left_inside),
                face(":right", right_inside),
            ],
            spec: Spec::Wall {
                seg: *seg,
                fp: *fp,
                base,
                height,
                cuts,
            },
        });
        let d = w.dir();
        for o in ops {
            let center = w.start + d * o.offset;
            let (bottom, top) = (base + o.sill, base + o.sill + o.height);
            let depth = FRAME_DEPTH.min(w.thickness);
            let mut part = |suffix: &str, part: Part, kind: ElementKind, material: &str| {
                let key = format!("opening:{}:{suffix}", o.id);
                specs.push(ElementSpec {
                    key: key.clone(),
                    entity: o.id.to_string(),
                    level: level.id,
                    outputs: vec![out(key, kind, material, None)],
                    spec: Spec::OpeningPart {
                        part,
                        center,
                        dir: d,
                        width: o.width,
                        depth,
                        bottom,
                        top,
                    },
                });
            };
            match o.kind {
                OpeningKind::Window => {
                    part("frame", Part::WindowFrame, ElementKind::Frame, frame_mat);
                    part(
                        "glass",
                        Part::WindowGlass,
                        ElementKind::Glass,
                        mats::DEFAULT_GLASS_MATERIAL,
                    );
                }
                OpeningKind::Door => {
                    part("frame", Part::DoorFrame, ElementKind::Frame, door_mat);
                    part("leaf", Part::DoorLeaf, ElementKind::DoorLeaf, door_mat);
                }
                OpeningKind::GarageDoor => {
                    part("frame", Part::DoorFrame, ElementKind::Frame, frame_mat);
                    part("leaf", Part::GarageLeaf, ElementKind::DoorLeaf, door_mat);
                }
                OpeningKind::Opening => {}
            }
        }
    }
    for c in doc.columns.values().filter(|c| c.level == level.id) {
        let key = format!("column:{}", c.id);
        specs.push(ElementSpec {
            key: key.clone(),
            entity: c.id.to_string(),
            level: level.id,
            outputs: vec![out(key, ElementKind::Column, c.material.clone(), None)],
            spec: Spec::Slab {
                poly: column_outline(c),
                cuts: vec![],
                bottom: base,
                top: base + c.height.unwrap_or(level.height),
            },
        });
    }
    for r in doc.roofs.values().filter(|r| r.level == level.id) {
        specs.push(roof_spec(doc, level, r));
    }
    for b in doc.balconies.values().filter(|b| b.level == level.id) {
        let poly = rect_outline(b.center, b.size, b.rotation);
        let key = format!("balcony:{}", b.id);
        let rails = balcony_rails(doc, b, &poly, base);
        specs.push(ElementSpec {
            key: key.clone(),
            entity: b.id.to_string(),
            level: level.id,
            outputs: vec![
                out(key.clone(), ElementKind::Balcony, b.material.clone(), None),
                out(
                    format!("{key}:railing"),
                    ElementKind::Railing,
                    "metal-black",
                    None,
                ),
            ],
            spec: Spec::Balcony {
                poly,
                bottom: base - b.thickness,
                top: base,
                rails,
            },
        });
    }
    for f in doc.furniture.values().filter(|f| f.level == level.id) {
        specs.push(crate::furnishing::furniture_spec(doc, level, f, assets));
    }
    for f in doc.fences.values().filter(|f| f.level == level.id) {
        specs.push(crate::furnishing::fence_spec(doc, level, f));
    }
    for s in doc.structures.values().filter(|s| s.level == level.id) {
        specs.push(crate::furnishing::structure_spec(doc, level, s));
    }
    let infos = crate::stairs::all_stairs(doc);
    for info in infos.iter().filter(|i| i.level == level.id) {
        let s = &doc.stairs[&info.id];
        let key = format!("stair:{}", s.id);
        specs.push(ElementSpec {
            key: key.clone(),
            entity: s.id.to_string(),
            level: level.id,
            outputs: vec![
                out(key.clone(), ElementKind::Stair, s.material.clone(), None),
                out(
                    format!("{key}:railing"),
                    ElementKind::Railing,
                    "metal-black",
                    None,
                ),
            ],
            spec: Spec::Stair {
                steps: info
                    .steps
                    .iter()
                    .map(|st| (st.poly.clone(), st.top))
                    .collect(),
                rails: info.rails.clone(),
                base,
            },
        });
    }
    // Stairwells: stairs arriving at this level cut its slab and floor;
    // stairs leaving this level cut its ceiling.
    let arriving: Vec<Vec<DVec2>> = infos
        .iter()
        .filter(|i| i.top_level == Some(level.id))
        .map(|i| i.outline.clone())
        .collect();
    let leaving: Vec<Vec<DVec2>> = infos
        .iter()
        .filter(|i| i.level == level.id && i.top_level.is_some())
        .map(|i| i.outline.clone())
        .collect();
    let overlapping = |poly: &[DVec2], cands: &[Vec<DVec2>]| -> Vec<Vec<DVec2>> {
        let (pmin, pmax) = polygon::bbox(poly);
        cands
            .iter()
            .filter(|c| {
                let (cmin, cmax) = polygon::bbox(c);
                cmax.x > pmin.x && cmin.x < pmax.x && cmax.y > pmin.y && cmin.y < pmax.y
            })
            .cloned()
            .collect()
    };
    for r in rooms {
        let g = &r.geometry;
        let mut slab_cuts = g.holes.clone();
        slab_cuts.extend(overlapping(&g.boundary, &arriving));
        let mut floor_cuts = g.inner_holes.clone();
        floor_cuts.extend(overlapping(&g.inner, &arriving));
        let mut ceiling_cuts = g.inner_holes.clone();
        ceiling_cuts.extend(overlapping(&g.inner, &leaving));
        let group = |prefix: &str| format!("{prefix}:{}", r.key);
        specs.push(ElementSpec {
            key: group("slab"),
            entity: r.key.clone(),
            level: level.id,
            outputs: vec![out(
                group("slab"),
                ElementKind::Slab,
                mats::DEFAULT_SLAB_MATERIAL,
                None,
            )],
            spec: Spec::Slab {
                poly: g.boundary.clone(),
                cuts: slab_cuts,
                bottom: base - level.slab_thickness.max(FINISH_THICKNESS * 2.0),
                top: base - FINISH_THICKNESS,
            },
        });
        specs.push(ElementSpec {
            key: group("floor"),
            entity: r.key.clone(),
            level: level.id,
            outputs: vec![out(
                group("floor"),
                ElementKind::Floor,
                r.floor_material.clone(),
                None,
            )],
            spec: Spec::Slab {
                poly: g.inner.clone(),
                cuts: floor_cuts,
                bottom: base - FINISH_THICKNESS,
                top: base,
            },
        });
        specs.push(ElementSpec {
            key: group("ceiling"),
            entity: r.key.clone(),
            level: level.id,
            outputs: vec![out(
                group("ceiling"),
                ElementKind::Ceiling,
                mats::DEFAULT_CEILING_MATERIAL,
                None,
            )],
            spec: Spec::Ceiling {
                poly: g.inner.clone(),
                cuts: ceiling_cuts,
                h: base + level.height - CEILING_GAP,
            },
        });
    }
    specs
}

/// Build meshes for specs in parallel. Empty meshes are kept so callers can
/// tell which output keys no longer exist.
pub fn build_all(specs: &[&ElementSpec]) -> Vec<Vec<SceneElement>> {
    specs.par_iter().map(|s| s.build()).collect()
}
