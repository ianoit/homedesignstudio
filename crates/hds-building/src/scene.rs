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
use hds_core::{Column, ColumnShape, Document, Level, LevelId, OpeningKind};
use hds_geometry::mesh::Mesh;
use hds_geometry::polygon;
use hds_geometry::wall::{compute_footprints, extrude_wall_split, Footprint, OpeningCut, WallSeg};
use hds_geometry::{DVec2, DVec3};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::rooms::Room;

/// Thickness of the floor finish layer on top of the structural slab.
const FINISH_THICKNESS: f64 = 0.01;
const FRAME: f64 = 0.05;
const FRAME_DEPTH: f64 = 0.07;
const RAIL_SIZE: f64 = 0.04;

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
    Railing,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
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
    Wall { seg: WallSeg, fp: Footprint, base: f64, height: f64, cuts: Vec<OpeningCut> },
    /// `poly - cuts` extruded. Output: [prism].
    Slab { poly: Vec<DVec2>, cuts: Vec<Vec<DVec2>>, bottom: f64, top: f64 },
    /// Downward-facing `poly - cuts`. Output: [surface].
    Ceiling { poly: Vec<DVec2>, cuts: Vec<Vec<DVec2>>, h: f64 },
    /// Outputs: [steps, railing].
    Stair { steps: Vec<(Vec<DVec2>, f64)>, rails: Vec<(DVec3, DVec3)>, base: f64 },
    /// Output: [part].
    OpeningPart { part: Part, center: DVec2, dir: DVec2, width: f64, depth: f64, bottom: f64, top: f64 },
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
pub enum Part { WindowFrame, WindowGlass, DoorFrame, DoorLeaf }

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
        serde_json::to_string(self).expect("spec serialises").hash(&mut h);
        h.finish()
    }

    /// Build all output meshes (one geometry evaluation per group).
    pub fn build(&self) -> Vec<SceneElement> {
        let meshes: Vec<Mesh> = match &self.spec {
            Spec::Wall { seg, fp, base, height, cuts } => {
                let (mut l, mut r, mut core) = (Mesh::default(), Mesh::default(), Mesh::default());
                extrude_wall_split(seg, fp, *base, *height, cuts, &mut l, &mut r, &mut core);
                vec![core, l, r]
            }
            Spec::Slab { poly, cuts, bottom, top } => {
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
            Spec::OpeningPart { part, center, dir, width, depth, bottom, top } => {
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

fn out(key: String, kind: ElementKind, material: impl Into<String>, color: Option<String>) -> Output {
    Output { key, kind, material: material.into(), color }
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
    let mut specs = Vec::new();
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
        // The colour override is an interior paint colour.
        let face = |suffix: &str, inside: bool| {
            if inside {
                out(format!("wall:{}{suffix}", w.id), ElementKind::Wall, w.material.clone(), w.color.clone())
            } else {
                out(format!("wall:{}{suffix}", w.id), ElementKind::Wall, exterior.clone(), None)
            }
        };
        specs.push(ElementSpec {
            key: format!("wall:{}", w.id),
            entity: w.id.to_string(),
            level: level.id,
            outputs: vec![face("", true), face(":left", left_inside), face(":right", right_inside)],
            spec: Spec::Wall { seg: *seg, fp: *fp, base, height, cuts },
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
                    spec: Spec::OpeningPart { part, center, dir: d, width: o.width, depth, bottom, top },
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
        let key = format!("column:{}", c.id);
        specs.push(ElementSpec {
            key: key.clone(),
            entity: c.id.to_string(),
            level: level.id,
            outputs: vec![out(key, ElementKind::Column, c.material.clone(), None)],
            spec: Spec::Slab { poly: column_outline(c), cuts: vec![], bottom: base, top: base + c.height.unwrap_or(level.height) },
        });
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
                out(format!("{key}:railing"), ElementKind::Railing, "metal-black", None),
            ],
            spec: Spec::Stair { steps: info.steps.iter().map(|st| (st.poly.clone(), st.top)).collect(), rails: info.rails.clone(), base },
        });
    }
    // Stairwells: stairs arriving at this level cut its slab and floor;
    // stairs leaving this level cut its ceiling.
    let arriving: Vec<Vec<DVec2>> = infos.iter().filter(|i| i.top_level == Some(level.id)).map(|i| i.outline.clone()).collect();
    let leaving: Vec<Vec<DVec2>> = infos.iter().filter(|i| i.level == level.id && i.top_level.is_some()).map(|i| i.outline.clone()).collect();
    let overlapping = |poly: &[DVec2], cands: &[Vec<DVec2>]| -> Vec<Vec<DVec2>> {
        let (pmin, pmax) = polygon::bbox(poly);
        cands.iter().filter(|c| {
            let (cmin, cmax) = polygon::bbox(c);
            cmax.x > pmin.x && cmin.x < pmax.x && cmax.y > pmin.y && cmin.y < pmax.y
        }).cloned().collect()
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
            outputs: vec![out(group("slab"), ElementKind::Slab, mats::DEFAULT_SLAB_MATERIAL, None)],
            spec: Spec::Slab { poly: g.boundary.clone(), cuts: slab_cuts, bottom: base - level.slab_thickness.max(FINISH_THICKNESS * 2.0), top: base - FINISH_THICKNESS },
        });
        specs.push(ElementSpec {
            key: group("floor"),
            entity: r.key.clone(),
            level: level.id,
            outputs: vec![out(group("floor"), ElementKind::Floor, r.floor_material.clone(), None)],
            spec: Spec::Slab { poly: g.inner.clone(), cuts: floor_cuts, bottom: base - FINISH_THICKNESS, top: base },
        });
        specs.push(ElementSpec {
            key: group("ceiling"),
            entity: r.key.clone(),
            level: level.id,
            outputs: vec![out(group("ceiling"), ElementKind::Ceiling, mats::DEFAULT_CEILING_MATERIAL, None)],
            spec: Spec::Ceiling { poly: g.inner.clone(), cuts: ceiling_cuts, h: base + level.height },
        });
    }
    specs
}

/// Build meshes for specs in parallel. Empty meshes are kept so callers can
/// tell which output keys no longer exist.
pub fn build_all(specs: &[&ElementSpec]) -> Vec<Vec<SceneElement>> {
    specs.par_iter().map(|s| s.build()).collect()
}
