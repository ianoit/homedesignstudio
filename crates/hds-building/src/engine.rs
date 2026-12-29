//! Editing session: document + history + derived data + incremental scene.
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;

use hds_core::{execute, ChangeSet, Command, CoreError, CoreResult, Document, History, LevelId};

#[cfg(test)]
thread_local! {
    /// Test hook: make the next derived-data update panic once.
    static FAIL_AFTER_CHANGE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
use serde::{Deserialize, Serialize};

use crate::rooms::{rooms_for_level, Room};
use crate::scene::{build_all, level_specs, ScenePatch};

/// Everything the UI needs to render the current state.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    #[ts(type = "number")]
    pub revision: u64,
    pub document: Document,
    pub rooms: Vec<Room>,
    pub stairs: Vec<crate::stairs::StairInfo>,
    pub roofs: Vec<crate::scene::RoofInfo>,
    /// Plan symbols of furniture, fences, canopies and pergolas.
    pub items: Vec<crate::furnishing::PlanItem>,
    /// Lamps that are switched on.
    pub lights: Vec<crate::furnishing::LightInfo>,
    /// Imported models whose data is missing (items show as outlines).
    pub missing_assets: Vec<String>,
    /// Sun for the project's date, time and site.
    pub sun: crate::sun::SunInfo,
    /// Sun of each saved view that has its own time, by view id.
    #[ts(type = "Record<string, SunInfo>")]
    pub view_suns: BTreeMap<String, crate::sun::SunInfo>,
    pub can_undo: bool,
    pub can_redo: bool,
    pub undo_label: Option<String>,
    pub redo_label: Option<String>,
    pub dirty: bool,
    pub file_path: Option<String>,
}

/// Result of a state change.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct Update {
    pub snapshot: Snapshot,
    pub scene: ScenePatch,
}

pub struct Engine {
    doc: Document,
    history: History,
    revision: u64,
    dirty: bool,
    pub path: Option<PathBuf>,
    rooms: BTreeMap<LevelId, Vec<Room>>,
    /// Last emitted spec groups by group key.
    emitted: HashMap<String, Emitted>,
    /// Imported model data (by asset id) for `document.assets`.
    assets: crate::Assets,
    /// Group and resulting revision of the last [`Engine::batch`].
    last_batch: Option<(u64, u64)>,
}

/// Commands run together by [`Engine::batch`].
pub struct Batch<'a> {
    doc: &'a mut Document,
    done: ChangeSet,
}

impl Batch<'_> {
    pub fn document(&self) -> &Document {
        self.doc
    }

    /// Run one command. On error (or a bug) the document is as before it.
    pub fn execute(&mut self, cmd: Command) -> CoreResult<ChangeSet> {
        let label = cmd.label();
        let before = self.doc.clone();
        match catch_unwind(AssertUnwindSafe(|| execute(self.doc, cmd))) {
            Ok(r) => {
                let cs = r?;
                self.done.changes.extend(cs.changes.iter().cloned());
                Ok(cs)
            }
            Err(_) => {
                *self.doc = before;
                Err(CoreError::Internal(label))
            }
        }
    }

    /// Run several commands that only make sense together: when `f` fails,
    /// everything it did is taken back.
    pub fn all_or_nothing<T, E>(
        &mut self,
        f: impl FnOnce(&mut Self) -> Result<T, E>,
    ) -> Result<T, E> {
        let mark = self.done.changes.len();
        let r = f(self);
        if r.is_err() {
            let undo = ChangeSet {
                label: String::new(),
                changes: self.done.changes.split_off(mark),
            };
            undo.apply(self.doc, false);
        }
        r
    }
}

impl Engine {
    pub fn new(doc: Document, path: Option<PathBuf>) -> Self {
        let mut e = Self {
            doc,
            history: History::new(500),
            revision: 0,
            dirty: false,
            path,
            rooms: BTreeMap::new(),
            emitted: HashMap::new(),
            assets: crate::Assets::new(),
            last_batch: None,
        };
        e.recompute_rooms(None);
        e
    }

    /// Open a document together with its imported model data.
    pub fn with_assets(doc: Document, path: Option<PathBuf>, assets: crate::Assets) -> Self {
        let mut e = Self::new(doc, path);
        e.assets = assets;
        e
    }

