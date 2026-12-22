//! 3D scene generation from the parametric model.
//!
//! Generation is split into two steps:
//! 1. Build lightweight, serialisable *specs* for every element on a level
//!    (cheap: joins and parameters only).
//! 2. Hash each spec and build meshes only for specs whose hash changed.
//!
//! This makes edits incremental: moving one wall re-meshes that wall, its
//! neighbours (their mitres change) and the rooms touching it — nothing else.
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use hds_core::materials as mats;
use hds_core::{Column, ColumnShape, Document, Level, LevelId, OpeningKind};
use hds_geometry::mesh::Mesh;
use hds_geometry::polygon;
use hds_geometry::wall::{compute_footprints, extrude_wall_split, Footprint, OpeningCut, WallSeg};
use hds_geometry::DVec2;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::rooms::Room;

/// Thickness of the floor finish layer on top of the structural slab.
const FINISH_THICKNESS: f64 = 0.01;
const FRAME: f64 = 0.05;
const FRAME_DEPTH: f64 = 0.07;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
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
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SceneElement {
    /// Unique key, e.g. `wall:<id>` or `opening:<id>:glass`.
    pub key: String,
    pub kind: ElementKind,
    /// Id of the model entity this mesh represents (for picking).
    pub entity: String,
    pub level: LevelId,
    pub material: String,
    pub color: Option<String>,
    pub mesh: Mesh,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScenePatch {
    /// When true the client must drop everything it has before applying.
    pub full: bool,
    pub upserts: Vec<SceneElement>,
    pub removed: Vec<String>,
}

/// Pure description of an element; hashing it detects changes.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "t")]
pub enum Spec {
    /// One part of a wall: `Core` (top/bottom/caps/reveals), `Left` or `Right` face.
    Wall { part: WallPart, seg: WallSeg, fp: Footprint, base: f64, height: f64, cuts: Vec<OpeningCut> },
    Slab { poly: Vec<DVec2>, holes: Vec<Vec<DVec2>>, bottom: f64, top: f64 },
    Ceiling { poly: Vec<DVec2>, holes: Vec<Vec<DVec2>>, h: f64 },
    Steps { steps: Vec<(Vec<DVec2>, f64)>, base: f64 },
    OpeningPart { part: Part, center: DVec2, dir: DVec2, width: f64, depth: f64, bottom: f64, top: f64, flip: bool },
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
pub enum WallPart { Core, Left, Right }

#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
pub enum Part { WindowFrame, WindowGlass, DoorFrame, DoorLeaf }

#[derive(Debug, Clone, Serialize)]
pub struct ElementSpec {
    pub key: String,
    pub kind: ElementKind,
    pub entity: String,
    pub level: LevelId,
    pub material: String,
    pub color: Option<String>,
    pub spec: Spec,
}

impl ElementSpec {
    pub fn content_hash(&self) -> u64 {
        let mut h = DefaultHasher::new();
        serde_json::to_string(self).expect("spec serialises").hash(&mut h);
        h.finish()
    }

    pub fn build(&self) -> SceneElement {
        let mut mesh = Mesh::default();
        match &self.spec {
            Spec::Wall { part, seg, fp, base, height, cuts } => {
                let (mut l, mut r, mut core) = (Mesh::default(), Mesh::default(), Mesh::default());
                extrude_wall_split(seg, fp, *base, *height, cuts, &mut l, &mut r, &mut core);
                mesh = match part { WallPart::Core => core, WallPart::Left => l, WallPart::Right => r };
            }
            Spec::Slab { poly, holes, bottom, top } => mesh.add_prism_with_holes(poly, holes, *bottom, *top),
            Spec::Ceiling { poly, holes, h } => {
                let merged = hds_geometry::triangulate::bridge_holes(poly, holes);
                mesh.add_horizontal_polygon(&merged, *h, false)
            }
            Spec::Steps { steps, base } => {
                for (poly, top) in steps {
                    mesh.add_prism(poly, *base, base + top);
                }
            }
            Spec::OpeningPart { part, center, dir, width, depth, bottom, top, flip: _ } => {
                build_opening_part(&mut mesh, *part, *center, *dir, *width, *depth, *bottom, *top)
            }
        }
        SceneElement {
            key: self.key.clone(),
            kind: self.kind,
            entity: self.entity.clone(),
            level: self.level,
            material: self.material.clone(),
            color: self.color.clone(),
            mesh,
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn build_opening_part(m: &mut Mesh, part: Part, c: DVec2, d: DVec2, w: f64, depth: f64, bottom: f64, top: f64) {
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
        ColumnShape::Rectangular => [(-hx, -hy), (hx, -hy), (hx, hy), (-hx, hy)].iter().map(|&(x, y)| rot(DVec2::new(x, y))).collect(),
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
            rooms.iter().any(|r| polygon::contains_point(&r.geometry.boundary, p))
        });
    }
    out
}

/// Build all element specs for one level.
pub fn level_specs(doc: &Document, level: &Level, rooms: &[Room]) -> Vec<ElementSpec> {
    let mut out = Vec::new();
    let walls: Vec<_> = doc.walls_on(level.id).collect();
    let segs: Vec<WallSeg> = walls.iter().map(|w| WallSeg { start: w.start, end: w.end, thickness: w.thickness }).collect();
    let fps = compute_footprints(&segs, hds_core::commands::NODE_MERGE_DISTANCE);
    let base = level.elevation;
    for ((w, seg), fp) in walls.iter().zip(&segs).zip(&fps) {
        let height = w.effective_height(level);
        let ops: Vec<_> = doc.openings_on_wall(w.id).collect();
        let cuts: Vec<OpeningCut> = ops.iter().map(|o| OpeningCut { center: o.offset, width: o.width, sill: o.sill, height: o.height }).collect();
        let exterior = w.exterior_material.clone().unwrap_or_else(|| doc.settings.default_exterior_material.clone());
        let [left_inside, right_inside] = side_faces_room(seg, rooms);
        for (part, suffix, inside) in [(WallPart::Core, "", true), (WallPart::Left, ":left", left_inside), (WallPart::Right, ":right", right_inside)] {
            out.push(ElementSpec {
                key: format!("wall:{}{suffix}", w.id),
                kind: ElementKind::Wall,
                entity: w.id.to_string(),
                level: level.id,
                material: if inside { w.material.clone() } else { exterior.clone() },
                // The colour override is an interior paint colour.
                color: if inside { w.color.clone() } else { None },
                spec: Spec::Wall { part, seg: *seg, fp: *fp, base, height, cuts: cuts.clone() },
            });
        }
        let d = w.dir();
        for o in ops {
            let center = w.start + d * o.offset;
            let (bottom, top) = (base + o.sill, base + o.sill + o.height);
            let depth = FRAME_DEPTH.min(w.thickness);
            let mut part = |suffix: &str, part: Part, kind: ElementKind, material: &str| {
                out.push(ElementSpec {
                    key: format!("opening:{}:{suffix}", o.id),
                    kind,
                    entity: o.id.to_string(),
                    level: level.id,
                    material: material.into(),
                    color: None,
                    spec: Spec::OpeningPart { part, center, dir: d, width: o.width, depth, bottom, top, flip: o.flip },
                });
            };
            match o.kind {
                OpeningKind::Window => {
                    part("frame", Part::WindowFrame, ElementKind::Frame, mats::DEFAULT_FRAME_MATERIAL);
                    part("glass", Part::WindowGlass, ElementKind::Glass, mats::DEFAULT_GLASS_MATERIAL);
                }
                OpeningKind::Door => {
                    part("frame", Part::DoorFrame, ElementKind::Frame, mats::DEFAULT_DOOR_MATERIAL);
                    part("leaf", Part::DoorLeaf, ElementKind::DoorLeaf, mats::DEFAULT_DOOR_MATERIAL);
                }
                OpeningKind::Opening => {}
            }
        }
    }
    for c in doc.columns.values().filter(|c| c.level == level.id) {
        out.push(ElementSpec {
            key: format!("column:{}", c.id),
            kind: ElementKind::Column,
            entity: c.id.to_string(),
            level: level.id,
            material: c.material.clone(),
            color: None,
            spec: Spec::Slab { poly: column_outline(c), holes: vec![], bottom: base, top: base + c.height.unwrap_or(level.height) },
        });
    }
    // Stairs starting on this level.
    for s in doc.stairs.values().filter(|s| s.level == level.id) {
        let info = crate::stairs::layout(doc, s);
        out.push(ElementSpec {
            key: format!("stair:{}", s.id),
            kind: ElementKind::Stair,
            entity: s.id.to_string(),
            level: level.id,
            material: s.material.clone(),
            color: None,
            spec: Spec::Steps { steps: info.steps.into_iter().map(|st| (st.poly, st.top)).collect(), base },
        });
    }
    // Stairwell openings: stairs arriving at this level cut the slab/floor,
    // stairs leaving this level cut its ceiling.
    let arriving: Vec<Vec<DVec2>> = doc.stairs.values()
        .map(|s| crate::stairs::layout(doc, s))
        .filter(|i| i.top_level == Some(level.id))
        .map(|i| i.outline)
        .collect();
    let leaving: Vec<Vec<DVec2>> = doc.stairs.values()
        .filter(|s| s.level == level.id)
        .map(|s| crate::stairs::layout(doc, s))
        .filter(|i| i.top_level.is_some())
        .map(|i| i.outline)
        .collect();
    let holes_in = |poly: &[DVec2], cands: &[Vec<DVec2>]| -> Vec<Vec<DVec2>> {
        cands.iter().filter(|h| h.iter().all(|p| polygon::contains_point(poly, *p))).cloned().collect()
    };
    for r in rooms {
        let g = &r.geometry;
        out.push(ElementSpec {
            key: format!("slab:{}", r.key),
            kind: ElementKind::Slab,
            entity: r.key.clone(),
            level: level.id,
            material: mats::DEFAULT_SLAB_MATERIAL.into(),
            color: None,
            spec: Spec::Slab { poly: g.boundary.clone(), holes: holes_in(&g.boundary, &arriving), bottom: base - level.slab_thickness.max(FINISH_THICKNESS * 2.0), top: base - FINISH_THICKNESS },
        });
        out.push(ElementSpec {
            key: format!("floor:{}", r.key),
            kind: ElementKind::Floor,
            entity: r.key.clone(),
            level: level.id,
            material: r.floor_material.clone(),
            color: None,
            spec: Spec::Slab { poly: g.inner.clone(), holes: holes_in(&g.inner, &arriving), bottom: base - FINISH_THICKNESS, top: base },
        });
        out.push(ElementSpec {
            key: format!("ceiling:{}", r.key),
            kind: ElementKind::Ceiling,
            entity: r.key.clone(),
            level: level.id,
            material: mats::DEFAULT_CEILING_MATERIAL.into(),
            color: None,
            spec: Spec::Ceiling { poly: g.inner.clone(), holes: holes_in(&g.inner, &leaving), h: base + level.height },
        });
    }
    out
}

/// Build meshes for specs in parallel.
pub fn build_all(specs: &[&ElementSpec]) -> Vec<SceneElement> {
    specs.par_iter().map(|s| s.build()).filter(|e| !e.mesh.is_empty()).collect()
}
