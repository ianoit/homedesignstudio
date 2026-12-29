//! Transactions: record per-entity before/after states while a command runs.
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::ids::*;
use crate::model::*;

/// One entity's state transition. `None` means "does not exist".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "entity",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Change {
    Wall {
        id: WallId,
        before: Option<Wall>,
        after: Option<Wall>,
    },
    Opening {
        id: OpeningId,
        before: Option<Opening>,
        after: Option<Opening>,
    },
    RoomTag {
        id: RoomTagId,
        before: Option<RoomTag>,
        after: Option<RoomTag>,
    },
    Column {
        id: ColumnId,
        before: Option<Column>,
        after: Option<Column>,
    },
    Annotation {
        id: AnnotationId,
        before: Option<Annotation>,
        after: Option<Annotation>,
    },
    Stair {
        id: StairId,
        before: Option<Stair>,
        after: Option<Stair>,
    },
    Roof {
        id: RoofId,
        before: Option<Roof>,
        after: Option<Roof>,
    },
    Balcony {
        id: BalconyId,
        before: Option<Balcony>,
        after: Option<Balcony>,
    },
    Furniture {
        id: FurnitureId,
        before: Option<Furniture>,
        after: Option<Furniture>,
    },
    Fence {
        id: FenceId,
        before: Option<Fence>,
        after: Option<Fence>,
    },
    Structure {
        id: StructureId,
        before: Option<Structure>,
        after: Option<Structure>,
    },
    Material {
        id: String,
        before: Option<Material>,
        after: Option<Material>,
    },
    Asset {
        id: String,
        before: Option<ProjectAsset>,
        after: Option<ProjectAsset>,
    },
    Levels {
        before: Vec<Level>,
        after: Vec<Level>,
    },
    Meta {
        before: ProjectMeta,
        after: ProjectMeta,
    },
    Settings {
        before: Settings,
        after: Settings,
    },
    /// Sun, sky and quality settings (draw nothing in the model).
    Render {
        before: RenderSettings,
        after: RenderSettings,
    },
    Views {
        before: Vec<SavedView>,
        after: Vec<SavedView>,
    },
}

/// The result of one command: an atomic, invertible set of changes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeSet {
    pub label: String,
    pub changes: Vec<Change>,
}

impl ChangeSet {
    pub fn is_empty(&self) -> bool {
        self.changes.is_empty()
    }

    /// Apply the `after` (forward) or `before` (backward) side to the document.
    pub fn apply(&self, doc: &mut Document, forward: bool) {
        fn pick<T: Clone>(b: &Option<T>, a: &Option<T>, fwd: bool) -> Option<T> {
            if fwd {
                a.clone()
            } else {
                b.clone()
            }
        }
        // A set may touch an entity more than once (several commands joined
        // into one undo step), so going back walks the changes in reverse.
        let mut order: Vec<&Change> = self.changes.iter().collect();
        if !forward {
            order.reverse();
        }
        for c in order {
            match c {
                Change::Wall { id, before, after } => {
                    set(&mut doc.walls, *id, pick(before, after, forward))
                }
                Change::Opening { id, before, after } => {
                    set(&mut doc.openings, *id, pick(before, after, forward))
                }
                Change::RoomTag { id, before, after } => {
                    set(&mut doc.room_tags, *id, pick(before, after, forward))
                }
                Change::Column { id, before, after } => {
                    set(&mut doc.columns, *id, pick(before, after, forward))
                }
                Change::Annotation { id, before, after } => {
                    set(&mut doc.annotations, *id, pick(before, after, forward))
                }
                Change::Stair { id, before, after } => {
                    set(&mut doc.stairs, *id, pick(before, after, forward))
                }
                Change::Roof { id, before, after } => {
                    set(&mut doc.roofs, *id, pick(before, after, forward))
                }
                Change::Balcony { id, before, after } => {
                    set(&mut doc.balconies, *id, pick(before, after, forward))
                }
                Change::Furniture { id, before, after } => {
                    set(&mut doc.furniture, *id, pick(before, after, forward))
                }
                Change::Fence { id, before, after } => {
                    set(&mut doc.fences, *id, pick(before, after, forward))
                }
                Change::Structure { id, before, after } => {
                    set(&mut doc.structures, *id, pick(before, after, forward))
                }
                Change::Material { id, before, after } => {
                    set(&mut doc.materials, id.clone(), pick(before, after, forward))
                }
                Change::Asset { id, before, after } => {
                    set(&mut doc.assets, id.clone(), pick(before, after, forward))
                }
                Change::Levels { before, after } => {
                    doc.levels = if forward {
                        after.clone()
                    } else {
                        before.clone()
                    }
                }
                Change::Meta { before, after } => {
                    doc.meta = if forward {
                        after.clone()
                    } else {
                        before.clone()
                    }
                }
                Change::Settings { before, after } => {
                    doc.settings = if forward {
                        after.clone()
                    } else {
                        before.clone()
                    }
                }
                Change::Render { before, after } => {
                    doc.render = if forward {
                        after.clone()
                    } else {
                        before.clone()
                    }
                }
                Change::Views { before, after } => {
                    doc.views = if forward {
                        after.clone()
                    } else {
                        before.clone()
                    }
                }
            }
        }
    }