    /// Make model data available (before placing it, or after loading).
    /// Items already using it are rebuilt on the next scene patch.
    pub fn insert_asset(&mut self, id: String, model: std::sync::Arc<hds_assets::Model>) {
        self.assets.insert(id, model);
    }
    pub fn assets(&self) -> &crate::Assets {
        &self.assets
    }
    /// Ids in `document.assets` whose model data is not loaded.
    pub fn missing_assets(&self) -> Vec<String> {
        self.doc
            .assets
            .keys()
            .filter(|k| !self.assets.contains_key(*k))
            .cloned()
            .collect()
    }

    pub fn document(&self) -> &Document {
        &self.doc
    }
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }
    pub fn mark_saved(&mut self, path: PathBuf) {
        self.dirty = false;
        self.path = Some(path);
    }
    pub fn touch_modified(&mut self) {
        self.doc.meta.modified_unix = hds_core::now_unix();
    }
    pub fn rooms(&self) -> impl Iterator<Item = &Room> {
        self.rooms.values().flatten()
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            revision: self.revision,
            document: self.doc.clone(),
            rooms: self.rooms().cloned().collect(),
            stairs: crate::stairs::all_stairs(&self.doc),
            roofs: self
                .doc
                .roofs
                .values()
                .map(|r| crate::scene::roof_info(&self.doc, r))
                .collect(),
            items: crate::furnishing::plan_items(&self.doc, &self.assets),
            lights: crate::furnishing::lights(&self.doc),
            missing_assets: self.missing_assets(),
            sun: crate::sun::sun(&self.doc.render),
            view_suns: self
                .doc
                .views
                .iter()
                .filter_map(|v| {
                    let time = v.time?;
                    let r = hds_core::RenderSettings {
                        time,
                        ..self.doc.render.clone()
                    };
                    Some((v.id.to_string(), crate::sun::sun(&r)))
                })
                .collect(),
            can_undo: self.history.can_undo(),
            can_redo: self.history.can_redo(),
            undo_label: self.history.undo_label().map(Into::into),
            redo_label: self.history.redo_label().map(Into::into),
            dirty: self.dirty,
            file_path: self.path.as_ref().map(|p| p.display().to_string()),
        }
    }

    /// Execute a command and return the incremental update.
    ///
    /// A bug (panic) inside the command leaves the document as it was; a
    /// bug while updating rooms or meshes afterwards triggers a full
    /// rebuild (see [`Engine::after_change_safe`]). Either way the session
    /// stays usable and the user's work is kept.
    pub fn execute(&mut self, cmd: Command) -> CoreResult<Update> {
        let label = cmd.label();
        let before = self.doc.clone();
        let cs = match catch_unwind(AssertUnwindSafe(|| execute(&mut self.doc, cmd))) {
            Ok(r) => r?,
            Err(_) => {
                self.doc = before;
                return Err(CoreError::Internal(label));
            }
        };
        let affected = cs.affected_levels(&before, &self.doc);
        self.history.push(cs);
        self.after_change_safe(affected, label)
    }

    /// Run several commands as one undo step called `label`. Batches of the
    /// same `group` that follow each other directly share a single step.
    /// Returns what `f` returned, and the update when anything changed.
    pub fn batch<R>(
        &mut self,
        label: &str,
        group: u64,
        f: impl FnOnce(&mut Batch) -> R,
    ) -> CoreResult<(R, Option<Update>)> {
        let before = self.doc.clone();
        let mut b = Batch {
            doc: &mut self.doc,
            done: ChangeSet {
                label: label.into(),
                changes: Vec::new(),
            },
        };
        let r = f(&mut b);
        let cs = b.done;
        if cs.is_empty() {
            return Ok((r, None));
        }
        let affected = cs.affected_levels(&before, &self.doc);
        if self.last_batch == Some((group, self.revision)) {
            self.history.join(cs);
        } else {
            self.history.push(cs);
        }
        let u = self.after_change_safe(affected, "Change several things")?;
        self.last_batch = Some((group, self.revision));
        Ok((r, Some(u)))
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn undo(&mut self) -> Option<Update> {
        let before = self.doc.clone();
        let cs = self.history.undo(&mut self.doc)?;
        self.after_history(&cs, &before, "Undo")
    }

    pub fn redo(&mut self) -> Option<Update> {
        let before = self.doc.clone();
        let cs = self.history.redo(&mut self.doc)?;
        self.after_history(&cs, &before, "Redo")
    }

    fn after_history(
        &mut self,
        cs: &ChangeSet,
        before: &Document,
        label: &'static str,
    ) -> Option<Update> {
        let affected = cs.affected_levels(before, &self.doc);
        self.after_change_safe(affected, label).ok()
    }

    /// Update derived data; if that panics, rebuild everything from the
    /// document (which is consistent) and send the client a full scene.
    fn after_change_safe(
        &mut self,
        affected: Option<BTreeSet<LevelId>>,
        label: &'static str,
    ) -> CoreResult<Update> {
        if let Ok(u) = catch_unwind(AssertUnwindSafe(|| self.after_change(affected))) {
            return Ok(u);
        }
        self.emitted.clear();
        self.rooms.clear();
        catch_unwind(AssertUnwindSafe(|| {
            self.recompute_rooms(None);
            let mut scene = self.scene_patch(None);
            scene.full = true;
            Update {
                snapshot: self.snapshot(),
                scene,
            }
        }))
        .map_err(|_| CoreError::Internal(label))
    }

    fn after_change(&mut self, affected: Option<BTreeSet<LevelId>>) -> Update {
        #[cfg(test)]
        if FAIL_AFTER_CHANGE.with(|f| f.replace(false)) {
            panic!("injected failure");
        }
        self.revision += 1;
        self.dirty = true;
        self.recompute_rooms(affected.as_ref());
        let scene = self.scene_patch(affected.as_ref());
        Update {
            snapshot: self.snapshot(),
            scene,
        }
    }

    fn recompute_rooms(&mut self, levels: Option<&BTreeSet<LevelId>>) {
        let ids: Vec<LevelId> = self.doc.levels.iter().map(|l| l.id).collect();
        self.rooms.retain(|k, _| ids.contains(k));
        for id in ids {
            if levels.is_none_or(|s| s.contains(&id)) {
                self.rooms.insert(id, rooms_for_level(&self.doc, id));
            }
        }
    }

    /// Full scene (client must reset). Resets the emitted cache.
    pub fn full_scene(&mut self) -> ScenePatch {
        self.emitted.clear();
        let mut p = self.scene_patch(None);
        p.full = true;
        p
    }

    fn scene_patch(&mut self, levels: Option<&BTreeSet<LevelId>>) -> ScenePatch {
        let in_scope = |l: &LevelId| levels.is_none_or(|s| s.contains(l));
        let mut specs = Vec::new();
        for level in self.doc.levels.iter().filter(|l| in_scope(&l.id)) {
            let rooms = self.rooms.get(&level.id).map(Vec::as_slice).unwrap_or(&[]);
            specs.extend(level_specs(&self.doc, level, rooms, &self.assets));
        }
        let mut present = std::collections::HashSet::new();
        let mut changed = Vec::new();
        for s in &specs {
            let h = s.content_hash();
            present.insert(s.key.clone());
            if self.emitted.get(&s.key).map(|e| e.hash) != Some(h) {
                changed.push((s, h));
            }
        }
        let level_ids: Vec<LevelId> = self.doc.levels.iter().map(|l| l.id).collect();
        let gone: Vec<String> = self
            .emitted
            .iter()
            .filter(|(k, e)| {
                (!level_ids.contains(&e.level) || in_scope(&e.level)) && !present.contains(*k)
            })
            .map(|(k, _)| k.clone())
            .collect();
        let mut removed: Vec<String> = Vec::new();
        for k in &gone {
            if let Some(e) = self.emitted.remove(k) {
                removed.extend(e.outputs);
            }
        }
        let refs: Vec<&crate::scene::ElementSpec> = changed.iter().map(|(s, _)| *s).collect();
        let built = build_all(&refs);
        let mut upserts = Vec::new();
        for ((spec, hash), elements) in changed.into_iter().zip(built) {
            let previous = self
                .emitted
                .remove(&spec.key)
                .map(|e| e.outputs)
                .unwrap_or_default();
            let mut outputs = Vec::new();
            for el in elements {
                if el.mesh.is_empty() {
                    continue;
                }
                outputs.push(el.key.clone());
                upserts.push(el);
            }
            // Outputs that existed before but are empty now must be removed.
            removed.extend(previous.into_iter().filter(|k| !outputs.contains(k)));
            self.emitted.insert(
                spec.key.clone(),
                Emitted {
                    level: spec.level,
                    hash,
                    outputs,
                },
            );
        }
        ScenePatch {
            full: false,
            upserts,
            removed,
        }
    }
}

/// What was last sent to the client for one spec group.
struct Emitted {
    level: LevelId,
    hash: u64,
    outputs: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use hds_core::{DVec2, OpeningKind, WallKind};

    fn v(x: f64, y: f64) -> DVec2 {
        DVec2::new(x, y)
    }

    fn house() -> (Engine, LevelId) {
        let doc = Document::new("Test");
        let l = doc.levels[0].id;
        let mut e = Engine::new(doc, None);
        e.full_scene();
        e.execute(Command::AddWalls {
            level: l,
            points: vec![v(0.0, 0.0), v(8.0, 0.0), v(8.0, 6.0), v(0.0, 6.0)],
            closed: true,
            kind: WallKind::Exterior,
            thickness: None,
        })
        .unwrap();
        e.execute(Command::AddWalls {
            level: l,
            points: vec![v(4.0, 0.0), v(4.0, 6.0)],
            closed: false,
            kind: WallKind::Interior,
            thickness: None,
        })
        .unwrap();
        (e, l)
    }

    #[test]
    fn plan_to_3d_generates_walls_floors_and_rooms() {
        let (mut e, _) = house();
        let snap = e.snapshot();
        assert_eq!(snap.rooms.len(), 2);
        let scene = e.full_scene();
        let walls = scene
            .upserts
            .iter()
            .filter(|x| {
                x.key.starts_with("wall:") && !x.key.contains(":left") && !x.key.contains(":right")
            })
            .count();
        let floors = scene
            .upserts
            .iter()
            .filter(|x| x.key.starts_with("floor:"))
            .count();
        assert_eq!(walls, 5);
        assert_eq!(floors, 2);
        // Walls are 3 m tall by default.
        let (_, max) = scene
            .upserts
            .iter()
            .find(|x| x.key.starts_with("wall:"))
            .unwrap()
            .mesh
            .bounds()
            .unwrap();
        assert!((max.y - 3.0).abs() < 1e-5);
    }