    /// Levels whose derived data (rooms, meshes) may be affected. `None`
    /// means "everything" (level stack or settings changed).
    pub fn affected_levels(
        &self,
        doc_before: &Document,
        doc_after: &Document,
    ) -> Option<BTreeSet<LevelId>> {
        let mut out = BTreeSet::new();
        for c in &self.changes {
            match c {
                Change::Wall { before, after, .. } => {
                    out.extend(before.iter().chain(after.iter()).map(|w| w.level));
                }
                Change::Opening { before, after, .. } => {
                    for o in before.iter().chain(after.iter()) {
                        for d in [doc_before, doc_after] {
                            if let Some(l) = d.level_of_opening(o) {
                                out.insert(l);
                            }
                        }
                    }
                }
                Change::RoomTag { before, after, .. } => {
                    out.extend(before.iter().chain(after.iter()).map(|t| t.level))
                }
                Change::Column { before, after, .. } => {
                    out.extend(before.iter().chain(after.iter()).map(|c| c.level))
                }
                Change::Annotation { before, after, .. } => {
                    out.extend(before.iter().chain(after.iter()).map(|a| a.level))
                }
                Change::Roof { before, after, .. } => {
                    out.extend(before.iter().chain(after.iter()).map(|r| r.level))
                }
                Change::Balcony { before, after, .. } => {
                    out.extend(before.iter().chain(after.iter()).map(|b| b.level))
                }
                Change::Furniture { before, after, .. } => {
                    out.extend(before.iter().chain(after.iter()).map(|f| f.level))
                }
                Change::Fence { before, after, .. } => {
                    out.extend(before.iter().chain(after.iter()).map(|f| f.level))
                }
                Change::Structure { before, after, .. } => {
                    out.extend(before.iter().chain(after.iter()).map(|s| s.level))
                }
                // Instances carry their own changes; metadata alone draws nothing.
                Change::Meta { .. }
                | Change::Asset { .. }
                | Change::Render { .. }
                | Change::Views { .. } => {}
                // Stairs cut openings into the floor above, so they can affect
                // any level; regenerate all (hashing keeps rebuilds minimal).
                Change::Levels { .. }
                | Change::Settings { .. }
                | Change::Material { .. }
                | Change::Stair { .. } => return None,
            }
        }
        Some(out)
    }
}

fn set<K: Ord, V>(map: &mut BTreeMap<K, V>, k: K, v: Option<V>) {
    match v {
        Some(v) => {
            map.insert(k, v);
        }
        None => {
            map.remove(&k);
        }
    }
}

/// Mutable view of a document that records original states on first touch.
pub struct Editor<'a> {
    pub doc: &'a mut Document,
    walls: BTreeMap<WallId, Option<Wall>>,
    openings: BTreeMap<OpeningId, Option<Opening>>,
    tags: BTreeMap<RoomTagId, Option<RoomTag>>,
    columns: BTreeMap<ColumnId, Option<Column>>,
    annotations: BTreeMap<AnnotationId, Option<Annotation>>,
    stairs: BTreeMap<StairId, Option<Stair>>,
    roofs: BTreeMap<RoofId, Option<Roof>>,
    balconies: BTreeMap<BalconyId, Option<Balcony>>,
    furniture: BTreeMap<FurnitureId, Option<Furniture>>,
    fences: BTreeMap<FenceId, Option<Fence>>,
    structures: BTreeMap<StructureId, Option<Structure>>,
    materials: BTreeMap<String, Option<Material>>,
    assets: BTreeMap<String, Option<ProjectAsset>>,
    levels: Option<Vec<Level>>,
    meta: Option<ProjectMeta>,
    settings: Option<Settings>,
    render: Option<RenderSettings>,
    views: Option<Vec<SavedView>>,
}