    #[test]
    fn a_batch_is_one_undo_step_and_failed_parts_leave_nothing() {
        let (mut e, l) = house();
        let start = e.document().clone();
        let sofa = |x| Command::AddFurniture {
            level: l,
            kind: hds_core::FurnitureKind::Sofa,
            position: v(x, 3.0),
            rotation: 0.0,
        };
        let ids = |d: &Document| d.furniture.keys().copied().collect::<Vec<_>>();
        let turn = |id, rotation| Command::UpdateFurniture {
            id,
            patch: hds_core::commands::FurniturePatch {
                rotation: Some(rotation),
                ..Default::default()
            },
        };
        // Two batches of one group; the same sofa is changed several times.
        e.batch("Design", 7, |b| {
            b.execute(sofa(2.0)).unwrap();
            let id = ids(b.document())[0];
            b.execute(turn(id, 90.0)).unwrap();
            let failed: Result<(), CoreError> = b.all_or_nothing(|b| {
                b.execute(turn(id, 45.0))?;
                b.execute(sofa(6.0))?;
                Err(CoreError::NoOp)
            });
            assert!(failed.is_err());
            assert_eq!(b.document().furniture.len(), 1);
            assert_eq!(b.document().furniture[&id].rotation, 90.0);
        })
        .unwrap()
        .1
        .unwrap();
        let id = ids(e.document())[0];
        e.batch("Design", 7, |b| b.execute(turn(id, 180.0)).map(|_| ()))
            .unwrap()
            .0
            .unwrap();
        let done = e.document().clone();
        let back = e.undo().unwrap();
        assert_eq!(*e.document(), start);
        assert_eq!(back.snapshot.redo_label.as_deref(), Some("Design"));
        e.redo().unwrap();
        assert_eq!(*e.document(), done);
        // Something else in between starts a new step.
        e.batch("Design", 7, |b| b.execute(turn(id, 270.0)).map(|_| ()))
            .unwrap()
            .0
            .unwrap();
        e.undo().unwrap();
        assert_eq!(*e.document(), done);
        // Nothing done: no update and no undo step.
        let (_, u) = e.batch("Design", 8, |_| ()).unwrap();
        assert!(u.is_none());
    }

    #[test]
    fn adding_a_window_only_updates_its_wall() {
        let (mut e, _) = house();
        let wall = e
            .document()
            .walls
            .values()
            .find(|w| w.kind == WallKind::Exterior && w.start.y == 0.0 && w.end.y == 0.0)
            .unwrap()
            .id;
        let up = e
            .execute(Command::AddOpening {
                wall,
                kind: OpeningKind::Window,
                offset: 1.0,
                width: None,
                height: None,
                sill: None,
            })
            .unwrap();
        let keys: Vec<&str> = up.scene.upserts.iter().map(|x| x.key.as_str()).collect();
        assert!(keys.contains(&format!("wall:{wall}").as_str()));
        // Core + two faces of that one wall, nothing else.
        assert_eq!(
            keys.iter().filter(|k| k.starts_with("wall:")).count(),
            3,
            "{keys:?}"
        );
        assert!(keys
            .iter()
            .filter(|k| k.starts_with("wall:"))
            .all(|k| k.contains(&wall.to_string())));
        assert!(keys.iter().any(|k| k.ends_with(":glass")));
        assert!(up.scene.removed.is_empty());
    }

    #[test]
    fn undo_removes_generated_elements() {
        let (mut e, _) = house();
        let up = e.undo().unwrap(); // remove interior wall
        assert_eq!(up.snapshot.rooms.len(), 1);
        assert!(up.scene.removed.iter().any(|k| k.starts_with("wall:")));
        assert!(
            up.scene
                .removed
                .iter()
                .filter(|k| k.starts_with("floor:"))
                .count()
                >= 1
        );
    }

    #[test]
    fn column_generates_prism_of_level_height() {
        let (mut e, l) = house();
        let up = e
            .execute(Command::AddColumn {
                level: l,
                position: v(2.0, 2.0),
                size: None,
                shape: hds_core::ColumnShape::Rectangular,
            })
            .unwrap();
        assert_eq!(up.scene.upserts.len(), 1);
        let (min, max) = up.scene.upserts[0].mesh.bounds().unwrap();
        assert!((max.y - 3.0).abs() < 1e-5 && min.y.abs() < 1e-5);
        assert!((max.x - min.x - 0.3).abs() < 1e-5);
    }

    #[test]
    fn exterior_faces_get_exterior_finish_automatically() {
        let (mut e, _) = house();
        let s = e.full_scene();
        let doc = e.document();
        // South exterior wall runs (0,0)->(8,0) or reversed; one face is inside.
        let ext = doc
            .walls
            .values()
            .find(|w| w.kind == WallKind::Exterior && w.start.y == 0.0 && w.end.y == 0.0)
            .unwrap();
        let faces: Vec<&str> = s
            .upserts
            .iter()
            .filter(|x| x.key.starts_with(&format!("wall:{}:", ext.id)))
            .map(|x| x.material.as_str())
            .collect();
        assert_eq!(faces.len(), 2);
        assert!(
            faces.contains(&"plaster-exterior") && faces.contains(&"paint-white"),
            "{faces:?}"
        );
        // Interior partition: both faces see rooms.
        let int = doc
            .walls
            .values()
            .find(|w| w.kind == WallKind::Interior)
            .unwrap();
        assert!(s
            .upserts
            .iter()
            .filter(|x| x.key.starts_with(&format!("wall:{}:", int.id)))
            .all(|x| x.material == "paint-white"));
    }