impl<'a> Editor<'a> {
    /// Floors whose walls this command added, changed or removed so far.
    pub fn touched_wall_levels(&self) -> BTreeSet<LevelId> {
        let mut out = BTreeSet::new();
        for (id, before) in &self.walls {
            if let Some(w) = before {
                out.insert(w.level);
            }
            if let Some(w) = self.doc.walls.get(id) {
                out.insert(w.level);
            }
        }
        out
    }

    pub fn new(doc: &'a mut Document) -> Self {
        Self {
            doc,
            walls: BTreeMap::new(),
            openings: BTreeMap::new(),
            tags: BTreeMap::new(),
            columns: BTreeMap::new(),
            annotations: BTreeMap::new(),
            stairs: BTreeMap::new(),
            roofs: BTreeMap::new(),
            balconies: BTreeMap::new(),
            furniture: BTreeMap::new(),
            fences: BTreeMap::new(),
            structures: BTreeMap::new(),
            materials: BTreeMap::new(),
            assets: BTreeMap::new(),
            levels: None,
            meta: None,
            settings: None,
            render: None,
            views: None,
        }
    }

    pub fn put_wall(&mut self, w: Wall) {
        let prev = self.doc.walls.get(&w.id).cloned();
        self.walls.entry(w.id).or_insert(prev);
        self.doc.walls.insert(w.id, w);
    }
    pub fn remove_wall(&mut self, id: WallId) {
        let prev = self.doc.walls.remove(&id);
        self.walls.entry(id).or_insert(prev);
    }
    pub fn put_opening(&mut self, o: Opening) {
        let prev = self.doc.openings.get(&o.id).cloned();
        self.openings.entry(o.id).or_insert(prev);
        self.doc.openings.insert(o.id, o);
    }
    pub fn remove_opening(&mut self, id: OpeningId) {
        let prev = self.doc.openings.remove(&id);
        self.openings.entry(id).or_insert(prev);
    }
    pub fn put_tag(&mut self, t: RoomTag) {
        let prev = self.doc.room_tags.get(&t.id).cloned();
        self.tags.entry(t.id).or_insert(prev);
        self.doc.room_tags.insert(t.id, t);
    }
    pub fn remove_tag(&mut self, id: RoomTagId) {
        let prev = self.doc.room_tags.remove(&id);
        self.tags.entry(id).or_insert(prev);
    }
    pub fn put_column(&mut self, c: Column) {
        let prev = self.doc.columns.get(&c.id).cloned();
        self.columns.entry(c.id).or_insert(prev);
        self.doc.columns.insert(c.id, c);
    }
    pub fn remove_column(&mut self, id: ColumnId) {
        let prev = self.doc.columns.remove(&id);
        self.columns.entry(id).or_insert(prev);
    }
    pub fn put_annotation(&mut self, a: Annotation) {
        let prev = self.doc.annotations.get(&a.id).cloned();
        self.annotations.entry(a.id).or_insert(prev);
        self.doc.annotations.insert(a.id, a);
    }
    pub fn remove_annotation(&mut self, id: AnnotationId) {
        let prev = self.doc.annotations.remove(&id);
        self.annotations.entry(id).or_insert(prev);
    }
    pub fn put_stair(&mut self, s: Stair) {
        let prev = self.doc.stairs.get(&s.id).cloned();
        self.stairs.entry(s.id).or_insert(prev);
        self.doc.stairs.insert(s.id, s);
    }
    pub fn remove_stair(&mut self, id: StairId) {
        let prev = self.doc.stairs.remove(&id);
        self.stairs.entry(id).or_insert(prev);
    }
    pub fn put_roof(&mut self, r: Roof) {
        let prev = self.doc.roofs.get(&r.id).cloned();
        self.roofs.entry(r.id).or_insert(prev);
        self.doc.roofs.insert(r.id, r);
    }
    pub fn remove_roof(&mut self, id: RoofId) {
        let prev = self.doc.roofs.remove(&id);
        self.roofs.entry(id).or_insert(prev);
    }
    pub fn put_balcony(&mut self, b: Balcony) {
        let prev = self.doc.balconies.get(&b.id).cloned();
        self.balconies.entry(b.id).or_insert(prev);
        self.doc.balconies.insert(b.id, b);
    }
    pub fn remove_balcony(&mut self, id: BalconyId) {
        let prev = self.doc.balconies.remove(&id);
        self.balconies.entry(id).or_insert(prev);
    }
    pub fn put_furniture(&mut self, f: Furniture) {
        let prev = self.doc.furniture.get(&f.id).cloned();
        self.furniture.entry(f.id).or_insert(prev);
        self.doc.furniture.insert(f.id, f);
    }
    pub fn remove_furniture(&mut self, id: FurnitureId) {
        let prev = self.doc.furniture.remove(&id);
        self.furniture.entry(id).or_insert(prev);
    }
    pub fn put_fence(&mut self, f: Fence) {
        let prev = self.doc.fences.get(&f.id).cloned();
        self.fences.entry(f.id).or_insert(prev);
        self.doc.fences.insert(f.id, f);
    }
    pub fn remove_fence(&mut self, id: FenceId) {
        let prev = self.doc.fences.remove(&id);
        self.fences.entry(id).or_insert(prev);
    }
    pub fn put_structure(&mut self, s: Structure) {
        let prev = self.doc.structures.get(&s.id).cloned();
        self.structures.entry(s.id).or_insert(prev);
        self.doc.structures.insert(s.id, s);
    }
    pub fn remove_structure(&mut self, id: StructureId) {
        let prev = self.doc.structures.remove(&id);
        self.structures.entry(id).or_insert(prev);
    }
    pub fn put_material(&mut self, m: Material) {
        let prev = self.doc.materials.get(&m.id).cloned();
        self.materials.entry(m.id.clone()).or_insert(prev);
        self.doc.materials.insert(m.id.clone(), m);
    }
    pub fn remove_material(&mut self, id: &str) {
        let prev = self.doc.materials.remove(id);
        self.materials.entry(id.to_string()).or_insert(prev);
    }
    pub fn put_asset(&mut self, a: ProjectAsset) {
        let prev = self.doc.assets.get(&a.id).cloned();
        self.assets.entry(a.id.clone()).or_insert(prev);
        self.doc.assets.insert(a.id.clone(), a);
    }
    pub fn remove_asset(&mut self, id: &str) {
        let prev = self.doc.assets.remove(id);
        self.assets.entry(id.to_string()).or_insert(prev);
    }
    pub fn levels_mut(&mut self) -> &mut Vec<Level> {
        if self.levels.is_none() {
            self.levels = Some(self.doc.levels.clone());
        }
        &mut self.doc.levels
    }
    pub fn meta_mut(&mut self) -> &mut ProjectMeta {
        if self.meta.is_none() {
            self.meta = Some(self.doc.meta.clone());
        }
        &mut self.doc.meta
    }
    pub fn render_mut(&mut self) -> &mut RenderSettings {
        if self.render.is_none() {
            self.render = Some(self.doc.render.clone());
        }
        &mut self.doc.render
    }
    pub fn views_mut(&mut self) -> &mut Vec<SavedView> {
        if self.views.is_none() {
            self.views = Some(self.doc.views.clone());
        }
        &mut self.doc.views
    }
    pub fn settings_mut(&mut self) -> &mut Settings {
        if self.settings.is_none() {
            self.settings = Some(self.doc.settings.clone());
        }
        &mut self.doc.settings
    }