    #[test]
    fn stair_cuts_opening_in_floor_above() {
        let (mut e, l) = house();
        e.execute(Command::AddLevel {
            name: None,
            copy_from: Some(l),
        })
        .unwrap();
        let up = e.document().levels[1].id;
        let floor_area = |e: &mut Engine| -> f64 {
            let s = e.full_scene();
            s.upserts
                .iter()
                .filter(|x| x.level == up && x.key.starts_with("floor:"))
                .map(|x| {
                    let m = &x.mesh;
                    let p = |i: u32| {
                        let i = i as usize * 3;
                        hds_geometry::DVec3::new(
                            m.positions[i] as f64,
                            m.positions[i + 1] as f64,
                            m.positions[i + 2] as f64,
                        )
                    };
                    // Top faces only (normal +Y).
                    m.indices
                        .chunks(3)
                        .filter(|t| m.normals[t[0] as usize * 3 + 1] > 0.9)
                        .map(|t| (p(t[1]) - p(t[0])).cross(p(t[2]) - p(t[0])).length() * 0.5)
                        .sum::<f64>()
                })
                .sum()
        };
        let before = floor_area(&mut e);
        // Stair inside the left room (x 0..4, y 0..6): 1 m wide, 4.5 m long.
        let up_patch = e
            .execute(Command::AddStair {
                level: l,
                position: DVec2::new(1.0, 0.8),
                direction: 90.0,
                run: 4.5,
                width: Some(1.0),
            })
            .unwrap();
        assert!(up_patch
            .scene
            .upserts
            .iter()
            .any(|x| x.key.starts_with("stair:")));
        assert_eq!(up_patch.snapshot.stairs.len(), 1);
        let after = floor_area(&mut e);
        assert!((before - after - 4.5).abs() < 1e-3, "{before} -> {after}");
    }

    #[test]
    fn ceiling_stays_clear_of_the_slab_above() {
        let (mut e, l) = house();
        e.execute(Command::AddLevel {
            name: None,
            copy_from: Some(l),
        })
        .unwrap();
        let up = e.document().levels[1].id;
        let scene = e.full_scene();
        let heights = |level: LevelId, prefix: &str| -> Vec<f32> {
            let of = scene.upserts.iter();
            of.filter(|x| x.level == level && x.key.starts_with(prefix))
                .flat_map(|x| x.mesh.positions.chunks(3).map(|p| p[1]))
                .collect()
        };
        let ceiling = heights(l, "ceiling:");
        let slab = heights(up, "slab:");
        assert!(!ceiling.is_empty() && !slab.is_empty());
        let top = ceiling.iter().copied().fold(f32::MIN, f32::max);
        let underside = slab.iter().copied().fold(f32::MAX, f32::min);
        // Coplanar faces flicker; a gap over 2 cm would look wrong.
        let gap = underside - top;
        assert!((0.003..0.02).contains(&gap), "{top} / {underside}");
    }

    #[test]
    fn multi_level_elevation() {
        let (mut e, l) = house();
        e.execute(Command::AddLevel {
            name: None,
            copy_from: Some(l),
        })
        .unwrap();
        let s = e.full_scene();
        let upper = e.document().levels[1].id;
        let (min, _) = s
            .upserts
            .iter()
            .find(|x| x.level == upper && x.key.starts_with("wall:"))
            .unwrap()
            .mesh
            .bounds()
            .unwrap();
        assert!((min.y - 3.12).abs() < 1e-4, "{}", min.y);
        assert_eq!(e.snapshot().rooms.len(), 4);
    }

    #[test]
    fn auto_roof_sits_on_walls_and_covers_footprint() {
        let (mut e, l) = house();
        let up = e
            .execute(Command::AutoRoof {
                level: l,
                shape: hds_core::RoofShape::Gable,
            })
            .unwrap();
        let cover = up
            .scene
            .upserts
            .iter()
            .find(|x| x.key.starts_with("roof:") && !x.key.ends_with(":gables"))
            .unwrap();
        let (min, max) = cover.mesh.bounds().unwrap();
        // 8.15 x 6.15 outer faces + 0.5 overhang each side.
        assert!(
            (max.x - min.x - 9.15).abs() < 1e-4 && (max.z - min.z - 7.15).abs() < 1e-4,
            "{min:?} {max:?}"
        );
        // Eaves start below the wall top (3 m) and the ridge is above it.
        let k = 30f64.to_radians().tan();
        let drop = 0.12 / 30f64.to_radians().cos();
        assert!((max.y - (3.0 + 3.075 * k + drop)).abs() < 1e-4, "{}", max.y);
        // The underside rests on the wall top: lowest point is the eave, below 3 m.
        assert!((min.y - (3.0 - 0.5 * k)).abs() < 1e-4, "{}", min.y);
        let gables = up
            .scene
            .upserts
            .iter()
            .find(|x| x.key.ends_with(":gables"))
            .unwrap();
        assert_eq!(gables.material, "plaster-exterior");
        assert!(!gables.mesh.indices.is_empty());
    }