    /// Finish the transaction. Entities whose final state equals their
    /// original state are dropped.
    pub fn commit(self, label: impl Into<String>) -> ChangeSet {
        let doc = &*self.doc;
        let mut changes = Vec::new();
        for (id, before) in self.walls {
            let after = doc.walls.get(&id).cloned();
            if before != after {
                changes.push(Change::Wall { id, before, after });
            }
        }
        for (id, before) in self.openings {
            let after = doc.openings.get(&id).cloned();
            if before != after {
                changes.push(Change::Opening { id, before, after });
            }
        }
        for (id, before) in self.tags {
            let after = doc.room_tags.get(&id).cloned();
            if before != after {
                changes.push(Change::RoomTag { id, before, after });
            }
        }
        for (id, before) in self.columns {
            let after = doc.columns.get(&id).cloned();
            if before != after {
                changes.push(Change::Column { id, before, after });
            }
        }
        for (id, before) in self.annotations {
            let after = doc.annotations.get(&id).cloned();
            if before != after {
                changes.push(Change::Annotation { id, before, after });
            }
        }
        for (id, before) in self.stairs {
            let after = doc.stairs.get(&id).cloned();
            if before != after {
                changes.push(Change::Stair { id, before, after });
            }
        }
        for (id, before) in self.roofs {
            let after = doc.roofs.get(&id).cloned();
            if before != after {
                changes.push(Change::Roof { id, before, after });
            }
        }
        for (id, before) in self.balconies {
            let after = doc.balconies.get(&id).cloned();
            if before != after {
                changes.push(Change::Balcony { id, before, after });
            }
        }
        for (id, before) in self.furniture {
            let after = doc.furniture.get(&id).cloned();
            if before != after {
                changes.push(Change::Furniture { id, before, after });
            }
        }
        for (id, before) in self.fences {
            let after = doc.fences.get(&id).cloned();
            if before != after {
                changes.push(Change::Fence { id, before, after });
            }
        }
        for (id, before) in self.structures {
            let after = doc.structures.get(&id).cloned();
            if before != after {
                changes.push(Change::Structure { id, before, after });
            }
        }
        for (id, before) in self.materials {
            let after = doc.materials.get(&id).cloned();
            if before != after {
                changes.push(Change::Material { id, before, after });
            }
        }
        for (id, before) in self.assets {
            let after = doc.assets.get(&id).cloned();
            if before != after {
                changes.push(Change::Asset { id, before, after });
            }
        }
        if let Some(before) = self.levels {
            if before != doc.levels {
                changes.push(Change::Levels {
                    before,
                    after: doc.levels.clone(),
                });
            }
        }
        if let Some(before) = self.meta {
            if before != doc.meta {
                changes.push(Change::Meta {
                    before,
                    after: doc.meta.clone(),
                });
            }
        }
        if let Some(before) = self.settings {
            if before != doc.settings {
                changes.push(Change::Settings {
                    before,
                    after: doc.settings.clone(),
                });
            }
        }
        if let Some(before) = self.render {
            if before != doc.render {
                changes.push(Change::Render {
                    before,
                    after: doc.render.clone(),
                });
            }
        }
        if let Some(before) = self.views {
            if before != doc.views {
                changes.push(Change::Views {
                    before,
                    after: doc.views.clone(),
                });
            }
        }
        ChangeSet {
            label: label.into(),
            changes,
        }
    }

    /// Restore every touched entity (used when a command fails mid-way).
    pub fn rollback(self) {
        let Editor {
            doc,
            walls,
            openings,
            tags,
            columns,
            annotations,
            stairs,
            roofs,
            balconies,
            furniture,
            fences,
            structures,
            materials,
            assets,
            levels,
            meta,
            settings,
            render,
            views,
        } = self;
        for (k, v) in furniture {
            set(&mut doc.furniture, k, v);
        }
        for (k, v) in fences {
            set(&mut doc.fences, k, v);
        }
        for (k, v) in structures {
            set(&mut doc.structures, k, v);
        }
        for (k, v) in roofs {
            set(&mut doc.roofs, k, v);
        }
        for (k, v) in balconies {
            set(&mut doc.balconies, k, v);
        }
        for (k, v) in stairs {
            set(&mut doc.stairs, k, v);
        }
        for (k, v) in columns {
            set(&mut doc.columns, k, v);
        }
        for (k, v) in annotations {
            set(&mut doc.annotations, k, v);
        }
        for (k, v) in walls {
            set(&mut doc.walls, k, v);
        }
        for (k, v) in openings {
            set(&mut doc.openings, k, v);
        }
        for (k, v) in tags {
            set(&mut doc.room_tags, k, v);
        }
        for (k, v) in materials {
            set(&mut doc.materials, k, v);
        }
        for (k, v) in assets {
            set(&mut doc.assets, k, v);
        }
        if let Some(l) = levels {
            doc.levels = l;
        }
        if let Some(m) = meta {
            doc.meta = m;
        }
        if let Some(s) = settings {
            doc.settings = s;
        }
        if let Some(r) = render {
            doc.render = r;
        }
        if let Some(v) = views {
            doc.views = v;
        }
    }
}