    #[test]
    fn rotated_roof_follows_rotation() {
        let (mut e, l) = house();
        e.execute(Command::AddRoof {
            level: l,
            center: v(0.0, 0.0),
            size: v(10.0, 4.0),
            rotation: 90.0,
            shape: hds_core::RoofShape::Flat,
        })
        .unwrap();
        let s = e.full_scene();
        let (min, max) = s
            .upserts
            .iter()
            .find(|x| x.key.starts_with("roof:") && !x.key.ends_with(":gables"))
            .unwrap()
            .mesh
            .bounds()
            .unwrap();
        // Rotated 90°: the 11 m length now runs along plan y (3D z).
        assert!(
            (max.z - min.z - 11.0).abs() < 1e-4 && (max.x - min.x - 5.0).abs() < 1e-4,
            "{min:?} {max:?}"
        );
    }

    #[test]
    fn balcony_railing_skips_edge_against_wall() {
        let (mut e, l) = house();
        // 3 x 1.5 balcony in front of the south wall (y = 0), outside.
        let up = e
            .execute(Command::AddBalcony {
                level: l,
                kind: hds_core::BalconyKind::Balcony,
                center: v(4.0, -0.075 - 0.75),
                size: v(3.0, 1.5),
                rotation: 0.0,
            })
            .unwrap();
        let rail = up
            .scene
            .upserts
            .iter()
            .find(|x| x.key.ends_with(":railing"))
            .unwrap_or_else(|| {
                panic!(
                    "{:?}",
                    up.scene
                        .upserts
                        .iter()
                        .map(|x| (&x.key, x.mesh.indices.len()))
                        .collect::<Vec<_>>()
                )
            });
        let (min, max) = rail.mesh.bounds().unwrap();
        // Rails stay away from the wall (y > -0.1 would be the wall face).
        assert!(max.z < -0.075 - 0.02 + 0.03, "{max:?}");
        assert!(min.z < -1.5 && (max.y - 1.0 - 0.02).abs() < 0.03);
        let terrace = e
            .execute(Command::AddBalcony {
                level: l,
                kind: hds_core::BalconyKind::Terrace,
                center: v(4.0, 8.0),
                size: v(3.0, 2.0),
                rotation: 0.0,
            })
            .unwrap();
        assert!(terrace
            .scene
            .upserts
            .iter()
            .any(|x| x.key.starts_with("balcony:")));
        assert!(
            !terrace
                .scene
                .upserts
                .iter()
                .any(|x| x.key.ends_with(":railing")),
            "terraces have no railing by default"
        );
    }

    #[test]
    fn facade_style_recolours_frames_and_walls() {
        let (mut e, _) = house();
        let wall = e
            .document()
            .walls
            .values()
            .find(|w| w.kind == WallKind::Exterior)
            .unwrap()
            .id;
        e.execute(Command::AddOpening {
            wall,
            kind: OpeningKind::GarageDoor,
            offset: 2.0,
            width: None,
            height: None,
            sill: None,
        })
        .unwrap();
        let up = e
            .execute(Command::ApplyFacadeStyle {
                style: hds_core::FacadeStyle::Industrial,
                roofs: true,
            })
            .unwrap();
        let frame = up
            .scene
            .upserts
            .iter()
            .find(|x| x.key.ends_with(":frame"))
            .unwrap();
        assert_eq!(frame.material, "metal-black");
        assert!(up.scene.upserts.iter().any(|x| x.material == "brick-red"));
        let leaf = up
            .scene
            .upserts
            .iter()
            .find(|x| x.key.ends_with(":leaf"))
            .unwrap();
        let (min, max) = leaf.mesh.bounds().unwrap();
        assert!(
            min.y.abs() < 1e-5 && (max.y - 2.15).abs() < 1e-4,
            "{min:?} {max:?}"
        );
    }

    #[test]
    fn auto_roof_on_l_shaped_house_follows_the_outline() {
        let doc = Document::new("L");
        let l = doc.levels[0].id;
        let mut e = Engine::new(doc, None);
        e.execute(Command::AddWalls {
            level: l,
            points: vec![
                v(0.0, 0.0),
                v(10.0, 0.0),
                v(10.0, 4.0),
                v(4.0, 4.0),
                v(4.0, 10.0),
                v(0.0, 10.0),
            ],
            closed: true,
            kind: WallKind::Exterior,
            thickness: None,
        })
        .unwrap();
        let up = e
            .execute(Command::AutoRoof {
                level: l,
                shape: hds_core::RoofShape::Hip,
            })
            .unwrap();
        let roof = up.snapshot.document.roofs.values().next().unwrap();
        let outline = roof.outline.as_ref().expect("L-shaped outline");
        assert_eq!(outline.len(), 6);
        let info = &up.snapshot.roofs[0];
        // Outline at the outer wall faces (0.15 m walls): L grown by 0.075.
        let area = hds_geometry::polygon::area(&info.walls);
        assert!((area - (10.15 * 4.15 + 4.15 * 6.0)).abs() < 1e-6, "{area}");
        // Ridges, hips and the valley are drawn.
        assert!(info.lines.len() >= 6, "{:?}", info.lines);
        // The 3D roof covers only the L (plus overhang), not its bounding box:
        // nothing above the empty corner of the bounding box.
        let cover = up
            .scene
            .upserts
            .iter()
            .find(|x| x.key == format!("roof:{}", roof.id))
            .unwrap();
        let p = &cover.mesh.positions;
        let in_notch = p.chunks(3).any(|q| q[0] > 5.0 && q[2] > 5.0);
        assert!(!in_notch);
    }

    #[test]
    fn turning_a_polygon_roof_keeps_its_footprint() {
        let doc = Document::new("L");
        let l = doc.levels[0].id;
        let mut e = Engine::new(doc, None);
        e.execute(Command::AddWalls {
            level: l,
            points: vec![
                v(0.0, 0.0),
                v(10.0, 0.0),
                v(10.0, 4.0),
                v(4.0, 4.0),
                v(4.0, 10.0),
                v(0.0, 10.0),
            ],
            closed: true,
            kind: WallKind::Exterior,
            thickness: None,
        })
        .unwrap();
        e.execute(Command::AutoRoof {
            level: l,
            shape: hds_core::RoofShape::Shed,
        })
        .unwrap();
        let before = e.snapshot().roofs[0].walls.clone();
        let id = e.document().roofs.keys().next().copied().unwrap();
        let up = e
            .execute(Command::UpdateRoof {
                id,
                patch: hds_core::commands::RoofPatch {
                    turn_ridge: true,
                    ..Default::default()
                },
            })
            .unwrap();
        let after = &up.snapshot.roofs[0].walls;
        assert_eq!(before.len(), after.len());
        for p in &before {
            assert!(
                after.iter().any(|q| q.distance(*p) < 1e-6),
                "{p:?} missing from {after:?}"
            );
        }
    }
}

#[cfg(test)]
mod recovery_tests {
    use super::*;
    use glam::DVec2;
    use hds_core::WallKind;

    #[test]
    fn a_failure_while_updating_rebuilds_everything_and_keeps_the_edit() {
        let doc = Document::new("t");
        let g = doc.levels[0].id;
        let mut e = Engine::new(doc, None);
        let v = DVec2::new;
        e.execute(Command::AddWalls {
            level: g,
            points: vec![v(0.0, 0.0), v(4.0, 0.0), v(4.0, 3.0), v(0.0, 3.0)],
            closed: true,
            kind: WallKind::Exterior,
            thickness: None,
        })
        .unwrap();
        FAIL_AFTER_CHANGE.with(|f| f.set(true));
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        let u = e.execute(Command::AddWalls {
            level: g,
            points: vec![v(2.0, 0.0), v(2.0, 3.0)],
            closed: false,
            kind: WallKind::Interior,
            thickness: None,
        });
        std::panic::set_hook(prev);
        let u = u.expect("recovered with a full rebuild");
        assert!(u.scene.full, "the client resets its scene");
        assert_eq!(
            u.snapshot.rooms.len(),
            2,
            "rooms recomputed from the document"
        );
        assert_eq!(e.document().walls.len(), 5);
        // History is intact: undo removes the interior wall.
        e.undo().unwrap();
        assert_eq!(e.document().walls.len(), 4);
    }
}
