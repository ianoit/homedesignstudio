//! Typed commands: the only way to mutate a [`Document`].
//!
//! Commands are serialised as JSON `{ "type": "addWalls", ... }` so the
//! frontend can send them unchanged over IPC.
use glam::{DVec2, DVec3};
use serde::{Deserialize, Serialize};

use crate::edit::{ChangeSet, Editor};
use crate::error::{CoreError, CoreResult};
use crate::ids::*;
use crate::model::*;

/// Shortest wall that may exist (5 cm).
pub const MIN_WALL_LENGTH: f64 = 0.05;
/// Endpoints closer than this (5 mm) are merged into one node.
pub const NODE_MERGE_DISTANCE: f64 = 0.005;
/// Tolerance for treating two walls as collinear (1 mm).
const COLLINEAR_EPS: f64 = 0.001;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default, ts_rs::TS)]
#[ts(optional_fields)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WallPatch {
    #[ts(as = "Option<[f64; 2]>")]
    pub start: Option<DVec2>,
    #[ts(as = "Option<[f64; 2]>")]
    pub end: Option<DVec2>,
    pub thickness: Option<f64>,
    pub height: Option<f64>,
    /// `true` resets height to follow the level.
    pub follow_level_height: Option<bool>,
    pub kind: Option<WallKind>,
    pub structural: Option<bool>,
    pub material: Option<String>,
    /// Empty string resets to the project default exterior finish.
    pub exterior_material: Option<String>,
    /// Empty string clears the override.
    pub color: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default, ts_rs::TS)]
#[ts(optional_fields)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OpeningPatch {
    pub kind: Option<OpeningKind>,
    pub offset: Option<f64>,
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub sill: Option<f64>,
    pub flip: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default, ts_rs::TS)]
#[ts(optional_fields)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LevelPatch {
    pub name: Option<String>,
    pub elevation: Option<f64>,
    pub height: Option<f64>,
    pub slab_thickness: Option<f64>,
    pub visible: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default, ts_rs::TS)]
#[ts(optional_fields)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SettingsPatch {
    pub display_unit: Option<LengthUnit>,
    pub default_level_height: Option<f64>,
    pub exterior_wall_thickness: Option<f64>,
    pub interior_wall_thickness: Option<f64>,
    pub slab_thickness: Option<f64>,
    pub grid_size: Option<f64>,
    pub default_exterior_material: Option<String>,
    pub window_frame_material: Option<String>,
    pub door_material: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default, ts_rs::TS)]
#[ts(optional_fields)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ColumnPatch {
    #[ts(as = "Option<[f64; 2]>")]
    pub position: Option<DVec2>,
    #[ts(as = "Option<[f64; 2]>")]
    pub size: Option<DVec2>,
    pub rotation: Option<f64>,
    pub shape: Option<ColumnShape>,
    pub height: Option<f64>,
    pub follow_level_height: Option<bool>,
    pub structural: Option<bool>,
    pub material: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default, ts_rs::TS)]
#[ts(optional_fields)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StairPatch {
    #[ts(as = "Option<[f64; 2]>")]
    pub position: Option<DVec2>,
    pub direction: Option<f64>,
    pub width: Option<f64>,
    pub shape: Option<StairShape>,
    pub run: Option<f64>,
    pub second_run: Option<f64>,
    pub turn: Option<TurnSide>,
    pub material: Option<String>,
    pub railing: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default, ts_rs::TS)]
#[ts(optional_fields)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RoofPatch {
    #[ts(as = "Option<[f64; 2]>")]
    pub center: Option<DVec2>,
    #[ts(as = "Option<[f64; 2]>")]
    pub size: Option<DVec2>,
    pub rotation: Option<f64>,
    pub shape: Option<RoofShape>,
    pub pitch: Option<f64>,
    pub overhang: Option<f64>,
    pub thickness: Option<f64>,
    pub material: Option<String>,
    /// Empty string clears the override.
    pub color: Option<String>,
    pub base_offset: Option<f64>,
    /// Turn the roof's frame 90° while covering the same area (turns a
    /// gable ridge or a shed's slope direction).
    #[serde(default)]
    #[ts(optional, as = "Option<bool>")]
    pub turn_ridge: bool,
    /// Follow the floor's walls (refits at once when switched on).
    pub follow_walls: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default, ts_rs::TS)]
#[ts(optional_fields)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BalconyPatch {
    pub kind: Option<BalconyKind>,
    #[ts(as = "Option<[f64; 2]>")]
    pub center: Option<DVec2>,
    #[ts(as = "Option<[f64; 2]>")]
    pub size: Option<DVec2>,
    pub rotation: Option<f64>,
    pub thickness: Option<f64>,
    pub material: Option<String>,
    pub railing: Option<bool>,
    pub railing_height: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default, ts_rs::TS)]
#[ts(optional_fields)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FurniturePatch {
    pub name: Option<String>,
    #[ts(as = "Option<[f64; 2]>")]
    pub position: Option<DVec2>,
    pub rotation: Option<f64>,
    #[ts(as = "Option<[f64; 3]>")]
    pub size: Option<DVec3>,
    pub elevation: Option<f64>,
    pub material: Option<String>,
    pub accent_material: Option<String>,
    /// Empty string clears the override.
    pub color: Option<String>,
    pub light_on: Option<bool>,
    pub light_color: Option<String>,
    pub light_intensity: Option<f64>,
    pub light_range: Option<f64>,
    /// Spotlights: full cone angle in degrees.
    pub light_beam: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default, ts_rs::TS)]
#[ts(optional_fields)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RenderPatch {
    pub preset: Option<RenderPreset>,
    pub month: Option<u32>,
    pub day: Option<u32>,
    pub time: Option<f64>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub utc_offset: Option<f64>,
    pub north: Option<f64>,
    pub exposure: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default, ts_rs::TS)]
#[ts(optional_fields)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ViewPatch {
    pub name: Option<String>,
    #[ts(as = "Option<[f64; 3]>")]
    pub position: Option<DVec3>,
    #[ts(as = "Option<[f64; 3]>")]
    pub target: Option<DVec3>,
    pub fov: Option<f64>,
    /// `Some(None)` returns the view to the project's time.
    #[serde(default, deserialize_with = "double_option")]
    pub time: Option<Option<f64>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default, ts_rs::TS)]
#[ts(optional_fields)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FencePatch {
    #[ts(as = "Option<Vec<[f64; 2]>>")]
    pub points: Option<Vec<DVec2>>,
    pub height: Option<f64>,
    pub style: Option<FenceStyle>,
    pub post_spacing: Option<f64>,
    pub material: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default, ts_rs::TS)]
#[ts(optional_fields)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StructurePatch {
    #[ts(as = "Option<[f64; 2]>")]
    pub center: Option<DVec2>,
    #[ts(as = "Option<[f64; 2]>")]
    pub size: Option<DVec2>,
    pub rotation: Option<f64>,
    pub height: Option<f64>,
    pub thickness: Option<f64>,
    pub pitch: Option<f64>,
    pub posts: Option<bool>,
    pub spacing: Option<f64>,
    pub material: Option<String>,
    pub cover_material: Option<String>,
}

/// Elements addressed by cross-floor operations.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default, ts_rs::TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ElementSet {
    #[serde(default)]
    #[ts(optional, as = "Option<Vec<WallId>>")]
    pub walls: Vec<WallId>,
    #[serde(default)]
    #[ts(optional, as = "Option<Vec<ColumnId>>")]
    pub columns: Vec<ColumnId>,
    #[serde(default)]
    #[ts(optional, as = "Option<Vec<StairId>>")]
    pub stairs: Vec<StairId>,
    #[serde(default)]
    #[ts(optional, as = "Option<Vec<AnnotationId>>")]
    pub annotations: Vec<AnnotationId>,
    #[serde(default)]
    #[ts(optional, as = "Option<Vec<RoofId>>")]
    pub roofs: Vec<RoofId>,
    #[serde(default)]
    #[ts(optional, as = "Option<Vec<BalconyId>>")]
    pub balconies: Vec<BalconyId>,
    #[serde(default)]
    #[ts(optional, as = "Option<Vec<FurnitureId>>")]
    pub furniture: Vec<FurnitureId>,
    #[serde(default)]
    #[ts(optional, as = "Option<Vec<FenceId>>")]
    pub fences: Vec<FenceId>,
    #[serde(default)]
    #[ts(optional, as = "Option<Vec<StructureId>>")]
    pub structures: Vec<StructureId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum WallAnchor {
    Start,
    End,
    Center,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Command {
    /// Add a polyline of walls (closed = also connect last to first point).
    AddWalls {
        level: LevelId,
        #[ts(as = "Vec<[f64; 2]>")]
        points: Vec<DVec2>,
        closed: bool,
        kind: WallKind,
        thickness: Option<f64>,
    },
    UpdateWall {
        id: WallId,
        patch: WallPatch,
    },
    SetWallLength {
        id: WallId,
        length: f64,
        anchor: WallAnchor,
    },
    /// Move every wall endpoint at `from` to `to` (keeps junctions connected).
    MoveNode {
        level: LevelId,
        #[ts(as = "[f64; 2]")]
        from: DVec2,
        #[ts(as = "[f64; 2]")]
        to: DVec2,
    },
    /// Translate walls; walls attached to them stretch to stay connected.
    MoveWalls {
        ids: Vec<WallId>,
        #[ts(as = "[f64; 2]")]
        delta: DVec2,
    },
    DeleteElements {
        #[serde(default)]
        #[ts(optional, as = "Option<Vec<WallId>>")]
        walls: Vec<WallId>,
        #[serde(default)]
        #[ts(optional, as = "Option<Vec<OpeningId>>")]
        openings: Vec<OpeningId>,
        #[serde(default)]
        #[ts(optional, as = "Option<Vec<RoomTagId>>")]
        room_tags: Vec<RoomTagId>,
        #[serde(default)]
        #[ts(optional, as = "Option<Vec<ColumnId>>")]
        columns: Vec<ColumnId>,
        #[serde(default)]
        #[ts(optional, as = "Option<Vec<AnnotationId>>")]
        annotations: Vec<AnnotationId>,
        #[serde(default)]
        #[ts(optional, as = "Option<Vec<StairId>>")]
        stairs: Vec<StairId>,
        #[serde(default)]
        #[ts(optional, as = "Option<Vec<RoofId>>")]
        roofs: Vec<RoofId>,
        #[serde(default)]
        #[ts(optional, as = "Option<Vec<BalconyId>>")]
        balconies: Vec<BalconyId>,
        #[serde(default)]
        #[ts(optional, as = "Option<Vec<FurnitureId>>")]
        furniture: Vec<FurnitureId>,
        #[serde(default)]
        #[ts(optional, as = "Option<Vec<FenceId>>")]
        fences: Vec<FenceId>,
        #[serde(default)]
        #[ts(optional, as = "Option<Vec<StructureId>>")]
        structures: Vec<StructureId>,
    },
    /// Copy elements on the same floor, shifted by `offset`.
    DuplicateElements {
        elements: ElementSet,
        #[ts(as = "[f64; 2]")]
        offset: DVec2,
    },
    /// Place a catalog item. Defaults (size, elevation, materials, light)
    /// come from the catalog.
    AddFurniture {
        level: LevelId,
        kind: FurnitureKind,
        #[ts(as = "[f64; 2]")]
        position: DVec2,
        rotation: f64,
    },
    UpdateFurniture {
        id: FurnitureId,
        patch: FurniturePatch,
    },
    /// Place an imported model. Adds the asset and its materials to the
    /// project first if they are not there yet (one undo step).
    PlaceAsset {
        asset: ProjectAsset,
        materials: Vec<Material>,
        level: LevelId,
        #[ts(as = "[f64; 2]")]
        position: DVec2,
        rotation: f64,
        #[ts(as = "[f64; 3]")]
        size: DVec3,
        elevation: f64,
    },
    /// Remove imported models (and their materials) that nothing uses.
    PurgeUnusedAssets,
    AddFence {
        level: LevelId,
        #[ts(as = "Vec<[f64; 2]>")]
        points: Vec<DVec2>,
        style: FenceStyle,
    },
    UpdateFence {
        id: FenceId,
        patch: FencePatch,
    },
    AddStructure {
        level: LevelId,
        kind: StructureKind,
        #[ts(as = "[f64; 2]")]
        center: DVec2,
        #[ts(as = "[f64; 2]")]
        size: DVec2,
        rotation: f64,
    },
    UpdateStructure {
        id: StructureId,
        patch: StructurePatch,
    },
    AddRoof {
        level: LevelId,
        #[ts(as = "[f64; 2]")]
        center: DVec2,
        #[ts(as = "[f64; 2]")]
        size: DVec2,
        rotation: f64,
        shape: RoofShape,
    },
    /// Fit a roof over the exterior walls of a floor.
    /// Roof over a free-form outline (outer wall faces, plan coordinates).
    AddRoofOutline {
        level: LevelId,
        #[ts(as = "Vec<[f64; 2]>")]
        points: Vec<DVec2>,
        shape: RoofShape,
    },
    /// Move everything in the set together. Corners shared with walls
    /// outside the set follow, as when moving walls.
    MoveElements {
        elements: ElementSet,
        #[ts(as = "[f64; 2]")]
        delta: DVec2,
    },
    AutoRoof {
        level: LevelId,
        shape: RoofShape,
    },
    UpdateRoof {
        id: RoofId,
        patch: RoofPatch,
    },
    AddBalcony {
        level: LevelId,
        kind: BalconyKind,
        #[ts(as = "[f64; 2]")]
        center: DVec2,
        #[ts(as = "[f64; 2]")]
        size: DVec2,
        rotation: f64,
    },
    UpdateBalcony {
        id: BalconyId,
        patch: BalconyPatch,
    },
    /// Apply a coordinated facade style (finishes, frames, doors, optionally roofs).
    ApplyFacadeStyle {
        style: FacadeStyle,
        roofs: bool,
    },
    AddStair {
        level: LevelId,
        #[ts(as = "[f64; 2]")]
        position: DVec2,
        direction: f64,
        run: f64,
        width: Option<f64>,
    },
    UpdateStair {
        id: StairId,
        patch: StairPatch,
    },
    /// Move (or copy) elements to another floor, keeping their plan position.
    /// Doors and windows travel with their walls.
    TransferToLevel {
        elements: ElementSet,
        target: LevelId,
        copy: bool,
    },
    AddColumn {
        level: LevelId,
        #[ts(as = "[f64; 2]")]
        position: DVec2,
        #[ts(as = "Option<[f64; 2]>")]
        size: Option<DVec2>,
        shape: ColumnShape,
    },
    UpdateColumn {
        id: ColumnId,
        patch: ColumnPatch,
    },
    AddAnnotation {
        level: LevelId,
        kind: AnnotationKind,
    },
    UpdateAnnotation {
        id: AnnotationId,
        kind: AnnotationKind,
    },
    AddOpening {
        wall: WallId,
        kind: OpeningKind,
        offset: f64,
        width: Option<f64>,
        height: Option<f64>,
        sill: Option<f64>,
    },
    UpdateOpening {
        id: OpeningId,
        patch: OpeningPatch,
    },
    AddLevel {
        name: Option<String>,
        copy_from: Option<LevelId>,
    },
    UpdateLevel {
        id: LevelId,
        patch: LevelPatch,
    },
    DeleteLevel {
        id: LevelId,
    },
    /// Create (id = None) or update a room tag.
    SetRoomTag {
        id: Option<RoomTagId>,
        level: LevelId,
        #[ts(as = "[f64; 2]")]
        anchor: DVec2,
        name: String,
        kind: RoomKind,
        floor_material: Option<String>,
    },
    UpdateMeta {
        name: Option<String>,
        description: Option<String>,
    },
    UpdateSettings {
        patch: SettingsPatch,
    },
    UpsertMaterial {
        material: Material,
    },
    /// Add a material that shows the user's own picture. `asset` describes
    /// the picture file (its bytes are stored with the project's assets).
    AddImageMaterial {
        asset: ProjectAsset,
        material: Material,
    },
    /// Remove a material the user added (not used anywhere).
    DeleteMaterial {
        id: String,
    },
    /// Sun position (date, time, site), north and render quality.
    UpdateRender {
        patch: RenderPatch,
    },
    /// Save a 3D camera view for presentations.
    AddView {
        name: String,
        #[ts(as = "[f64; 3]")]
        position: DVec3,
        #[ts(as = "[f64; 3]")]
        target: DVec3,
        fov: f64,
        time: Option<f64>,
    },
    UpdateView {
        id: ViewId,
        patch: ViewPatch,
    },
    DeleteView {
        id: ViewId,
    },
}

impl Command {
    pub fn label(&self) -> &'static str {
        match self {
            Command::AddWalls { .. } => "Draw walls",
            Command::UpdateWall { .. } => "Edit wall",
            Command::SetWallLength { .. } => "Change wall length",
            Command::MoveNode { .. } => "Move corner",
            Command::MoveWalls { .. } => "Move walls",
            Command::DeleteElements { .. } => "Delete",
            Command::DuplicateElements { .. } => "Duplicate",
            Command::AddFurniture { .. } => "Add furniture",
            Command::UpdateFurniture { .. } => "Edit furniture",
            Command::PlaceAsset { .. } => "Place model",
            Command::PurgeUnusedAssets => "Remove unused models",
            Command::AddFence { .. } => "Add fence",
            Command::UpdateFence { .. } => "Edit fence",
            Command::AddStructure {
                kind: StructureKind::Canopy,
                ..
            } => "Add canopy",
            Command::AddStructure { .. } => "Add pergola",
            Command::UpdateStructure { .. } => "Edit canopy/pergola",
            Command::AddRoof { .. } | Command::AutoRoof { .. } | Command::AddRoofOutline { .. } => {
                "Add roof"
            }
            Command::UpdateRoof { .. } => "Edit roof",
            Command::AddBalcony {
                kind: BalconyKind::Terrace,
                ..
            } => "Add terrace",
            Command::AddBalcony { .. } => "Add balcony",
            Command::UpdateBalcony { .. } => "Edit balcony",
            Command::ApplyFacadeStyle { .. } => "Apply facade style",
            Command::AddStair { .. } => "Add stair",
            Command::UpdateStair { .. } => "Edit stair",
            Command::TransferToLevel { copy: true, .. } => "Copy to floor",
            Command::TransferToLevel { .. } => "Move to floor",
            Command::AddColumn { .. } => "Add column",
            Command::UpdateColumn { .. } => "Edit column",
            Command::AddAnnotation {
                kind: AnnotationKind::Text { .. },
                ..
            } => "Add text",
            Command::AddAnnotation { .. } => "Add dimension",
            Command::UpdateAnnotation { .. } => "Edit annotation",
            Command::AddOpening { kind, .. } => match kind {
                OpeningKind::Door => "Add door",
                OpeningKind::Window => "Add window",
                OpeningKind::Opening => "Add opening",
                OpeningKind::GarageDoor => "Add garage door",
            },
            Command::UpdateOpening { .. } => "Edit door/window",
            Command::AddLevel { .. } => "Add floor",
            Command::UpdateLevel { .. } => "Edit floor",
            Command::DeleteLevel { .. } => "Delete floor",
            Command::SetRoomTag { .. } => "Edit room",
            Command::UpdateMeta { .. } => "Edit project info",
            Command::UpdateSettings { .. } => "Edit settings",
            Command::MoveElements { .. } => "Move",
            Command::AddImageMaterial { .. } => "Import texture",
            Command::DeleteMaterial { .. } => "Delete material",
            Command::UpsertMaterial { .. } => "Edit material",
            Command::UpdateRender { .. } => "Change lighting",
            Command::AddView { .. } => "Save view",
            Command::UpdateView { .. } => "Edit view",
            Command::DeleteView { .. } => "Delete view",
        }
    }
}

/// Execute a command atomically. On error the document is left unchanged.
pub fn execute(doc: &mut Document, cmd: Command) -> CoreResult<ChangeSet> {
    let label = cmd.label();
    let mut ed = Editor::new(doc);
    match run(&mut ed, cmd) {
        Ok(()) => {
            refit_following_roofs(&mut ed);
            let cs = ed.commit(label);
            if cs.is_empty() {
                Err(CoreError::NoOp)
            } else {
                Ok(cs)
            }
        }
        Err(e) => {
            ed.rollback();
            Err(e)
        }
    }
}

fn positive(name: &str, v: f64, min: f64, max: f64) -> CoreResult<f64> {
    if !v.is_finite() || v < min || v > max {
        return Err(CoreError::InvalidValue(format!(
            "{name} must be between {min} m and {max} m."
        )));
    }
    Ok(v)
}

/// A number within `[min, max]`, reported with its unit.
fn in_range(name: &str, v: f64, min: f64, max: f64, unit: &str) -> CoreResult<f64> {
    if !v.is_finite() || v < min || v > max {
        return Err(CoreError::InvalidValue(format!(
            "{name} must be between {min}{unit} and {max}{unit}."
        )));
    }
    Ok(v)
}

/// Missing field → `None`, `null` → `Some(None)`, value → `Some(Some(v))`.
fn double_option<'de, D, T>(d: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(d).map(Some)
}

fn angle(v: f64) -> CoreResult<f64> {
    if v.is_finite() {
        Ok(v.rem_euclid(360.0))
    } else {
        Err(CoreError::InvalidValue("Invalid rotation.".into()))
    }
}

fn hex_color(c: &str) -> CoreResult<()> {
    let ok = c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|ch| ch.is_ascii_hexdigit());
    if ok {
        Ok(())
    } else {
        Err(CoreError::InvalidValue(format!(
            "{c} is not a colour (use #rrggbb)."
        )))
    }
}

fn material_exists(doc: &Document, id: &str) -> CoreResult<()> {
    if doc.materials.contains_key(id) {
        Ok(())
    } else {
        Err(CoreError::NotFound { kind: "material" })
    }
}

/// Add a built-in material that an older project does not have yet.
fn ensure_builtin(ed: &mut Editor, id: &str) -> CoreResult<()> {
    if !ed.doc.materials.contains_key(id) {
        let m = crate::materials::builtin_materials()
            .into_iter()
            .find(|m| m.id == id)
            .ok_or(CoreError::NotFound { kind: "material" })?;
        ed.put_material(m);
    }
    Ok(())
}

fn fence_material(style: FenceStyle) -> &'static str {
    match style {
        FenceStyle::Picket => "paint-white",
        FenceStyle::Slats => "wood-cladding",
        FenceStyle::Panel => "wood-walnut",
        FenceStyle::Rail => "wood-oak",
        FenceStyle::Masonry => "plaster-exterior",
    }
}

fn validate_furniture(doc: &Document, f: &Furniture) -> CoreResult<()> {
    let s = f.size;
    let imported = f.kind == FurnitureKind::Imported;
    // Imported models may be whole structures (a gazebo, a car, a boat).
    let max = if imported { 300.0 } else { 20.0 };
    positive("Width", s.x, 0.005, max)?;
    positive("Depth", s.y, 0.001, max)?;
    positive("Height", s.z, 0.001, max)?;
    if !imported && s.x < 0.02 {
        return Err(CoreError::InvalidValue(
            "Width must be at least 0.02 m.".into(),
        ));
    }
    match (&f.asset, imported) {
        (Some(a), true) if doc.assets.contains_key(a) => {}
        (None, false) => {}
        _ => {
            return Err(CoreError::InvalidValue(
                "Imported items need their model in the project.".into(),
            ))
        }
    }
    positive("Elevation", f.elevation, 0.0, 30.0)?;
    finite(f.position)?;
    material_exists(doc, &f.material)?;
    material_exists(doc, &f.accent_material)?;
    if let Some(c) = &f.color {
        hex_color(c)?;
    }
    if let Some(l) = &f.light {
        hex_color(&l.color)?;
        if !(0.0..=5000.0).contains(&l.intensity) {
            return Err(CoreError::InvalidValue(
                "Brightness must be between 0 and 5000 cd.".into(),
            ));
        }
        positive("Light range", l.range, 0.5, 100.0)?;
        if let Some(b) = l.beam {
            in_range("Beam angle", b, 10.0, 160.0, "°")?;
        }
    }
    if f.name.trim().is_empty() {
        return Err(CoreError::InvalidValue("Give the item a name.".into()));
    }
    Ok(())
}

fn move_walls(ed: &mut Editor, ids: &[WallId], delta: DVec2) -> CoreResult<()> {
    let mut nodes: Vec<(LevelId, DVec2)> = Vec::new();
    for id in ids {
        let w = ed
            .doc
            .walls
            .get(id)
            .ok_or(CoreError::NotFound { kind: "wall" })?;
        for p in [w.start, w.end] {
            if !nodes
                .iter()
                .any(|(l, q)| *l == w.level && q.distance(p) < NODE_MERGE_DISTANCE)
            {
                nodes.push((w.level, p));
            }
        }
    }
    let affected: Vec<Wall> = ed
        .doc
        .walls
        .values()
        .filter(|w| {
            nodes.iter().any(|(l, p)| {
                *l == w.level
                    && (w.start.distance(*p) < NODE_MERGE_DISTANCE
                        || w.end.distance(*p) < NODE_MERGE_DISTANCE)
            })
        })
        .cloned()
        .collect();
    let at_node = |p: DVec2, l: LevelId| {
        nodes
            .iter()
            .any(|(nl, q)| *nl == l && q.distance(p) < NODE_MERGE_DISTANCE)
    };
    for mut w in affected {
        let id = w.id;
        if at_node(w.start, w.level) {
            w.start += delta;
        }
        if at_node(w.end, w.level) {
            w.end += delta;
        }
        if w.length() < MIN_WALL_LENGTH {
            return Err(CoreError::WallTooShort {
                min_cm: MIN_WALL_LENGTH * 100.0,
            });
        }
        ed.put_wall(w);
        fit_openings(ed, id)?;
    }
    // Room tags inside moved geometry follow along when all walls of a
    // level moved together.
    Ok(())
}

fn move_elements(ed: &mut Editor, set: ElementSet, delta: DVec2) -> CoreResult<()> {
    if !set.walls.is_empty() {
        move_walls(ed, &set.walls, delta)?;
    }
    macro_rules! shift {
        ($ids:expr, $map:ident, $kind:expr, $put:ident, |$x:ident| $body:block) => {
            for id in $ids {
                let mut $x = ed
                    .doc
                    .$map
                    .get(&id)
                    .cloned()
                    .ok_or(CoreError::NotFound { kind: $kind })?;
                $body
                ed.$put($x);
            }
        };
    }
    shift!(set.columns, columns, "column", put_column, |x| {
        x.position += delta;
    });
    shift!(set.stairs, stairs, "stair", put_stair, |x| {
        x.position += delta;
    });
    shift!(set.roofs, roofs, "roof", put_roof, |x| {
        x.center += delta;
        x.follow_walls = false;
    });
    shift!(set.balconies, balconies, "balcony", put_balcony, |x| {
        x.center += delta;
    });
    shift!(set.furniture, furniture, "furniture", put_furniture, |x| {
        x.position += delta;
    });
    shift!(
        set.structures,
        structures,
        "canopy or pergola",
        put_structure,
        |x| {
            x.center += delta;
        }
    );
    shift!(set.fences, fences, "fence", put_fence, |x| {
        for p in &mut x.points {
            *p += delta;
        }
    });
    shift!(
        set.annotations,
        annotations,
        "annotation",
        put_annotation,
        |x| {
            match &mut x.kind {
                AnnotationKind::Text { position, .. } => *position += delta,
                AnnotationKind::Dimension { start, end, .. } => {
                    *start += delta;
                    *end += delta;
                }
            }
        }
    );
    Ok(())
}

/// Whether anything in the project shows this material.
fn material_in_use(d: &Document, id: &str) -> bool {
    let s = &d.settings;
    [
        &s.default_wall_material,
        &s.default_floor_material,
        &s.default_exterior_material,
        &s.window_frame_material,
        &s.door_material,
    ]
    .into_iter()
    .any(|m| m == id)
        || d.walls
            .values()
            .any(|w| w.material == id || w.exterior_material.as_deref() == Some(id))
        || d.room_tags
            .values()
            .any(|t| t.floor_material.as_deref() == Some(id))
        || d.columns.values().any(|x| x.material == id)
        || d.stairs.values().any(|x| x.material == id)
        || d.roofs.values().any(|x| x.material == id)
        || d.balconies.values().any(|x| x.material == id)
        || d.fences.values().any(|x| x.material == id)
        || d.structures
            .values()
            .any(|x| x.material == id || x.cover_material == id)
        || d.furniture
            .values()
            .any(|x| x.material == id || x.accent_material == id)
}

fn validate_view(v: &SavedView) -> CoreResult<()> {
    if v.name.trim().is_empty() {
        return Err(CoreError::InvalidValue("Give the view a name.".into()));
    }
    let ok = |p: DVec3| p.is_finite() && p.abs().max_element() < 100_000.0;
    if !ok(v.position) || !ok(v.target) || v.position.distance(v.target) < 1e-3 {
        return Err(CoreError::InvalidValue(
            "The camera must look at a point away from itself.".into(),
        ));
    }
    in_range("Field of view", v.fov, 10.0, 120.0, "°")?;
    if let Some(t) = v.time {
        in_range("Time", t, 0.0, 24.0, " h")?;
    }
    Ok(())
}

fn validate_fence(doc: &Document, f: &Fence) -> CoreResult<()> {
    if f.points.len() < 2 {
        return Err(CoreError::InvalidValue(
            "A fence needs at least two points.".into(),
        ));
    }
    if f.points.windows(2).any(|w| w[0].distance(w[1]) < 0.1) {
        return Err(CoreError::InvalidValue(
            "Fence segments must be at least 10 cm long.".into(),
        ));
    }
    positive("Fence height", f.height, 0.3, 4.0)?;
    positive("Post spacing", f.post_spacing, 0.5, 6.0)?;
    material_exists(doc, &f.material)
}

fn validate_structure(doc: &Document, s: &Structure) -> CoreResult<()> {
    positive("Width", s.size.x, 0.3, 30.0)?;
    positive("Depth", s.size.y, 0.3, 30.0)?;
    positive("Height", s.height, 0.5, 10.0)?;
    positive("Thickness", s.thickness, 0.02, 0.5)?;
    positive("Spacing", s.spacing, 0.15, 2.0)?;
    if !(0.0..=45.0).contains(&s.pitch) {
        return Err(CoreError::InvalidValue(
            "Slope must be between 0° and 45°.".into(),
        ));
    }
    if s.kind == StructureKind::Canopy && s.height - s.size.y * s.pitch.to_radians().tan() < 0.5 {
        return Err(CoreError::InvalidValue(
            "The canopy slopes down too low; reduce the slope or depth.".into(),
        ));
    }
    finite(s.center)?;
    material_exists(doc, &s.material)?;
    material_exists(doc, &s.cover_material)
}

fn finite(p: DVec2) -> CoreResult<DVec2> {
    if p.is_finite() {
        Ok(p)
    } else {
        Err(CoreError::InvalidValue("Invalid coordinates.".into()))
    }
}

fn run(ed: &mut Editor, cmd: Command) -> CoreResult<()> {
    match cmd {
        Command::AddWalls {
            level,
            points,
            closed,
            kind,
            thickness,
        } => {
            ed.doc
                .level(level)
                .ok_or(CoreError::NotFound { kind: "floor" })?;
            if points.len() < 2 {
                return Err(CoreError::InvalidValue("A wall needs two points.".into()));
            }
            let thickness = match thickness {
                Some(t) => positive("Wall thickness", t, 0.02, 2.0)?,
                None => match kind {
                    WallKind::Exterior => ed.doc.settings.exterior_wall_thickness,
                    WallKind::Interior => ed.doc.settings.interior_wall_thickness,
                },
            };
            let mut pts: Vec<DVec2> = points.into_iter().map(finite).collect::<CoreResult<_>>()?;
            if closed && pts.len() >= 3 {
                pts.push(pts[0]);
            }
            let mut added = 0;
            for seg in pts.windows(2) {
                added += add_wall_segment(ed, level, seg[0], seg[1], thickness, kind);
            }
            if added == 0
                && pts
                    .windows(2)
                    .all(|s| s[0].distance(s[1]) < MIN_WALL_LENGTH)
            {
                return Err(CoreError::WallTooShort {
                    min_cm: MIN_WALL_LENGTH * 100.0,
                });
            }
            Ok(())
        }
        Command::UpdateWall { id, patch } => {
            let mut w = ed
                .doc
                .walls
                .get(&id)
                .cloned()
                .ok_or(CoreError::NotFound { kind: "wall" })?;
            if let Some(p) = patch.start {
                w.start = finite(p)?;
            }
            if let Some(p) = patch.end {
                w.end = finite(p)?;
            }
            if let Some(t) = patch.thickness {
                w.thickness = positive("Wall thickness", t, 0.02, 2.0)?;
            }
            if let Some(h) = patch.height {
                w.height = Some(positive("Wall height", h, 0.1, 30.0)?);
            }
            if patch.follow_level_height == Some(true) {
                w.height = None;
            }
            if let Some(k) = patch.kind {
                w.kind = k;
            }
            if let Some(s) = patch.structural {
                w.structural = s;
            }
            if let Some(m) = patch.material {
                if !ed.doc.materials.contains_key(&m) {
                    return Err(CoreError::NotFound { kind: "material" });
                }
                w.material = m;
            }
            if let Some(m) = patch.exterior_material {
                if m.is_empty() {
                    w.exterior_material = None;
                } else if !ed.doc.materials.contains_key(&m) {
                    return Err(CoreError::NotFound { kind: "material" });
                } else {
                    w.exterior_material = Some(m);
                }
            }
            if let Some(c) = patch.color {
                w.color = if c.is_empty() { None } else { Some(c) };
            }
            if w.length() < MIN_WALL_LENGTH {
                return Err(CoreError::WallTooShort {
                    min_cm: MIN_WALL_LENGTH * 100.0,
                });
            }
            ed.put_wall(w);
            fit_openings(ed, id)
        }
        Command::SetWallLength { id, length, anchor } => {
            let w = ed
                .doc
                .walls
                .get(&id)
                .cloned()
                .ok_or(CoreError::NotFound { kind: "wall" })?;
            let length = positive("Wall length", length, MIN_WALL_LENGTH, 500.0)?;
            let d = w.dir();
            let (ns, ne) = match anchor {
                WallAnchor::Start => (w.start, w.start + d * length),
                WallAnchor::End => (w.end - d * length, w.end),
                WallAnchor::Center => {
                    let c = (w.start + w.end) * 0.5;
                    (c - d * length * 0.5, c + d * length * 0.5)
                }
            };
            // Move the nodes so attached walls follow.
            move_node(ed, w.level, w.end, ne, None)?;
            move_node(ed, w.level, w.start, ns, None)?;
            Ok(())
        }
        Command::MoveNode { level, from, to } => {
            move_node(ed, level, finite(from)?, finite(to)?, None)
        }
        Command::MoveWalls { ids, delta } => move_walls(ed, &ids, finite(delta)?),
        Command::MoveElements { elements, delta } => move_elements(ed, elements, finite(delta)?),
        Command::DeleteElements {
            walls,
            openings,
            room_tags,
            columns,
            annotations,
            stairs,
            roofs,
            balconies,
            furniture,
            fences,
            structures,
        } => {
            for id in furniture {
                ed.remove_furniture(id);
            }
            for id in fences {
                ed.remove_fence(id);
            }
            for id in structures {
                ed.remove_structure(id);
            }
            for id in roofs {
                ed.remove_roof(id);
            }
            for id in balconies {
                ed.remove_balcony(id);
            }
            for id in stairs {
                ed.remove_stair(id);
            }
            for id in columns {
                ed.remove_column(id);
            }
            for id in annotations {
                ed.remove_annotation(id);
            }
            for id in walls {
                let hosted: Vec<OpeningId> = ed.doc.openings_on_wall(id).map(|o| o.id).collect();
                for o in hosted {
                    ed.remove_opening(o);
                }
                ed.remove_wall(id);
            }
            for id in openings {
                ed.remove_opening(id);
            }
            for id in room_tags {
                ed.remove_tag(id);
            }
            Ok(())
        }
        Command::DuplicateElements { elements, offset } => {
            let offset = finite(offset)?;
            let mv = |p: DVec2| p + offset;
            for id in elements.walls {
                let w = ed
                    .doc
                    .walls
                    .get(&id)
                    .cloned()
                    .ok_or(CoreError::NotFound { kind: "wall" })?;
                let ops: Vec<Opening> = ed.doc.openings_on_wall(id).cloned().collect();
                let nw = Wall {
                    id: WallId::new(),
                    start: mv(w.start),
                    end: mv(w.end),
                    ..w
                };
                let nid = nw.id;
                ed.put_wall(nw);
                for o in ops {
                    ed.put_opening(Opening {
                        id: OpeningId::new(),
                        wall: nid,
                        ..o
                    });
                }
            }
            for id in elements.columns {
                let c = ed
                    .doc
                    .columns
                    .get(&id)
                    .cloned()
                    .ok_or(CoreError::NotFound { kind: "column" })?;
                ed.put_column(Column {
                    id: ColumnId::new(),
                    position: mv(c.position),
                    ..c
                });
            }
            for id in elements.stairs {
                let s = ed
                    .doc
                    .stairs
                    .get(&id)
                    .cloned()
                    .ok_or(CoreError::NotFound { kind: "stair" })?;
                ed.put_stair(Stair {
                    id: StairId::new(),
                    position: mv(s.position),
                    ..s
                });
            }
            for id in elements.roofs {
                let r = ed
                    .doc
                    .roofs
                    .get(&id)
                    .cloned()
                    .ok_or(CoreError::NotFound { kind: "roof" })?;
                ed.put_roof(Roof {
                    id: RoofId::new(),
                    center: mv(r.center),
                    follow_walls: false,
                    ..r
                });
            }
            for id in elements.balconies {
                let b = ed
                    .doc
                    .balconies
                    .get(&id)
                    .cloned()
                    .ok_or(CoreError::NotFound { kind: "balcony" })?;
                ed.put_balcony(Balcony {
                    id: BalconyId::new(),
                    center: mv(b.center),
                    ..b
                });
            }
            for id in elements.annotations {
                let a = ed
                    .doc
                    .annotations
                    .get(&id)
                    .cloned()
                    .ok_or(CoreError::NotFound { kind: "annotation" })?;
                let kind = match a.kind.clone() {
                    AnnotationKind::Text {
                        position,
                        text,
                        size,
                    } => AnnotationKind::Text {
                        position: mv(position),
                        text,
                        size,
                    },
                    AnnotationKind::Dimension {
                        start,
                        end,
                        offset: o,
                    } => AnnotationKind::Dimension {
                        start: mv(start),
                        end: mv(end),
                        offset: o,
                    },
                };
                ed.put_annotation(Annotation {
                    id: AnnotationId::new(),
                    kind,
                    ..a
                });
            }
            for id in elements.furniture {
                let f = ed
                    .doc
                    .furniture
                    .get(&id)
                    .cloned()
                    .ok_or(CoreError::NotFound { kind: "furniture" })?;
                ed.put_furniture(Furniture {
                    id: FurnitureId::new(),
                    position: mv(f.position),
                    ..f
                });
            }
            for id in elements.fences {
                let f = ed
                    .doc
                    .fences
                    .get(&id)
                    .cloned()
                    .ok_or(CoreError::NotFound { kind: "fence" })?;
                ed.put_fence(Fence {
                    id: FenceId::new(),
                    points: f.points.iter().map(|p| mv(*p)).collect(),
                    ..f
                });
            }
            for id in elements.structures {
                let s = ed
                    .doc
                    .structures
                    .get(&id)
                    .cloned()
                    .ok_or(CoreError::NotFound {
                        kind: "canopy or pergola",
                    })?;
                ed.put_structure(Structure {
                    id: StructureId::new(),
                    center: mv(s.center),
                    ..s
                });
            }
            Ok(())
        }
        Command::AddFurniture {
            level,
            kind,
            position,
            rotation,
        } => {
            ed.doc
                .level(level)
                .ok_or(CoreError::NotFound { kind: "floor" })?;
            if kind == FurnitureKind::Imported {
                return Err(CoreError::InvalidValue(
                    "Place imported models from the asset library.".into(),
                ));
            }
            let spec = hds_geometry::furniture::spec(kind);
            ensure_builtin(ed, spec.material)?;
            ensure_builtin(ed, spec.accent)?;
            for slot in 0..hds_geometry::furniture::SLOT_COUNT {
                if let Some(m) = hds_geometry::furniture::slot_material(slot) {
                    ensure_builtin(ed, m)?;
                }
            }
            let f = Furniture {
                id: FurnitureId::new(),
                level,
                kind,
                name: spec.name.into(),
                position: finite(position)?,
                rotation: angle(rotation)?,
                size: DVec3::from(spec.size),
                elevation: spec.elevation,
                material: spec.material.into(),
                accent_material: spec.accent.into(),
                color: None,
                light: spec.light_defaults().map(|l| FurnitureLight {
                    on: l.on,
                    color: l.color,
                    intensity: l.intensity,
                    range: l.range,
                    beam: None,
                }),
                asset: None,
            };
            validate_furniture(ed.doc, &f)?;
            ed.put_furniture(f);
            Ok(())
        }
        Command::UpdateFurniture { id, patch } => {
            let mut f = ed
                .doc
                .furniture
                .get(&id)
                .cloned()
                .ok_or(CoreError::NotFound { kind: "furniture" })?;
            if let Some(v) = patch.name {
                f.name = v;
            }
            if let Some(v) = patch.position {
                f.position = finite(v)?;
            }
            if let Some(v) = patch.rotation {
                f.rotation = angle(v)?;
            }
            if let Some(v) = patch.size {
                let old = f.size;
                f.size = v;
                if hds_geometry::furniture::is_round(f.kind) {
                    // One diameter: whichever of width/depth changed wins.
                    let d = if (v.x - old.x).abs() > 1e-9 { v.x } else { v.y };
                    f.size.x = d;
                    f.size.y = d;
                }
            }
            if let Some(v) = patch.elevation {
                f.elevation = v;
            }
            if let Some(m) = patch.material {
                f.material = m;
            }
            if let Some(m) = patch.accent_material {
                f.accent_material = m;
            }
            if let Some(c) = patch.color {
                f.color = if c.is_empty() { None } else { Some(c) };
            }
            if patch.light_on.is_some()
                || patch.light_color.is_some()
                || patch.light_intensity.is_some()
                || patch.light_range.is_some()
                || patch.light_beam.is_some()
            {
                let l = f
                    .light
                    .as_mut()
                    .ok_or_else(|| CoreError::InvalidValue("This item has no light.".into()))?;
                if let Some(v) = patch.light_on {
                    l.on = v;
                }
                if let Some(v) = patch.light_color {
                    l.color = v;
                }
                if let Some(v) = patch.light_intensity {
                    l.intensity = v;
                }
                if let Some(v) = patch.light_range {
                    l.range = v;
                }
                if let Some(v) = patch.light_beam {
                    if !matches!(
                        hds_geometry::furniture::light_shape(f.kind),
                        hds_geometry::furniture::LightShape::Spot { .. }
                    ) {
                        return Err(CoreError::InvalidValue(
                            "Only spotlights have a beam angle.".into(),
                        ));
                    }
                    l.beam = Some(v);
                }
            }
            validate_furniture(ed.doc, &f)?;
            ed.put_furniture(f);
            Ok(())
        }
        Command::PlaceAsset {
            asset,
            materials,
            level,
            position,
            rotation,
            size,
            elevation,
        } => {
            ed.doc
                .level(level)
                .ok_or(CoreError::NotFound { kind: "floor" })?;
            if asset.id.trim().is_empty() || asset.id.contains(':') || asset.id.contains('/') {
                return Err(CoreError::InvalidValue("Invalid model id.".into()));
            }
            if !ed.doc.assets.contains_key(&asset.id) {
                if materials.len() != asset.materials.len() {
                    return Err(CoreError::InvalidValue(
                        "The model's materials do not match.".into(),
                    ));
                }
                for (i, m) in materials.iter().enumerate() {
                    if m.id != asset_material_id(&asset.id, i)
                        || asset.materials[i] != m.id
                        || m.category != MaterialCategory::Imported
                    {
                        return Err(CoreError::InvalidValue(
                            "The model's materials do not match.".into(),
                        ));
                    }
                    hex_color(&m.color)?;
                    if !ed.doc.materials.contains_key(&m.id) {
                        ed.put_material(m.clone());
                    }
                }
                ed.put_asset(asset.clone());
            }
            let a = ed.doc.assets[&asset.id].clone();
            let material = match a.materials.first() {
                Some(m) => m.clone(),
                None => {
                    ensure_builtin(ed, "paint-white")?;
                    "paint-white".to_string()
                }
            };
            let f = Furniture {
                id: FurnitureId::new(),
                level,
                kind: FurnitureKind::Imported,
                name: a.name.clone(),
                position: finite(position)?,
                rotation: angle(rotation)?,
                size,
                elevation,
                material: material.clone(),
                accent_material: material,
                color: None,
                light: None,
                asset: Some(a.id.clone()),
            };
            validate_furniture(ed.doc, &f)?;
            ed.put_furniture(f);
            Ok(())
        }
        Command::PurgeUnusedAssets => {
            let used: std::collections::BTreeSet<String> =
                ed.doc
                    .furniture
                    .values()
                    .filter_map(|f| f.asset.clone())
                    .chain(ed.doc.materials.values().filter_map(|m| {
                        image_texture_asset(m.texture.as_deref()?).map(String::from)
                    }))
                    .collect();
            let unused: Vec<ProjectAsset> = ed
                .doc
                .assets
                .values()
                .filter(|a| !used.contains(&a.id))
                .cloned()
                .collect();
            if unused.is_empty() {
                return Err(CoreError::NoOp);
            }
            for a in unused {
                for m in &a.materials {
                    ed.remove_material(m);
                }
                ed.remove_asset(&a.id);
            }
            Ok(())
        }
        Command::AddFence {
            level,
            points,
            style,
        } => {
            ed.doc
                .level(level)
                .ok_or(CoreError::NotFound { kind: "floor" })?;
            let material = fence_material(style);
            ensure_builtin(ed, material)?;
            let f = Fence {
                id: FenceId::new(),
                level,
                points: points.into_iter().map(finite).collect::<CoreResult<_>>()?,
                height: if style == FenceStyle::Masonry {
                    1.6
                } else {
                    1.2
                },
                style,
                post_spacing: if style == FenceStyle::Masonry {
                    3.0
                } else {
                    2.0
                },
                material: material.into(),
            };
            validate_fence(ed.doc, &f)?;
            ed.put_fence(f);
            Ok(())
        }
        Command::UpdateFence { id, patch } => {
            let mut f = ed
                .doc
                .fences
                .get(&id)
                .cloned()
                .ok_or(CoreError::NotFound { kind: "fence" })?;
            if let Some(v) = patch.points {
                f.points = v.into_iter().map(finite).collect::<CoreResult<_>>()?;
            }
            if let Some(v) = patch.height {
                f.height = v;
            }
            if let Some(v) = patch.style {
                f.style = v;
            }
            if let Some(v) = patch.post_spacing {
                f.post_spacing = v;
            }
            if let Some(v) = patch.material {
                f.material = v;
            }
            validate_fence(ed.doc, &f)?;
            ed.put_fence(f);
            Ok(())
        }
        Command::AddStructure {
            level,
            kind,
            center,
            size,
            rotation,
        } => {
            ed.doc
                .level(level)
                .ok_or(CoreError::NotFound { kind: "floor" })?;
            let (material, cover) = match kind {
                StructureKind::Canopy => ("metal-black", "roof-metal-grey"),
                StructureKind::Pergola => ("wood-oak", "wood-oak"),
            };
            ensure_builtin(ed, material)?;
            ensure_builtin(ed, cover)?;
            let s = Structure {
                id: StructureId::new(),
                level,
                kind,
                center: finite(center)?,
                size,
                rotation: angle(rotation)?,
                height: if kind == StructureKind::Canopy {
                    2.4
                } else {
                    2.6
                },
                thickness: 0.08,
                pitch: if kind == StructureKind::Canopy {
                    8.0
                } else {
                    0.0
                },
                posts: false,
                spacing: 0.5,
                material: material.into(),
                cover_material: cover.into(),
            };
            validate_structure(ed.doc, &s)?;
            ed.put_structure(s);
            Ok(())
        }
        Command::UpdateStructure { id, patch } => {
            let mut s = ed
                .doc
                .structures
                .get(&id)
                .cloned()
                .ok_or(CoreError::NotFound {
                    kind: "canopy or pergola",
                })?;
            if let Some(v) = patch.center {
                s.center = finite(v)?;
            }
            if let Some(v) = patch.size {
                s.size = v;
            }
            if let Some(v) = patch.rotation {
                s.rotation = angle(v)?;
            }
            if let Some(v) = patch.height {
                s.height = v;
            }
            if let Some(v) = patch.thickness {
                s.thickness = v;
            }
            if let Some(v) = patch.pitch {
                s.pitch = v;
            }
            if let Some(v) = patch.posts {
                s.posts = v;
            }
            if let Some(v) = patch.spacing {
                s.spacing = v;
            }
            if let Some(v) = patch.material {
                s.material = v;
            }
            if let Some(v) = patch.cover_material {
                s.cover_material = v;
            }
            validate_structure(ed.doc, &s)?;
            ed.put_structure(s);
            Ok(())
        }
        Command::AddRoof {
            level,
            center,
            size,
            rotation,
            shape,
        } => {
            ed.doc
                .level(level)
                .ok_or(CoreError::NotFound { kind: "floor" })?;
            let r = new_roof(ed.doc, level, finite(center)?, size, rotation, shape);
            validate_roof(&r)?;
            ed.put_roof(r);
            Ok(())
        }
        Command::AutoRoof { level, shape } => {
            ed.doc
                .level(level)
                .ok_or(CoreError::NotFound { kind: "floor" })?;
            let fit = footprint(ed.doc, level).ok_or_else(|| {
                CoreError::InvalidValue(
                    "Draw the exterior walls of this floor first, then add the roof.".into(),
                )
            })?;
            let mut r = new_roof(ed.doc, level, fit.center, fit.size, fit.rotation, shape);
            r.outline = fit
                .outline
                .filter(|o| hds_geometry::roof::outline_problem(shape, o).is_none());
            r.follow_walls = true;
            validate_roof(&r)?;
            ed.put_roof(r);
            Ok(())
        }
        Command::AddRoofOutline {
            level,
            points,
            shape,
        } => {
            ed.doc
                .level(level)
                .ok_or(CoreError::NotFound { kind: "floor" })?;
            let points: Vec<DVec2> = points.into_iter().map(finite).collect::<CoreResult<_>>()?;
            if let Some(why) = hds_geometry::roof::outline_problem(shape, &points) {
                return Err(CoreError::InvalidValue(why.into()));
            }
            let (min, max) = hds_geometry::polygon::bbox(&points);
            let mid = (min + max) * 0.5;
            let mut r = new_roof(ed.doc, level, mid, max - min, 0.0, shape);
            r.outline = Some(points.iter().map(|p| *p - mid).collect());
            validate_roof(&r)?;
            ed.put_roof(r);
            Ok(())
        }
        Command::UpdateRoof { id, patch } => {
            let mut r = ed
                .doc
                .roofs
                .get(&id)
                .cloned()
                .ok_or(CoreError::NotFound { kind: "roof" })?;
            if patch.turn_ridge {
                turn_roof(&mut r);
            }
            // Placing the roof by hand stops it following the walls.
            if patch.center.is_some() || patch.size.is_some() || patch.rotation.is_some() {
                r.follow_walls = false;
            }
            if let Some(f) = patch.follow_walls {
                r.follow_walls = f;
                if f {
                    refit_roof(ed.doc, &mut r);
                }
            }
            if let (Some(new), Some(o)) = (patch.size, &mut r.outline) {
                // Polygon roofs scale with their size.
                if new.x > 0.0 && new.y > 0.0 && r.size.x > 0.0 && r.size.y > 0.0 {
                    let f = new / r.size;
                    for p in o.iter_mut() {
                        *p *= f;
                    }
                }
            }
            if let Some(v) = patch.center {
                r.center = finite(v)?;
            }
            if let Some(v) = patch.size {
                r.size = v;
            }
            if let Some(v) = patch.rotation {
                r.rotation = v;
            }
            if let Some(v) = patch.shape {
                r.shape = v;
                if r.follow_walls {
                    // The new shape may (not) support an angled outline.
                    refit_roof(ed.doc, &mut r);
                }
            }
            if let Some(c) = patch.color {
                r.color = if c.is_empty() {
                    None
                } else {
                    hex_color(&c)?;
                    Some(c)
                };
            }
            if let Some(v) = patch.pitch {
                r.pitch = v;
            }
            if let Some(v) = patch.overhang {
                r.overhang = v;
            }
            if let Some(v) = patch.thickness {
                r.thickness = v;
            }
            if let Some(v) = patch.base_offset {
                r.base_offset = v;
            }
            if let Some(m) = patch.material {
                if !ed.doc.materials.contains_key(&m) {
                    return Err(CoreError::NotFound { kind: "material" });
                }
                r.material = m;
            }
            validate_roof(&r)?;
            ed.put_roof(r);
            Ok(())
        }
        Command::AddBalcony {
            level,
            kind,
            center,
            size,
            rotation,
        } => {
            ed.doc
                .level(level)
                .ok_or(CoreError::NotFound { kind: "floor" })?;
            let b = Balcony {
                id: BalconyId::new(),
                level,
                kind,
                center: finite(center)?,
                size,
                rotation,
                thickness: ed.doc.settings.slab_thickness.max(0.05),
                material: if kind == BalconyKind::Terrace {
                    "stone-natural".into()
                } else {
                    "ceramic-light".into()
                },
                railing: kind == BalconyKind::Balcony,
                railing_height: 1.0,
            };
            validate_balcony(&b)?;
            ed.put_balcony(b);
            Ok(())
        }
        Command::UpdateBalcony { id, patch } => {
            let mut b = ed
                .doc
                .balconies
                .get(&id)
                .cloned()
                .ok_or(CoreError::NotFound { kind: "balcony" })?;
            if let Some(v) = patch.kind {
                b.kind = v;
            }
            if let Some(v) = patch.center {
                b.center = finite(v)?;
            }
            if let Some(v) = patch.size {
                b.size = v;
            }
            if let Some(v) = patch.rotation {
                b.rotation = v;
            }
            if let Some(v) = patch.thickness {
                b.thickness = v;
            }
            if let Some(v) = patch.railing {
                b.railing = v;
            }
            if let Some(v) = patch.railing_height {
                b.railing_height = v;
            }
            if let Some(m) = patch.material {
                if !ed.doc.materials.contains_key(&m) {
                    return Err(CoreError::NotFound { kind: "material" });
                }
                b.material = m;
            }
            validate_balcony(&b)?;
            ed.put_balcony(b);
            Ok(())
        }
        Command::ApplyFacadeStyle { style, roofs } => {
            let spec = crate::styles::spec(style);
            // Projects created before a material existed get it added.
            for id in [spec.exterior, spec.frame, spec.door, spec.roof_material] {
                if !ed.doc.materials.contains_key(id) {
                    let m = crate::materials::builtin_materials()
                        .into_iter()
                        .find(|m| m.id == id)
                        .ok_or(CoreError::NotFound { kind: "material" })?;
                    ed.put_material(m);
                }
            }
            let s = ed.settings_mut();
            s.default_exterior_material = spec.exterior.into();
            s.window_frame_material = spec.frame.into();
            s.door_material = spec.door.into();
            s.facade_style = Some(style);
            if roofs {
                let ids: Vec<RoofId> = ed.doc.roofs.keys().copied().collect();
                for id in ids {
                    let mut r = ed.doc.roofs[&id].clone();
                    r.shape = spec.roof_shape;
                    r.pitch = if spec.roof_shape == RoofShape::Flat {
                        r.pitch
                    } else {
                        spec.pitch
                    };
                    r.overhang = spec.overhang;
                    r.material = spec.roof_material.into();
                    ed.put_roof(r);
                }
            }
            Ok(())
        }
        Command::AddStair {
            level,
            position,
            direction,
            run,
            width,
        } => {
            ed.doc
                .level(level)
                .ok_or(CoreError::NotFound { kind: "floor" })?;
            let s = Stair {
                id: StairId::new(),
                level,
                position: finite(position)?,
                direction,
                width: width.unwrap_or(1.0),
                shape: StairShape::Straight,
                run,
                second_run: 1.5,
                turn: TurnSide::Left,
                material: crate::materials::DEFAULT_FLOOR_MATERIAL.into(),
                railing: true,
            };
            validate_stair(&s)?;
            ed.put_stair(s);
            Ok(())
        }
        Command::UpdateStair { id, patch } => {
            let mut s = ed
                .doc
                .stairs
                .get(&id)
                .cloned()
                .ok_or(CoreError::NotFound { kind: "stair" })?;
            if let Some(v) = patch.position {
                s.position = finite(v)?;
            }
            if let Some(v) = patch.direction {
                s.direction = v;
            }
            if let Some(v) = patch.width {
                s.width = v;
            }
            if let Some(v) = patch.shape {
                s.shape = v;
            }
            if let Some(v) = patch.run {
                s.run = v;
            }
            if let Some(v) = patch.second_run {
                s.second_run = v;
            }
            if let Some(v) = patch.turn {
                s.turn = v;
            }
            if let Some(v) = patch.railing {
                s.railing = v;
            }
            if let Some(m) = patch.material {
                if !ed.doc.materials.contains_key(&m) {
                    return Err(CoreError::NotFound { kind: "material" });
                }
                s.material = m;
            }
            validate_stair(&s)?;
            ed.put_stair(s);
            Ok(())
        }
        Command::TransferToLevel {
            elements,
            target,
            copy,
        } => {
            ed.doc
                .level(target)
                .ok_or(CoreError::NotFound { kind: "floor" })?;
            for id in elements.walls {
                let w = ed
                    .doc
                    .walls
                    .get(&id)
                    .cloned()
                    .ok_or(CoreError::NotFound { kind: "wall" })?;
                let ops: Vec<Opening> = ed.doc.openings_on_wall(id).cloned().collect();
                if copy {
                    let nw = Wall {
                        id: WallId::new(),
                        level: target,
                        ..w
                    };
                    let nid = nw.id;
                    ed.put_wall(nw);
                    for o in ops {
                        ed.put_opening(Opening {
                            id: OpeningId::new(),
                            wall: nid,
                            ..o
                        });
                    }
                } else {
                    ed.put_wall(Wall { level: target, ..w });
                }
                // Openings must still fit under the target floor height.
                let wid = if copy { None } else { Some(id) };
                if let Some(wid) = wid {
                    fit_openings(ed, wid)?;
                }
            }
            for id in elements.columns {
                let c = ed
                    .doc
                    .columns
                    .get(&id)
                    .cloned()
                    .ok_or(CoreError::NotFound { kind: "column" })?;
                ed.put_column(Column {
                    id: if copy { ColumnId::new() } else { id },
                    level: target,
                    ..c
                });
            }
            for id in elements.stairs {
                let s = ed
                    .doc
                    .stairs
                    .get(&id)
                    .cloned()
                    .ok_or(CoreError::NotFound { kind: "stair" })?;
                ed.put_stair(Stair {
                    id: if copy { StairId::new() } else { id },
                    level: target,
                    ..s
                });
            }
            for id in elements.roofs {
                let r = ed
                    .doc
                    .roofs
                    .get(&id)
                    .cloned()
                    .ok_or(CoreError::NotFound { kind: "roof" })?;
                ed.put_roof(Roof {
                    id: if copy { RoofId::new() } else { id },
                    level: target,
                    ..r
                });
            }
            for id in elements.balconies {
                let b = ed
                    .doc
                    .balconies
                    .get(&id)
                    .cloned()
                    .ok_or(CoreError::NotFound { kind: "balcony" })?;
                ed.put_balcony(Balcony {
                    id: if copy { BalconyId::new() } else { id },
                    level: target,
                    ..b
                });
            }
            for id in elements.annotations {
                let a = ed
                    .doc
                    .annotations
                    .get(&id)
                    .cloned()
                    .ok_or(CoreError::NotFound { kind: "annotation" })?;
                ed.put_annotation(Annotation {
                    id: if copy { AnnotationId::new() } else { id },
                    level: target,
                    ..a
                });
            }
            for id in elements.furniture {
                let f = ed
                    .doc
                    .furniture
                    .get(&id)
                    .cloned()
                    .ok_or(CoreError::NotFound { kind: "furniture" })?;
                ed.put_furniture(Furniture {
                    id: if copy { FurnitureId::new() } else { id },
                    level: target,
                    ..f
                });
            }
            for id in elements.fences {
                let f = ed
                    .doc
                    .fences
                    .get(&id)
                    .cloned()
                    .ok_or(CoreError::NotFound { kind: "fence" })?;
                ed.put_fence(Fence {
                    id: if copy { FenceId::new() } else { id },
                    level: target,
                    ..f
                });
            }
            for id in elements.structures {
                let s = ed
                    .doc
                    .structures
                    .get(&id)
                    .cloned()
                    .ok_or(CoreError::NotFound {
                        kind: "canopy or pergola",
                    })?;
                ed.put_structure(Structure {
                    id: if copy { StructureId::new() } else { id },
                    level: target,
                    ..s
                });
            }
            // Validate every opening on walls now on the target floor.
            let targets: Vec<Opening> = ed
                .doc
                .openings
                .values()
                .filter(|o| ed.doc.walls.get(&o.wall).is_some_and(|w| w.level == target))
                .cloned()
                .collect();
            for o in targets {
                validate_opening(ed.doc, &o)?;
            }
            Ok(())
        }
        Command::AddColumn {
            level,
            position,
            size,
            shape,
        } => {
            ed.doc
                .level(level)
                .ok_or(CoreError::NotFound { kind: "floor" })?;
            let size = size.unwrap_or(DVec2::splat(0.3));
            let c = Column {
                id: ColumnId::new(),
                level,
                position: finite(position)?,
                size,
                rotation: 0.0,
                shape,
                height: None,
                structural: true,
                material: crate::materials::DEFAULT_SLAB_MATERIAL.into(),
            };
            validate_column(&c)?;
            ed.put_column(c);
            Ok(())
        }
        Command::UpdateColumn { id, patch } => {
            let mut c = ed
                .doc
                .columns
                .get(&id)
                .cloned()
                .ok_or(CoreError::NotFound { kind: "column" })?;
            if let Some(v) = patch.position {
                c.position = finite(v)?;
            }
            if let Some(v) = patch.size {
                c.size = v;
            }
            if let Some(v) = patch.rotation {
                if !v.is_finite() {
                    return Err(CoreError::InvalidValue("Invalid rotation.".into()));
                }
                c.rotation = v.rem_euclid(360.0);
            }
            if let Some(v) = patch.shape {
                c.shape = v;
            }
            if let Some(v) = patch.height {
                c.height = Some(positive("Column height", v, 0.1, 30.0)?);
            }
            if patch.follow_level_height == Some(true) {
                c.height = None;
            }
            if let Some(v) = patch.structural {
                c.structural = v;
            }
            if let Some(m) = patch.material {
                if !ed.doc.materials.contains_key(&m) {
                    return Err(CoreError::NotFound { kind: "material" });
                }
                c.material = m;
            }
            validate_column(&c)?;
            ed.put_column(c);
            Ok(())
        }
        Command::AddAnnotation { level, kind } => {
            ed.doc
                .level(level)
                .ok_or(CoreError::NotFound { kind: "floor" })?;
            let a = Annotation {
                id: AnnotationId::new(),
                level,
                kind,
            };
            validate_annotation(&a.kind)?;
            ed.put_annotation(a);
            Ok(())
        }
        Command::UpdateAnnotation { id, kind } => {
            let mut a = ed
                .doc
                .annotations
                .get(&id)
                .cloned()
                .ok_or(CoreError::NotFound { kind: "annotation" })?;
            validate_annotation(&kind)?;
            a.kind = kind;
            ed.put_annotation(a);
            Ok(())
        }
        Command::AddOpening {
            wall,
            kind,
            offset,
            width,
            height,
            sill,
        } => {
            let (dw, dh, ds) = kind.defaults();
            let o = Opening {
                id: OpeningId::new(),
                wall,
                kind,
                offset,
                width: width.unwrap_or(dw),
                height: height.unwrap_or(dh),
                sill: sill.unwrap_or(ds),
                flip: false,
            };
            let o = clamp_opening(ed.doc, o)?;
            validate_opening(ed.doc, &o)?;
            ed.put_opening(o);
            Ok(())
        }
        Command::UpdateOpening { id, patch } => {
            let mut o = ed
                .doc
                .openings
                .get(&id)
                .cloned()
                .ok_or(CoreError::NotFound {
                    kind: "door or window",
                })?;
            if let Some(k) = patch.kind {
                o.kind = k;
            }
            if let Some(v) = patch.offset {
                o.offset = v;
            }
            if let Some(v) = patch.width {
                o.width = v;
            }
            if let Some(v) = patch.height {
                o.height = v;
            }
            if let Some(v) = patch.sill {
                o.sill = v;
            }
            if let Some(v) = patch.flip {
                o.flip = v;
            }
            validate_opening(ed.doc, &o)?;
            ed.put_opening(o);
            Ok(())
        }
        Command::AddLevel { name, copy_from } => {
            let top = ed.doc.levels.last().cloned().ok_or(CoreError::LastLevel)?;
            let slab = ed.doc.settings.slab_thickness;
            let n = ed.doc.levels.len();
            let lvl = Level {
                id: LevelId::new(),
                name: name.unwrap_or_else(|| ordinal_floor_name(n)),
                elevation: top.elevation + top.height + slab,
                height: top.height,
                slab_thickness: slab,
                visible: true,
            };
            let new_id = lvl.id;
            ed.levels_mut().push(lvl);
            // The roof stays on top of the building: roofs of the previous
            // top floor move up onto the new floor.
            let roofs: Vec<Roof> = ed
                .doc
                .roofs
                .values()
                .filter(|r| r.level == top.id)
                .cloned()
                .collect();
            for r in roofs {
                ed.put_roof(Roof { level: new_id, ..r });
            }
            if let Some(src) = copy_from {
                ed.doc
                    .level(src)
                    .ok_or(CoreError::NotFound { kind: "floor" })?;
                let walls: Vec<Wall> = ed.doc.walls_on(src).cloned().collect();
                for w in walls {
                    let old = w.id;
                    let nw = Wall {
                        id: WallId::new(),
                        level: new_id,
                        ..w
                    };
                    let nid = nw.id;
                    ed.put_wall(nw);
                    let ops: Vec<Opening> = ed.doc.openings_on_wall(old).cloned().collect();
                    for o in ops {
                        ed.put_opening(Opening {
                            id: OpeningId::new(),
                            wall: nid,
                            ..o
                        });
                    }
                }
                let tags: Vec<RoomTag> = ed
                    .doc
                    .room_tags
                    .values()
                    .filter(|t| t.level == src)
                    .cloned()
                    .collect();
                for t in tags {
                    ed.put_tag(RoomTag {
                        id: RoomTagId::new(),
                        level: new_id,
                        ..t
                    });
                }
                let cols: Vec<Column> = ed
                    .doc
                    .columns
                    .values()
                    .filter(|c| c.level == src)
                    .cloned()
                    .collect();
                for c in cols {
                    ed.put_column(Column {
                        id: ColumnId::new(),
                        level: new_id,
                        ..c
                    });
                }
                // Stairs continue upwards in the copied floor.
                let stairs: Vec<Stair> = ed
                    .doc
                    .stairs
                    .values()
                    .filter(|s| s.level == src)
                    .cloned()
                    .collect();
                for s in stairs {
                    ed.put_stair(Stair {
                        id: StairId::new(),
                        level: new_id,
                        ..s
                    });
                }
                let furniture: Vec<Furniture> = ed
                    .doc
                    .furniture
                    .values()
                    .filter(|f| f.level == src)
                    .cloned()
                    .collect();
                for f in furniture {
                    ed.put_furniture(Furniture {
                        id: FurnitureId::new(),
                        level: new_id,
                        ..f
                    });
                }
            }
            Ok(())
        }
        Command::UpdateLevel { id, patch } => {
            let idx = ed
                .doc
                .levels
                .iter()
                .position(|l| l.id == id)
                .ok_or(CoreError::NotFound { kind: "floor" })?;
            let old = ed.doc.levels[idx].clone();
            let mut l = old.clone();
            if let Some(v) = patch.name {
                l.name = v;
            }
            if let Some(v) = patch.elevation {
                if !v.is_finite() {
                    return Err(CoreError::InvalidValue("Invalid elevation.".into()));
                }
                l.elevation = v;
            }
            if let Some(v) = patch.height {
                l.height = positive("Floor height", v, 1.5, 30.0)?;
            }
            if let Some(v) = patch.slab_thickness {
                l.slab_thickness = positive("Slab thickness", v, 0.0, 2.0)?;
            }
            if let Some(v) = patch.visible {
                l.visible = v;
            }
            // Floors above shift so the stack stays consistent.
            let shift = (l.elevation + l.height) - (old.elevation + old.height);
            let levels = ed.levels_mut();
            levels[idx] = l;
            if shift.abs() > 1e-12 {
                for above in levels.iter_mut().skip(idx + 1) {
                    above.elevation += shift;
                }
            }
            Ok(())
        }
        Command::DeleteLevel { id } => {
            if ed.doc.levels.len() <= 1 {
                return Err(CoreError::LastLevel);
            }
            ed.doc
                .level(id)
                .ok_or(CoreError::NotFound { kind: "floor" })?;
            let walls: Vec<WallId> = ed.doc.walls_on(id).map(|w| w.id).collect();
            for w in walls {
                let ops: Vec<OpeningId> = ed.doc.openings_on_wall(w).map(|o| o.id).collect();
                for o in ops {
                    ed.remove_opening(o);
                }
                ed.remove_wall(w);
            }
            let tags: Vec<RoomTagId> = ed
                .doc
                .room_tags
                .values()
                .filter(|t| t.level == id)
                .map(|t| t.id)
                .collect();
            for t in tags {
                ed.remove_tag(t);
            }
            let cols: Vec<ColumnId> = ed
                .doc
                .columns
                .values()
                .filter(|c| c.level == id)
                .map(|c| c.id)
                .collect();
            for c in cols {
                ed.remove_column(c);
            }
            let anns: Vec<AnnotationId> = ed
                .doc
                .annotations
                .values()
                .filter(|a| a.level == id)
                .map(|a| a.id)
                .collect();
            for a in anns {
                ed.remove_annotation(a);
            }
            let stairs: Vec<StairId> = ed
                .doc
                .stairs
                .values()
                .filter(|s| s.level == id)
                .map(|s| s.id)
                .collect();
            for s in stairs {
                ed.remove_stair(s);
            }
            // Roofs drop onto the floor below (or the next floor up when the
            // ground floor is deleted) instead of disappearing.
            let idx = ed.doc.levels.iter().position(|l| l.id == id).unwrap();
            let host = if idx > 0 {
                ed.doc.levels[idx - 1].id
            } else {
                ed.doc.levels[idx + 1].id
            };
            let roofs: Vec<Roof> = ed
                .doc
                .roofs
                .values()
                .filter(|r| r.level == id)
                .cloned()
                .collect();
            for r in roofs {
                ed.put_roof(Roof { level: host, ..r });
            }
            let bals: Vec<BalconyId> = ed
                .doc
                .balconies
                .values()
                .filter(|b| b.level == id)
                .map(|b| b.id)
                .collect();
            for b in bals {
                ed.remove_balcony(b);
            }
            let furniture: Vec<FurnitureId> = ed
                .doc
                .furniture
                .values()
                .filter(|f| f.level == id)
                .map(|f| f.id)
                .collect();
            for f in furniture {
                ed.remove_furniture(f);
            }
            let fences: Vec<FenceId> = ed
                .doc
                .fences
                .values()
                .filter(|f| f.level == id)
                .map(|f| f.id)
                .collect();
            for f in fences {
                ed.remove_fence(f);
            }
            let structures: Vec<StructureId> = ed
                .doc
                .structures
                .values()
                .filter(|s| s.level == id)
                .map(|s| s.id)
                .collect();
            for s in structures {
                ed.remove_structure(s);
            }
            ed.levels_mut().retain(|l| l.id != id);
            Ok(())
        }
        Command::SetRoomTag {
            id,
            level,
            anchor,
            name,
            kind,
            floor_material,
        } => {
            ed.doc
                .level(level)
                .ok_or(CoreError::NotFound { kind: "floor" })?;
            if let Some(m) = &floor_material {
                if !ed.doc.materials.contains_key(m) {
                    return Err(CoreError::NotFound { kind: "material" });
                }
            }
            let id = id.unwrap_or_default();
            ed.put_tag(RoomTag {
                id,
                level,
                anchor: finite(anchor)?,
                name,
                kind,
                floor_material,
            });
            Ok(())
        }
        Command::UpdateMeta { name, description } => {
            let m = ed.meta_mut();
            if let Some(n) = name {
                m.name = n;
            }
            if let Some(d) = description {
                m.description = d;
            }
            Ok(())
        }
        Command::UpdateSettings { patch } => {
            let mut s = ed.doc.settings.clone();
            if let Some(v) = patch.display_unit {
                s.display_unit = v;
            }
            if let Some(v) = patch.default_level_height {
                s.default_level_height = positive("Floor height", v, 1.5, 30.0)?;
            }
            if let Some(v) = patch.exterior_wall_thickness {
                s.exterior_wall_thickness = positive("Wall thickness", v, 0.02, 2.0)?;
            }
            if let Some(v) = patch.interior_wall_thickness {
                s.interior_wall_thickness = positive("Wall thickness", v, 0.02, 2.0)?;
            }
            if let Some(v) = patch.slab_thickness {
                s.slab_thickness = positive("Slab thickness", v, 0.0, 2.0)?;
            }
            if let Some(m) = patch.default_exterior_material {
                if !ed.doc.materials.contains_key(&m) {
                    return Err(CoreError::NotFound { kind: "material" });
                }
                s.default_exterior_material = m;
            }
            for (value, slot) in [
                (patch.window_frame_material, &mut s.window_frame_material),
                (patch.door_material, &mut s.door_material),
            ] {
                if let Some(m) = value {
                    if !ed.doc.materials.contains_key(&m) {
                        return Err(CoreError::NotFound { kind: "material" });
                    }
                    *slot = m;
                }
            }
            if let Some(v) = patch.grid_size {
                s.grid_size = positive("Grid size", v, 0.001, 10.0)?;
            }
            *ed.settings_mut() = s;
            Ok(())
        }
        Command::UpdateRender { patch } => {
            let mut r = ed.doc.render.clone();
            if let Some(v) = patch.preset {
                r.preset = v;
            }
            if let Some(v) = patch.month {
                if !(1..=12).contains(&v) {
                    return Err(CoreError::InvalidValue("Month must be 1 to 12.".into()));
                }
                r.month = v;
            }
            if let Some(v) = patch.day {
                r.day = v;
            }
            // Clamp the day to the (possibly new) month, e.g. 31 → 30 April.
            let days = crate::model::days_in_month(r.month);
            if r.day < 1 || (patch.day.is_some() && r.day > days) {
                return Err(CoreError::InvalidValue(format!(
                    "Day must be 1 to {days} for that month."
                )));
            }
            r.day = r.day.min(days);
            if let Some(v) = patch.time {
                r.time = in_range("Time", v, 0.0, 24.0, " h")?;
            }
            if let Some(v) = patch.latitude {
                r.latitude = in_range("Latitude", v, -90.0, 90.0, "°")?;
            }
            if let Some(v) = patch.longitude {
                r.longitude = in_range("Longitude", v, -180.0, 180.0, "°")?;
            }
            if let Some(v) = patch.utc_offset {
                r.utc_offset = in_range("Time zone", v, -12.0, 14.0, " h")?;
            }
            if let Some(v) = patch.north {
                if !v.is_finite() {
                    return Err(CoreError::InvalidValue("North must be a number.".into()));
                }
                r.north = v.rem_euclid(360.0);
            }
            if let Some(v) = patch.exposure {
                r.exposure = in_range("Exposure", v, 0.1, 5.0, "")?;
            }
            *ed.render_mut() = r;
            Ok(())
        }
        Command::AddView {
            name,
            position,
            target,
            fov,
            time,
        } => {
            let v = SavedView {
                id: ViewId::new(),
                name,
                position,
                target,
                fov,
                time,
            };
            validate_view(&v)?;
            ed.views_mut().push(v);
            Ok(())
        }
        Command::UpdateView { id, patch } => {
            let i = ed
                .doc
                .views
                .iter()
                .position(|v| v.id == id)
                .ok_or(CoreError::NotFound { kind: "view" })?;
            let mut v = ed.doc.views[i].clone();
            if let Some(n) = patch.name {
                v.name = n;
            }
            if let Some(p) = patch.position {
                v.position = p;
            }
            if let Some(t) = patch.target {
                v.target = t;
            }
            if let Some(f) = patch.fov {
                v.fov = f;
            }
            if let Some(t) = patch.time {
                v.time = t;
            }
            validate_view(&v)?;
            ed.views_mut()[i] = v;
            Ok(())
        }
        Command::DeleteView { id } => {
            let views = ed.views_mut();
            let before = views.len();
            views.retain(|v| v.id != id);
            if views.len() == before {
                return Err(CoreError::NotFound { kind: "view" });
            }
            Ok(())
        }
        Command::UpsertMaterial { material } => {
            validate_material(&material)?;
            ed.put_material(material);
            Ok(())
        }
        Command::AddImageMaterial { asset, material } => {
            validate_material(&material)?;
            let shows_asset = material.texture.as_deref().and_then(image_texture_asset)
                == Some(asset.id.as_str());
            if asset.format != "image" || !shows_asset {
                return Err(CoreError::InvalidValue(
                    "The material does not show the imported picture.".into(),
                ));
            }
            if ed.doc.materials.contains_key(&material.id) {
                return Err(CoreError::InvalidValue(
                    "A material with this id exists already.".into(),
                ));
            }
            if !ed.doc.assets.contains_key(&asset.id) {
                ed.put_asset(asset);
            }
            ed.put_material(material);
            Ok(())
        }
        Command::DeleteMaterial { id } => {
            let m = ed
                .doc
                .materials
                .get(&id)
                .cloned()
                .ok_or(CoreError::NotFound { kind: "material" })?;
            if m.category == MaterialCategory::Imported
                || crate::materials::builtin_materials()
                    .iter()
                    .any(|b| b.id == id)
            {
                return Err(CoreError::InvalidValue(
                    "Built-in materials cannot be deleted.".into(),
                ));
            }
            if material_in_use(ed.doc, &id) {
                return Err(CoreError::InvalidValue(format!(
                    "\"{}\" is still used in the design. Choose another material there first.",
                    m.name
                )));
            }
            ed.remove_material(&id);
            // The picture goes with its last material.
            if let Some(a) = m.texture.as_deref().and_then(image_texture_asset) {
                let shared = ed
                    .doc
                    .materials
                    .values()
                    .any(|o| o.texture.as_deref().and_then(image_texture_asset) == Some(a));
                if !shared {
                    ed.remove_asset(a);
                }
            }
            Ok(())
        }
    }
}

fn validate_material(material: &Material) -> CoreResult<()> {
    if material.id.trim().is_empty() || material.name.trim().is_empty() {
        return Err(CoreError::InvalidValue(
            "Material name cannot be empty.".into(),
        ));
    }
    positive("Texture size", material.texture_scale, 0.01, 100.0)?;
    for (n, v) in [
        ("Roughness", material.roughness),
        ("Metalness", material.metalness),
        ("Opacity", material.opacity),
    ] {
        if !(0.0..=1.0).contains(&v) {
            return Err(CoreError::InvalidValue(format!(
                "{n} must be between 0 and 1."
            )));
        }
    }
    let valid_hex = material.color.len() == 7
        && material.color.starts_with('#')
        && material.color[1..].chars().all(|c| c.is_ascii_hexdigit());
    if !valid_hex {
        return Err(CoreError::InvalidValue(
            "Colour must look like #a1b2c3.".into(),
        ));
    }
    if material
        .texture_offset
        .iter()
        .any(|v| !v.is_finite() || v.abs() > 1000.0)
    {
        return Err(CoreError::InvalidValue("Invalid texture shift.".into()));
    }
    Ok(())
}

fn ordinal_floor_name(index: usize) -> String {
    match index {
        0 => "Ground floor".into(),
        1 => "First floor".into(),
        2 => "Second floor".into(),
        3 => "Third floor".into(),
        n => format!("Floor {n}"),
    }
}

/// Add one wall segment, merging endpoints with nearby nodes and skipping
/// parts that overlap existing collinear walls. Returns walls added.
fn add_wall_segment(
    ed: &mut Editor,
    level: LevelId,
    a: DVec2,
    b: DVec2,
    thickness: f64,
    kind: WallKind,
) -> usize {
    let snap = |p: DVec2, doc: &Document| -> DVec2 {
        doc.walls_on(level)
            .flat_map(|w| [w.start, w.end])
            .filter(|q| q.distance(p) < NODE_MERGE_DISTANCE)
            .min_by(|x, y| x.distance(p).partial_cmp(&y.distance(p)).unwrap())
            .unwrap_or(p)
    };
    let a = snap(a, ed.doc);
    let b = snap(b, ed.doc);
    let len = a.distance(b);
    if len < MIN_WALL_LENGTH {
        return 0;
    }
    let d = (b - a) / len;
    let n = DVec2::new(-d.y, d.x);
    // Covered parameter intervals (in metres along a->b).
    let mut covered: Vec<(f64, f64)> = ed
        .doc
        .walls_on(level)
        .filter(|w| {
            (w.start - a).dot(n).abs() < COLLINEAR_EPS && (w.end - a).dot(n).abs() < COLLINEAR_EPS
        })
        .map(|w| {
            let (s, e) = ((w.start - a).dot(d), (w.end - a).dot(d));
            (s.min(e).max(0.0), s.max(e).min(len))
        })
        .filter(|(s, e)| e - s > 1e-6)
        .collect();
    covered.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap());
    let mut free = Vec::new();
    let mut cur = 0.0;
    for (s, e) in covered {
        if s > cur {
            free.push((cur, s));
        }
        cur = cur.max(e);
    }
    if cur < len {
        free.push((cur, len));
    }
    let material = ed.doc.settings.default_wall_material.clone();
    let mut added = 0;
    for (s, e) in free {
        if e - s < MIN_WALL_LENGTH {
            continue;
        }
        let start = if s < 1e-9 { a } else { snap(a + d * s, ed.doc) };
        let end = if (len - e).abs() < 1e-9 {
            b
        } else {
            snap(a + d * e, ed.doc)
        };
        ed.put_wall(Wall {
            id: WallId::new(),
            level,
            start,
            end,
            thickness,
            height: None,
            kind,
            structural: kind == WallKind::Exterior,
            material: material.clone(),
            exterior_material: None,
            color: None,
        });
        added += 1;
    }
    added
}

fn move_node(
    ed: &mut Editor,
    level: LevelId,
    from: DVec2,
    to: DVec2,
    _skip: Option<WallId>,
) -> CoreResult<()> {
    let affected: Vec<Wall> = ed
        .doc
        .walls_on(level)
        .filter(|w| {
            w.start.distance(from) < NODE_MERGE_DISTANCE
                || w.end.distance(from) < NODE_MERGE_DISTANCE
        })
        .cloned()
        .collect();
    if affected.is_empty() {
        return Err(CoreError::NotFound { kind: "corner" });
    }
    for mut w in affected {
        let id = w.id;
        if w.start.distance(from) < NODE_MERGE_DISTANCE {
            w.start = to;
        }
        if w.end.distance(from) < NODE_MERGE_DISTANCE {
            w.end = to;
        }
        if w.length() < MIN_WALL_LENGTH {
            return Err(CoreError::WallTooShort {
                min_cm: MIN_WALL_LENGTH * 100.0,
            });
        }
        ed.put_wall(w);
        fit_openings(ed, id)?;
    }
    Ok(())
}

/// After a wall changed, slide its openings back inside it if needed.
fn fit_openings(ed: &mut Editor, wall: WallId) -> CoreResult<()> {
    let ops: Vec<Opening> = ed.doc.openings_on_wall(wall).cloned().collect();
    for o in ops {
        let fixed = clamp_opening(ed.doc, o)?;
        validate_opening(ed.doc, &fixed)?;
        if ed.doc.openings.get(&fixed.id) != Some(&fixed) {
            ed.put_opening(fixed);
        }
    }
    Ok(())
}

fn clamp_opening(doc: &Document, mut o: Opening) -> CoreResult<Opening> {
    let w = doc
        .walls
        .get(&o.wall)
        .ok_or(CoreError::NotFound { kind: "wall" })?;
    let len = w.length();
    if o.width > len {
        return Err(CoreError::OpeningDoesNotFit(o.kind.label()));
    }
    o.offset = o.offset.clamp(o.width * 0.5, len - o.width * 0.5);
    Ok(o)
}

fn new_roof(
    doc: &Document,
    level: LevelId,
    center: DVec2,
    size: DVec2,
    rotation: f64,
    shape: RoofShape,
) -> Roof {
    // Defaults follow the current facade style when one was applied.
    let (pitch, overhang, material) = match doc.settings.facade_style {
        Some(st) => {
            let s = crate::styles::spec(st);
            (
                if s.roof_shape == RoofShape::Flat {
                    30.0
                } else {
                    s.pitch
                },
                s.overhang,
                s.roof_material.to_string(),
            )
        }
        None => (30.0, 0.5, "roof-clay".to_string()),
    };
    let material = if doc.materials.contains_key(&material) {
        material
    } else {
        "concrete".into()
    };
    Roof {
        id: RoofId::new(),
        level,
        center,
        size,
        rotation,
        shape,
        pitch,
        overhang,
        thickness: 0.12,
        material,
        color: None,
        base_offset: 0.0,
        outline: None,
        follow_walls: false,
    }
}

/// Turn a roof's frame 90° while covering the same area.
fn turn_roof(r: &mut Roof) {
    r.rotation += 90.0;
    r.size = DVec2::new(r.size.y, r.size.x);
    // R(θ + 90°)·p' = R(θ)·p  =>  p' = R(-90°)·p = (y, -x).
    if let Some(o) = &mut r.outline {
        for p in o.iter_mut() {
            *p = DVec2::new(p.y, -p.x);
        }
    }
}

/// Fit a roof to its floor's walls again, keeping its ridge direction (the
/// number of quarter turns from the fitted frame). Returns false when the
/// walls do not enclose a building, leaving the roof as it was.
fn refit_roof(doc: &Document, r: &mut Roof) -> bool {
    let Some(fit) = footprint(doc, r.level).filter(|f| f.closed) else {
        return false;
    };
    let turns = ((r.rotation - fit.rotation) / 90.0).round().rem_euclid(4.0) as usize;
    let mut next = Roof {
        center: fit.center,
        size: fit.size,
        rotation: fit.rotation,
        outline: fit
            .outline
            .filter(|o| hds_geometry::roof::outline_problem(r.shape, o).is_none()),
        ..r.clone()
    };
    for _ in 0..turns {
        turn_roof(&mut next);
    }
    if validate_roof(&next).is_err() {
        return false;
    }
    *r = next;
    true
}

/// After walls changed, refit the roofs that follow them on those floors
/// (inside the same command, so undo restores walls and roof together).
fn refit_following_roofs(ed: &mut Editor) {
    let levels = ed.touched_wall_levels();
    if levels.is_empty() {
        return;
    }
    let roofs: Vec<Roof> = ed
        .doc
        .roofs
        .values()
        .filter(|r| r.follow_walls && levels.contains(&r.level))
        .cloned()
        .collect();
    for mut r in roofs {
        let before = r.clone();
        if refit_roof(ed.doc, &mut r) && r != before {
            ed.put_roof(r);
        }
    }
}

/// Roof fit for a floor: oriented rectangle plus, unless the house is a
/// plain rectangle, its outline in the roof frame.
pub struct Footprint {
    pub center: DVec2,
    pub size: DVec2,
    pub rotation: f64,
    pub outline: Option<Vec<DVec2>>,
    /// The walls enclose at least one area (a building, not loose walls).
    pub closed: bool,
}

/// Fit a roof to the outer faces of a floor's walls. Uses the building
/// outline when the walls enclose rooms; otherwise the oriented rectangle
/// around the exterior walls.
pub fn footprint(doc: &Document, level: LevelId) -> Option<Footprint> {
    let (center, size, rotation) = footprint_rect(doc, level)?;
    let segs: Vec<hds_floorplan::Segment> = doc
        .walls_on(level)
        .enumerate()
        .map(|(i, w)| hds_floorplan::Segment {
            a: w.start,
            b: w.end,
            thickness: w.thickness,
            source: i,
        })
        .collect();
    let Some(outline) = hds_floorplan::outer_outlines(&segs).into_iter().next() else {
        return Some(Footprint {
            center,
            size,
            rotation,
            outline: None,
            closed: false,
        });
    };
    // Express the outline in the frame of the longest exterior wall.
    let (s, c) = rotation.to_radians().sin_cos();
    let d = DVec2::new(c, s);
    let n = DVec2::new(-s, c);
    let local: Vec<DVec2> = outline
        .iter()
        .map(|q| DVec2::new(q.dot(d), q.dot(n)))
        .collect();
    let (min, max) = hds_geometry::polygon::bbox(&local);
    let mid = (min + max) * 0.5;
    let local: Vec<DVec2> = local.iter().map(|q| *q - mid).collect();
    let orthogonal = local.len() >= 4
        && (0..local.len()).all(|i| {
            let e = local[(i + 1) % local.len()] - local[i];
            e.x.abs() < 1e-6 || e.y.abs() < 1e-6
        });
    let center = d * mid.x + n * mid.y;
    let size = max - min;
    if size.x < 0.5 || size.y < 0.5 {
        return None;
    }
    // Plain rectangles need no outline.
    let outline = (!orthogonal || local.len() > 4).then_some(local);
    Some(Footprint {
        center,
        size,
        rotation,
        outline,
        closed: true,
    })
}

/// Oriented rectangle around the outer faces of a floor's exterior walls,
/// aligned with the longest exterior wall: (centre, size, rotation degrees).
pub fn footprint_rect(doc: &Document, level: LevelId) -> Option<(DVec2, DVec2, f64)> {
    let walls: Vec<&Wall> = doc
        .walls_on(level)
        .filter(|w| w.kind == WallKind::Exterior)
        .collect();
    let walls = if walls.is_empty() {
        doc.walls_on(level).collect()
    } else {
        walls
    };
    let longest = walls
        .iter()
        .max_by(|a, b| a.length().partial_cmp(&b.length()).unwrap())?;
    let d = longest.dir();
    let n = DVec2::new(-d.y, d.x);
    let (mut min, mut max) = (DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY));
    for w in &walls {
        for p in [w.start, w.end] {
            for o in [-1.0, 1.0] {
                // Include the outer faces of the walls.
                let q = p + w.dir().perp() * (o * w.thickness * 0.5);
                let l = DVec2::new(q.dot(d), q.dot(n));
                min = min.min(l);
                max = max.max(l);
            }
        }
    }
    let size = max - min;
    if size.x < 0.5 || size.y < 0.5 {
        return None;
    }
    let mid = (min + max) * 0.5;
    Some((d * mid.x + n * mid.y, size, d.y.atan2(d.x).to_degrees()))
}

fn validate_roof(r: &Roof) -> CoreResult<()> {
    positive("Roof length", r.size.x, 0.5, 200.0)?;
    positive("Roof width", r.size.y, 0.5, 200.0)?;
    positive("Roof pitch", r.pitch, 0.0, 75.0)?;
    positive("Overhang", r.overhang, 0.0, 3.0)?;
    positive("Roof thickness", r.thickness, 0.02, 1.0)?;
    if !r.rotation.is_finite() || !r.base_offset.is_finite() || r.base_offset.abs() > 10.0 {
        return Err(CoreError::InvalidValue("Invalid roof position.".into()));
    }
    if let Some(c) = &r.color {
        hex_color(c)?;
    }
    if let Some(o) = &r.outline {
        if let Some(why) = hds_geometry::roof::outline_problem(r.shape, o) {
            return Err(CoreError::InvalidValue(why.into()));
        }
    }
    Ok(())
}

fn validate_balcony(b: &Balcony) -> CoreResult<()> {
    positive("Length", b.size.x, 0.3, 100.0)?;
    positive("Depth", b.size.y, 0.3, 100.0)?;
    positive("Thickness", b.thickness, 0.02, 1.0)?;
    positive("Railing height", b.railing_height, 0.5, 2.0)?;
    if !b.rotation.is_finite() {
        return Err(CoreError::InvalidValue("Invalid rotation.".into()));
    }
    Ok(())
}

fn validate_stair(s: &Stair) -> CoreResult<()> {
    positive("Stair width", s.width, 0.5, 5.0)?;
    positive("Stair length", s.run, 0.5, 20.0)?;
    if s.shape == StairShape::LShape {
        positive("Second flight length", s.second_run, 0.3, 20.0)?;
    }
    if !s.direction.is_finite() {
        return Err(CoreError::InvalidValue("Invalid direction.".into()));
    }
    Ok(())
}

fn validate_column(c: &Column) -> CoreResult<()> {
    positive("Column width", c.size.x, 0.05, 5.0)?;
    positive("Column depth", c.size.y, 0.05, 5.0)?;
    Ok(())
}

fn validate_annotation(k: &AnnotationKind) -> CoreResult<()> {
    match k {
        AnnotationKind::Text {
            position,
            text,
            size,
        } => {
            finite(*position)?;
            if text.trim().is_empty() {
                return Err(CoreError::InvalidValue("Text cannot be empty.".into()));
            }
            positive("Text size", *size, 0.05, 5.0)?;
        }
        AnnotationKind::Dimension { start, end, offset } => {
            finite(*start)?;
            finite(*end)?;
            if start.distance(*end) < 0.01 {
                return Err(CoreError::InvalidValue(
                    "A dimension needs two different points.".into(),
                ));
            }
            if !offset.is_finite() {
                return Err(CoreError::InvalidValue("Invalid offset.".into()));
            }
        }
    }
    Ok(())
}

/// Check that an opening lies within its wall and does not overlap others.
pub fn validate_opening(doc: &Document, o: &Opening) -> CoreResult<()> {
    let w = doc
        .walls
        .get(&o.wall)
        .ok_or(CoreError::NotFound { kind: "wall" })?;
    let level = doc
        .level(w.level)
        .ok_or(CoreError::NotFound { kind: "floor" })?;
    let label = o.kind.label();
    for (name, v) in [("Width", o.width), ("Height", o.height)] {
        if !v.is_finite() || v < 0.1 {
            return Err(CoreError::InvalidValue(format!(
                "{name} must be at least 10 cm."
            )));
        }
    }
    if !o.sill.is_finite() || o.sill < 0.0 || !o.offset.is_finite() {
        return Err(CoreError::InvalidValue("Invalid position.".into()));
    }
    let len = w.length();
    if o.offset - o.width * 0.5 < -1e-9
        || o.offset + o.width * 0.5 > len + 1e-9
        || o.sill + o.height > w.effective_height(level) + 1e-9
    {
        return Err(CoreError::OpeningDoesNotFit(label));
    }
    for other in doc.openings_on_wall(o.wall).filter(|x| x.id != o.id) {
        let sep = (other.offset - o.offset).abs();
        let horizontal = sep < (other.width + o.width) * 0.5 - 1e-9;
        let vertical = o.sill < other.sill + other.height && other.sill < o.sill + o.height;
        if horizontal && vertical {
            return Err(CoreError::OpeningOverlap(label));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(x: f64, y: f64) -> DVec2 {
        DVec2::new(x, y)
    }

    fn doc() -> (Document, LevelId) {
        let d = Document::new("Test");
        let l = d.levels[0].id;
        (d, l)
    }

    fn rect(d: &mut Document, l: LevelId, x0: f64, y0: f64, x1: f64, y1: f64) {
        execute(
            d,
            Command::AddWalls {
                level: l,
                points: vec![v(x0, y0), v(x1, y0), v(x1, y1), v(x0, y1)],
                closed: true,
                kind: WallKind::Exterior,
                thickness: None,
            },
        )
        .unwrap();
    }

    #[test]
    fn closed_rectangle_creates_four_walls() {
        let (mut d, l) = doc();
        rect(&mut d, l, 0.0, 0.0, 5.0, 4.0);
        assert_eq!(d.walls.len(), 4);
        assert!(d.walls.values().all(|w| (w.thickness - 0.15).abs() < 1e-12));
    }

    #[test]
    fn adjacent_rectangle_does_not_duplicate_shared_wall() {
        let (mut d, l) = doc();
        rect(&mut d, l, 0.0, 0.0, 5.0, 4.0);
        rect(&mut d, l, 5.0, 0.0, 8.0, 4.0);
        // Second rect shares x=5 wall: only 3 new walls.
        assert_eq!(d.walls.len(), 7);
    }

    #[test]
    fn partial_overlap_keeps_only_new_part() {
        let (mut d, l) = doc();
        execute(
            &mut d,
            Command::AddWalls {
                level: l,
                points: vec![v(0.0, 0.0), v(4.0, 0.0)],
                closed: false,
                kind: WallKind::Interior,
                thickness: None,
            },
        )
        .unwrap();
        execute(
            &mut d,
            Command::AddWalls {
                level: l,
                points: vec![v(2.0, 0.0), v(6.0, 0.0)],
                closed: false,
                kind: WallKind::Interior,
                thickness: None,
            },
        )
        .unwrap();
        let mut lens: Vec<f64> = d.walls.values().map(|w| w.length()).collect();
        lens.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert_eq!(lens.len(), 2);
        assert!((lens[0] - 2.0).abs() < 1e-9 && (lens[1] - 4.0).abs() < 1e-9);
    }

    #[test]
    fn undo_redo_roundtrip() {
        let (mut d, l) = doc();
        let original = d.clone();
        let mut h = History::new(100);
        let cs = execute(
            &mut d,
            Command::AddWalls {
                level: l,
                points: vec![v(0.0, 0.0), v(3.0, 0.0)],
                closed: false,
                kind: WallKind::Interior,
                thickness: None,
            },
        )
        .unwrap();
        h.push(cs);
        let after = d.clone();
        h.undo(&mut d);
        assert_eq!(d, original);
        h.redo(&mut d);
        assert_eq!(d, after);
    }

    use crate::history::History;

    #[test]
    fn opening_validation() {
        let (mut d, l) = doc();
        execute(
            &mut d,
            Command::AddWalls {
                level: l,
                points: vec![v(0.0, 0.0), v(3.0, 0.0)],
                closed: false,
                kind: WallKind::Exterior,
                thickness: None,
            },
        )
        .unwrap();
        let wid = *d.walls.keys().next().unwrap();
        execute(
            &mut d,
            Command::AddOpening {
                wall: wid,
                kind: OpeningKind::Door,
                offset: 1.0,
                width: None,
                height: None,
                sill: None,
            },
        )
        .unwrap();
        let overlap = execute(
            &mut d,
            Command::AddOpening {
                wall: wid,
                kind: OpeningKind::Window,
                offset: 1.2,
                width: None,
                height: None,
                sill: Some(0.5),
            },
        );
        assert!(matches!(overlap, Err(CoreError::OpeningOverlap(_))));
        let too_wide = execute(
            &mut d,
            Command::AddOpening {
                wall: wid,
                kind: OpeningKind::Window,
                offset: 2.0,
                width: Some(5.0),
                height: None,
                sill: None,
            },
        );
        assert!(matches!(too_wide, Err(CoreError::OpeningDoesNotFit(_))));
        // Offset near the end is clamped inside the wall.
        execute(
            &mut d,
            Command::AddOpening {
                wall: wid,
                kind: OpeningKind::Window,
                offset: 2.99,
                width: Some(0.6),
                height: None,
                sill: None,
            },
        )
        .unwrap();
        let w = d
            .openings
            .values()
            .find(|o| o.kind == OpeningKind::Window)
            .unwrap();
        assert!((w.offset - 2.7).abs() < 1e-9);
    }

    #[test]
    fn move_node_keeps_corner_connected() {
        let (mut d, l) = doc();
        rect(&mut d, l, 0.0, 0.0, 4.0, 4.0);
        execute(
            &mut d,
            Command::MoveNode {
                level: l,
                from: v(4.0, 4.0),
                to: v(5.0, 5.0),
            },
        )
        .unwrap();
        let at = d
            .walls
            .values()
            .filter(|w| w.start == v(5.0, 5.0) || w.end == v(5.0, 5.0))
            .count();
        assert_eq!(at, 2);
    }

    #[test]
    fn failed_command_rolls_back() {
        let (mut d, l) = doc();
        rect(&mut d, l, 0.0, 0.0, 4.0, 4.0);
        let before = d.clone();
        let r = execute(
            &mut d,
            Command::MoveNode {
                level: l,
                from: v(4.0, 4.0),
                to: v(4.0, 0.0),
            },
        );
        assert!(r.is_err());
        assert_eq!(d, before);
    }

    #[test]
    fn level_height_change_restacks_upper_floors() {
        let (mut d, l) = doc();
        execute(
            &mut d,
            Command::AddLevel {
                name: None,
                copy_from: None,
            },
        )
        .unwrap();
        let up = d.levels[1].elevation;
        execute(
            &mut d,
            Command::UpdateLevel {
                id: l,
                patch: LevelPatch {
                    height: Some(3.5),
                    ..Default::default()
                },
            },
        )
        .unwrap();
        assert!((d.levels[1].elevation - (up + 0.5)).abs() < 1e-9);
    }

    #[test]
    fn columns_and_annotations_lifecycle() {
        let (mut d, l) = doc();
        execute(
            &mut d,
            Command::AddColumn {
                level: l,
                position: v(1.0, 1.0),
                size: None,
                shape: ColumnShape::Round,
            },
        )
        .unwrap();
        let cid = *d.columns.keys().next().unwrap();
        execute(
            &mut d,
            Command::UpdateColumn {
                id: cid,
                patch: ColumnPatch {
                    rotation: Some(-90.0),
                    ..Default::default()
                },
            },
        )
        .unwrap();
        assert!((d.columns[&cid].rotation - 270.0).abs() < 1e-9);
        assert!(execute(
            &mut d,
            Command::UpdateColumn {
                id: cid,
                patch: ColumnPatch {
                    size: Some(v(0.0, 1.0)),
                    ..Default::default()
                }
            }
        )
        .is_err());
        execute(
            &mut d,
            Command::AddAnnotation {
                level: l,
                kind: AnnotationKind::Dimension {
                    start: v(0.0, 0.0),
                    end: v(3.0, 0.0),
                    offset: 0.5,
                },
            },
        )
        .unwrap();
        assert!(execute(
            &mut d,
            Command::AddAnnotation {
                level: l,
                kind: AnnotationKind::Text {
                    position: v(0.0, 0.0),
                    text: "  ".into(),
                    size: 0.3
                }
            }
        )
        .is_err());
        // Duplicating a floor copies columns (and stairs); deleting a floor removes its items.
        execute(
            &mut d,
            Command::AddLevel {
                name: None,
                copy_from: Some(l),
            },
        )
        .unwrap();
        assert_eq!(d.columns.len(), 2);
        let up = d.levels[1].id;
        execute(&mut d, Command::DeleteLevel { id: up }).unwrap();
        assert_eq!(d.columns.len(), 1);
        let aid = *d.annotations.keys().next().unwrap();
        execute(
            &mut d,
            Command::DeleteElements {
                walls: vec![],
                openings: vec![],
                room_tags: vec![],
                columns: vec![cid],
                annotations: vec![aid],
                stairs: vec![],
                roofs: vec![],
                balconies: vec![],
                furniture: vec![],
                fences: vec![],
                structures: vec![],
            },
        )
        .unwrap();
        assert!(d.columns.is_empty() && d.annotations.is_empty());
    }

    #[test]
    fn old_documents_without_new_fields_still_load() {
        let d = Document::new("x");
        let mut v = serde_json::to_value(&d).unwrap();
        v.as_object_mut().unwrap().remove("columns");
        v.as_object_mut().unwrap().remove("annotations");
        let back: Document = serde_json::from_value(v).unwrap();
        assert!(back.columns.is_empty());
    }

    #[test]
    fn material_upsert_validates_and_wall_finishes_apply() {
        let (mut d, l) = doc();
        let mut m = d.materials["brick-red"].clone();
        m.id = "custom-1".into();
        m.texture_scale = 0.0;
        assert!(execute(
            &mut d,
            Command::UpsertMaterial {
                material: m.clone()
            }
        )
        .is_err());
        m.texture_scale = 0.5;
        m.color = "red".into();
        assert!(execute(
            &mut d,
            Command::UpsertMaterial {
                material: m.clone()
            }
        )
        .is_err());
        m.color = "#aa2200".into();
        execute(&mut d, Command::UpsertMaterial { material: m }).unwrap();
        execute(
            &mut d,
            Command::AddWalls {
                level: l,
                points: vec![v(0.0, 0.0), v(3.0, 0.0)],
                closed: false,
                kind: WallKind::Exterior,
                thickness: None,
            },
        )
        .unwrap();
        let wid = *d.walls.keys().next().unwrap();
        execute(
            &mut d,
            Command::UpdateWall {
                id: wid,
                patch: WallPatch {
                    exterior_material: Some("custom-1".into()),
                    ..Default::default()
                },
            },
        )
        .unwrap();
        assert_eq!(d.walls[&wid].exterior_material.as_deref(), Some("custom-1"));
        assert!(execute(
            &mut d,
            Command::UpdateWall {
                id: wid,
                patch: WallPatch {
                    exterior_material: Some("nope".into()),
                    ..Default::default()
                }
            }
        )
        .is_err());
        execute(
            &mut d,
            Command::UpdateWall {
                id: wid,
                patch: WallPatch {
                    exterior_material: Some(String::new()),
                    ..Default::default()
                },
            },
        )
        .unwrap();
        assert!(d.walls[&wid].exterior_material.is_none());
    }

    #[test]
    fn transfer_walls_between_levels() {
        let (mut d, l) = doc();
        rect(&mut d, l, 0.0, 0.0, 4.0, 4.0);
        let wid = *d.walls.keys().next().unwrap();
        execute(
            &mut d,
            Command::AddOpening {
                wall: wid,
                kind: OpeningKind::Window,
                offset: 2.0,
                width: None,
                height: None,
                sill: None,
            },
        )
        .unwrap();
        execute(
            &mut d,
            Command::AddLevel {
                name: None,
                copy_from: None,
            },
        )
        .unwrap();
        let up = d.levels[1].id;
        let all: Vec<WallId> = d.walls.keys().copied().collect();
        execute(
            &mut d,
            Command::TransferToLevel {
                elements: ElementSet {
                    walls: all.clone(),
                    ..Default::default()
                },
                target: up,
                copy: true,
            },
        )
        .unwrap();
        assert_eq!(d.walls.len(), 8);
        assert_eq!(d.openings.len(), 2);
        execute(
            &mut d,
            Command::TransferToLevel {
                elements: ElementSet {
                    walls: vec![wid],
                    ..Default::default()
                },
                target: up,
                copy: false,
            },
        )
        .unwrap();
        assert_eq!(d.walls[&wid].level, up);
        assert_eq!(d.walls_on(l).count(), 3);
    }

    #[test]
    fn transfer_rejects_openings_taller_than_target_floor() {
        let (mut d, l) = doc();
        execute(
            &mut d,
            Command::AddWalls {
                level: l,
                points: vec![v(0.0, 0.0), v(3.0, 0.0)],
                closed: false,
                kind: WallKind::Exterior,
                thickness: None,
            },
        )
        .unwrap();
        let wid = *d.walls.keys().next().unwrap();
        execute(
            &mut d,
            Command::AddOpening {
                wall: wid,
                kind: OpeningKind::Door,
                offset: 1.0,
                width: None,
                height: Some(2.8),
                sill: None,
            },
        )
        .unwrap();
        execute(
            &mut d,
            Command::AddLevel {
                name: None,
                copy_from: None,
            },
        )
        .unwrap();
        let up = d.levels[1].id;
        execute(
            &mut d,
            Command::UpdateLevel {
                id: up,
                patch: LevelPatch {
                    height: Some(2.5),
                    ..Default::default()
                },
            },
        )
        .unwrap();
        let before = d.clone();
        assert!(execute(
            &mut d,
            Command::TransferToLevel {
                elements: ElementSet {
                    walls: vec![wid],
                    ..Default::default()
                },
                target: up,
                copy: false
            }
        )
        .is_err());
        assert_eq!(d, before);
    }

    #[test]
    fn auto_roofs_follow_their_walls() {
        let (mut d, l) = doc();
        rect(&mut d, l, 0.0, 0.0, 10.0, 6.0);
        execute(
            &mut d,
            Command::AutoRoof {
                level: l,
                shape: RoofShape::Gable,
            },
        )
        .unwrap();
        let id = *d.roofs.keys().next().unwrap();
        assert!(d.roofs[&id].follow_walls);
        let right = d
            .walls
            .values()
            .find(|w| w.start.x > 9.9 && w.end.x > 9.9)
            .unwrap()
            .id;
        // Moving a wall refits the roof in the same undoable step.
        let cs = execute(
            &mut d,
            Command::MoveWalls {
                ids: vec![right],
                delta: v(2.0, 0.0),
            },
        )
        .unwrap();
        assert!(cs
            .changes
            .iter()
            .any(|c| matches!(c, crate::Change::Roof { .. })));
        let r = &d.roofs[&id];
        assert!(
            (r.size.x - 12.15).abs() < 1e-9 && (r.center - v(6.0, 3.0)).length() < 1e-9,
            "{:?}",
            r.size
        );
        // A turned ridge stays turned.
        execute(
            &mut d,
            Command::UpdateRoof {
                id,
                patch: RoofPatch {
                    turn_ridge: true,
                    ..Default::default()
                },
            },
        )
        .unwrap();
        execute(
            &mut d,
            Command::MoveWalls {
                ids: vec![right],
                delta: v(-1.0, 0.0),
            },
        )
        .unwrap();
        let r = &d.roofs[&id];
        assert!(
            (r.size.y - 11.15).abs() < 1e-9 && (r.size.x - 6.15).abs() < 1e-9,
            "{:?}",
            r.size
        );
        // Resizing by hand stops following; switching it back on refits.
        execute(
            &mut d,
            Command::UpdateRoof {
                id,
                patch: RoofPatch {
                    size: Some(v(4.0, 13.0)),
                    ..Default::default()
                },
            },
        )
        .unwrap();
        assert!(!d.roofs[&id].follow_walls);
        execute(
            &mut d,
            Command::MoveWalls {
                ids: vec![right],
                delta: v(1.0, 0.0),
            },
        )
        .unwrap();
        assert_eq!(d.roofs[&id].size, v(4.0, 13.0));
        execute(
            &mut d,
            Command::UpdateRoof {
                id,
                patch: RoofPatch {
                    follow_walls: Some(true),
                    ..Default::default()
                },
            },
        )
        .unwrap();
        let r = &d.roofs[&id];
        assert!(
            (r.size.y - 12.15).abs() < 1e-9 && (r.size.x - 6.15).abs() < 1e-9,
            "{:?}",
            r.size
        );
        // Loose walls (nothing enclosed) leave the roof alone.
        let walls: Vec<_> = d.walls.keys().copied().collect();
        execute(
            &mut d,
            Command::DeleteElements {
                walls: walls[..2].to_vec(),
                openings: vec![],
                room_tags: vec![],
                columns: vec![],
                annotations: vec![],
                stairs: vec![],
                roofs: vec![],
                balconies: vec![],
                furniture: vec![],
                fences: vec![],
                structures: vec![],
            },
        )
        .unwrap();
        assert!((d.roofs[&id].size.y - 12.15).abs() < 1e-9);
    }

    #[test]
    fn auto_roof_fits_outer_wall_faces() {
        let (mut d, l) = doc();
        rect(&mut d, l, 0.0, 0.0, 10.0, 6.0);
        execute(
            &mut d,
            Command::AutoRoof {
                level: l,
                shape: RoofShape::Gable,
            },
        )
        .unwrap();
        let r = d.roofs.values().next().unwrap();
        // 10 x 6 centrelines + 0.15 walls -> 10.15 x 6.15 outer faces.
        assert!(
            (r.size.x - 10.15).abs() < 1e-9 && (r.size.y - 6.15).abs() < 1e-9,
            "{:?}",
            r.size
        );
        assert!((r.center - v(5.0, 3.0)).length() < 1e-9);
        assert!(execute(
            &mut d,
            Command::AutoRoof {
                level: l,
                shape: RoofShape::Hip
            }
        )
        .is_ok());
        let empty = Document::new("x");
        let mut e = empty.clone();
        assert!(execute(
            &mut e,
            Command::AutoRoof {
                level: empty.levels[0].id,
                shape: RoofShape::Hip
            }
        )
        .is_err());
    }

    #[test]
    fn facade_style_updates_finishes_and_roofs() {
        let (mut d, l) = doc();
        rect(&mut d, l, 0.0, 0.0, 8.0, 6.0);
        execute(
            &mut d,
            Command::AutoRoof {
                level: l,
                shape: RoofShape::Gable,
            },
        )
        .unwrap();
        // Simulate an older project without the style's materials.
        d.materials.remove("roof-terracotta");
        execute(
            &mut d,
            Command::ApplyFacadeStyle {
                style: FacadeStyle::Mediterranean,
                roofs: true,
            },
        )
        .unwrap();
        let r = d.roofs.values().next().unwrap();
        assert_eq!(r.shape, RoofShape::Hip);
        assert_eq!(r.material, "roof-terracotta");
        assert!(d.materials.contains_key("roof-terracotta"));
        assert_eq!(d.settings.window_frame_material, "wood-walnut");
        let mut h = History::new(10);
        let cs = execute(
            &mut d,
            Command::ApplyFacadeStyle {
                style: FacadeStyle::ModernMinimalist,
                roofs: false,
            },
        )
        .unwrap();
        h.push(cs);
        assert_eq!(d.roofs.values().next().unwrap().shape, RoofShape::Hip);
        h.undo(&mut d);
        assert_eq!(d.settings.facade_style, Some(FacadeStyle::Mediterranean));
    }

    #[test]
    fn roof_stays_on_top_when_floors_are_added_and_deleted() {
        let (mut d, l) = doc();
        rect(&mut d, l, 0.0, 0.0, 8.0, 6.0);
        execute(
            &mut d,
            Command::AutoRoof {
                level: l,
                shape: RoofShape::Hip,
            },
        )
        .unwrap();
        execute(
            &mut d,
            Command::AddLevel {
                name: None,
                copy_from: Some(l),
            },
        )
        .unwrap();
        let top = d.levels[1].id;
        assert!(d.roofs.values().all(|r| r.level == top));
        execute(
            &mut d,
            Command::AddLevel {
                name: None,
                copy_from: None,
            },
        )
        .unwrap();
        let top2 = d.levels[2].id;
        assert!(d.roofs.values().all(|r| r.level == top2));
        // Deleting the top floor puts the roof back on the floor below.
        execute(&mut d, Command::DeleteLevel { id: top2 }).unwrap();
        assert_eq!(d.roofs.len(), 1);
        assert!(d.roofs.values().all(|r| r.level == top));
        // Deleting the ground floor moves it to the new ground floor.
        execute(
            &mut d,
            Command::AutoRoof {
                level: l,
                shape: RoofShape::Flat,
            },
        )
        .unwrap();
        execute(&mut d, Command::DeleteLevel { id: l }).unwrap();
        assert_eq!(d.roofs.len(), 2);
        assert!(d.roofs.values().all(|r| r.level == top));
    }

    #[test]
    fn frame_and_door_materials_are_settable_and_unknown_fields_rejected() {
        let (mut d, _) = doc();
        let cmd: Command = serde_json::from_str(r#"{"type":"updateSettings","patch":{"windowFrameMaterial":"metal-black","doorMaterial":"wood-oak"}}"#).unwrap();
        execute(&mut d, cmd).unwrap();
        assert_eq!(d.settings.window_frame_material, "metal-black");
        assert_eq!(d.settings.door_material, "wood-oak");
        // A field the backend does not know must fail loudly, not be ignored.
        assert!(serde_json::from_str::<Command>(
            r#"{"type":"updateSettings","patch":{"frameColour":"red"}}"#
        )
        .is_err());
        assert!(execute(
            &mut d,
            Command::UpdateSettings {
                patch: SettingsPatch {
                    door_material: Some("nope".into()),
                    ..Default::default()
                }
            }
        )
        .is_err());
    }

    fn only<K: Ord + Copy, V>(m: &std::collections::BTreeMap<K, V>) -> K {
        assert_eq!(m.len(), 1);
        *m.keys().next().unwrap()
    }

    #[test]
    fn furniture_gets_catalog_defaults_and_old_projects_get_its_materials() {
        let (mut d, l) = doc();
        // A project saved before furniture existed lacks the new materials.
        d.materials.remove("fabric-grey");
        d.materials.remove("metal-chrome");
        execute(
            &mut d,
            Command::AddFurniture {
                level: l,
                kind: FurnitureKind::Sofa,
                position: v(2.0, 3.0),
                rotation: 450.0,
            },
        )
        .unwrap();
        let f = &d.furniture[&only(&d.furniture)];
        assert_eq!(f.name, "Sofa");
        assert_eq!(f.size, DVec3::new(2.1, 0.9, 0.85));
        assert_eq!(f.rotation, 90.0, "rotation is normalised");
        assert!(f.light.is_none());
        assert!(
            d.materials.contains_key("fabric-grey") && d.materials.contains_key("metal-chrome")
        );
        // Lamps come with their light; wall items with their mounting height.
        execute(
            &mut d,
            Command::AddFurniture {
                level: l,
                kind: FurnitureKind::CeilingLamp,
                position: v(1.0, 1.0),
                rotation: 0.0,
            },
        )
        .unwrap();
        execute(
            &mut d,
            Command::AddFurniture {
                level: l,
                kind: FurnitureKind::Mirror,
                position: v(1.0, 2.0),
                rotation: 0.0,
            },
        )
        .unwrap();
        let lamp = d
            .furniture
            .values()
            .find(|f| f.kind == FurnitureKind::CeilingLamp)
            .unwrap();
        assert!(lamp
            .light
            .as_ref()
            .is_some_and(|l| l.on && l.intensity > 0.0));
        let mirror = d
            .furniture
            .values()
            .find(|f| f.kind == FurnitureKind::Mirror)
            .unwrap();
        assert_eq!(mirror.elevation, 1.1);
    }

    #[test]
    fn furniture_edits_are_validated_and_undoable() {
        let (mut d, l) = doc();
        execute(
            &mut d,
            Command::AddFurniture {
                level: l,
                kind: FurnitureKind::Plant,
                position: v(1.0, 1.0),
                rotation: 0.0,
            },
        )
        .unwrap();
        let id = only(&d.furniture);
        let upd = |p: FurniturePatch| Command::UpdateFurniture { id, patch: p };
        // Round items keep one diameter.
        execute(
            &mut d,
            upd(FurniturePatch {
                size: Some(DVec3::new(0.8, 0.5, 1.5)),
                ..Default::default()
            }),
        )
        .unwrap();
        assert_eq!(d.furniture[&id].size, DVec3::new(0.8, 0.8, 1.5));
        let cs = execute(
            &mut d,
            upd(FurniturePatch {
                color: Some("#aa3300".into()),
                material: Some("wood-oak".into()),
                ..Default::default()
            }),
        )
        .unwrap();
        assert_eq!(d.furniture[&id].color.as_deref(), Some("#aa3300"));
        cs.apply(&mut d, false);
        assert_eq!(d.furniture[&id].color, None);
        for bad in [
            FurniturePatch {
                color: Some("red".into()),
                ..Default::default()
            },
            FurniturePatch {
                material: Some("nope".into()),
                ..Default::default()
            },
            FurniturePatch {
                size: Some(DVec3::new(0.0, 1.0, 1.0)),
                ..Default::default()
            },
            FurniturePatch {
                elevation: Some(-1.0),
                ..Default::default()
            },
            FurniturePatch {
                name: Some("  ".into()),
                ..Default::default()
            },
            // A plant has no light to switch on.
            FurniturePatch {
                light_on: Some(true),
                ..Default::default()
            },
        ] {
            assert!(execute(&mut d, upd(bad.clone())).is_err(), "{bad:?}");
        }
        assert!(serde_json::from_str::<Command>(&format!(
            r##"{{"type":"updateFurniture","id":"{id}","patch":{{"colour":"#000000"}}}}"##
        ))
        .is_err());
    }

    #[test]
    fn lamps_can_be_switched_and_dimmed() {
        let (mut d, l) = doc();
        execute(
            &mut d,
            Command::AddFurniture {
                level: l,
                kind: FurnitureKind::FloorLamp,
                position: v(1.0, 1.0),
                rotation: 0.0,
            },
        )
        .unwrap();
        let id = only(&d.furniture);
        execute(
            &mut d,
            Command::UpdateFurniture {
                id,
                patch: FurniturePatch {
                    light_on: Some(false),
                    light_intensity: Some(120.0),
                    light_color: Some("#ffffff".into()),
                    ..Default::default()
                },
            },
        )
        .unwrap();
        let light = d.furniture[&id].light.clone().unwrap();
        assert!(!light.on && light.intensity == 120.0 && light.color == "#ffffff");
        assert!(execute(
            &mut d,
            Command::UpdateFurniture {
                id,
                patch: FurniturePatch {
                    light_intensity: Some(-1.0),
                    ..Default::default()
                }
            }
        )
        .is_err());
    }

    #[test]
    fn fences_and_structures_are_validated() {
        let (mut d, l) = doc();
        execute(
            &mut d,
            Command::AddFence {
                level: l,
                points: vec![v(0.0, 0.0), v(6.0, 0.0), v(6.0, 4.0)],
                style: FenceStyle::Slats,
            },
        )
        .unwrap();
        let f = d.fences.values().next().unwrap().clone();
        assert_eq!(
            (f.height, f.post_spacing, f.material.as_str()),
            (1.2, 2.0, "wood-cladding")
        );
        assert!(execute(
            &mut d,
            Command::AddFence {
                level: l,
                points: vec![v(0.0, 0.0)],
                style: FenceStyle::Picket
            }
        )
        .is_err());
        assert!(execute(
            &mut d,
            Command::AddFence {
                level: l,
                points: vec![v(0.0, 0.0), v(0.05, 0.0)],
                style: FenceStyle::Picket
            }
        )
        .is_err());
        assert!(execute(
            &mut d,
            Command::UpdateFence {
                id: f.id,
                patch: FencePatch {
                    height: Some(9.0),
                    ..Default::default()
                }
            }
        )
        .is_err());
        execute(
            &mut d,
            Command::UpdateFence {
                id: f.id,
                patch: FencePatch {
                    style: Some(FenceStyle::Masonry),
                    height: Some(1.8),
                    ..Default::default()
                },
            },
        )
        .unwrap();
        assert_eq!(d.fences[&f.id].style, FenceStyle::Masonry);

        execute(
            &mut d,
            Command::AddStructure {
                level: l,
                kind: StructureKind::Canopy,
                center: v(2.0, -0.5),
                size: v(2.0, 1.0),
                rotation: 0.0,
            },
        )
        .unwrap();
        let c = d
            .structures
            .values()
            .find(|s| s.kind == StructureKind::Canopy)
            .unwrap()
            .clone();
        assert_eq!((c.height, c.pitch, c.posts), (2.4, 8.0, false));
        // A slope that would bring the front edge almost to the ground is refused.
        assert!(execute(
            &mut d,
            Command::UpdateStructure {
                id: c.id,
                patch: StructurePatch {
                    pitch: Some(40.0),
                    size: Some(v(2.0, 3.0)),
                    ..Default::default()
                }
            }
        )
        .is_err());
        execute(
            &mut d,
            Command::AddStructure {
                level: l,
                kind: StructureKind::Pergola,
                center: v(3.0, 6.0),
                size: v(4.0, 3.0),
                rotation: 0.0,
            },
        )
        .unwrap();
        assert_eq!(d.structures.len(), 2);
    }

    #[test]
    fn duplicate_transfer_and_delete_cover_new_elements() {
        let (mut d, l) = doc();
        execute(
            &mut d,
            Command::AddFurniture {
                level: l,
                kind: FurnitureKind::Chair,
                position: v(1.0, 1.0),
                rotation: 0.0,
            },
        )
        .unwrap();
        execute(
            &mut d,
            Command::AddFence {
                level: l,
                points: vec![v(0.0, 0.0), v(3.0, 0.0)],
                style: FenceStyle::Picket,
            },
        )
        .unwrap();
        execute(
            &mut d,
            Command::AddStructure {
                level: l,
                kind: StructureKind::Pergola,
                center: v(3.0, 3.0),
                size: v(3.0, 3.0),
                rotation: 0.0,
            },
        )
        .unwrap();
        let set = ElementSet {
            furniture: d.furniture.keys().copied().collect(),
            fences: d.fences.keys().copied().collect(),
            structures: d.structures.keys().copied().collect(),
            ..Default::default()
        };
        execute(
            &mut d,
            Command::DuplicateElements {
                elements: set.clone(),
                offset: v(0.5, 0.0),
            },
        )
        .unwrap();
        assert_eq!(
            (d.furniture.len(), d.fences.len(), d.structures.len()),
            (2, 2, 2)
        );
        assert!(d.furniture.values().any(|f| f.position == v(1.5, 1.0)));
        assert!(d.fences.values().any(|f| f.points[0] == v(0.5, 0.0)));
        // Moving to another floor and deleting that floor removes them.
        execute(
            &mut d,
            Command::AddLevel {
                name: None,
                copy_from: None,
            },
        )
        .unwrap();
        let up = d.levels[1].id;
        execute(
            &mut d,
            Command::TransferToLevel {
                elements: set,
                target: up,
                copy: false,
            },
        )
        .unwrap();
        assert_eq!(d.furniture.values().filter(|f| f.level == up).count(), 1);
        execute(&mut d, Command::DeleteLevel { id: up }).unwrap();
        assert_eq!(
            (d.furniture.len(), d.fences.len(), d.structures.len()),
            (1, 1, 1)
        );
        let ids: Vec<FurnitureId> = d.furniture.keys().copied().collect();
        execute(
            &mut d,
            Command::DeleteElements {
                furniture: ids,
                walls: vec![],
                openings: vec![],
                room_tags: vec![],
                columns: vec![],
                annotations: vec![],
                stairs: vec![],
                roofs: vec![],
                balconies: vec![],
                fences: vec![],
                structures: vec![],
            },
        )
        .unwrap();
        assert!(d.furniture.is_empty());
    }

    #[test]
    fn duplicating_a_floor_copies_its_furniture() {
        let (mut d, l) = doc();
        execute(
            &mut d,
            Command::AddFurniture {
                level: l,
                kind: FurnitureKind::DoubleBed,
                position: v(2.0, 2.0),
                rotation: 0.0,
            },
        )
        .unwrap();
        execute(
            &mut d,
            Command::AddLevel {
                name: None,
                copy_from: Some(l),
            },
        )
        .unwrap();
        assert_eq!(d.furniture.len(), 2);
        assert!(d.furniture.values().any(|f| f.level == d.levels[1].id));
    }

    #[test]
    fn old_documents_without_new_collections_still_load() {
        let (d, _) = doc();
        let mut json: serde_json::Value = serde_json::to_value(&d).unwrap();
        for k in ["furniture", "fences", "structures"] {
            json.as_object_mut().unwrap().remove(k);
        }
        let back: Document = serde_json::from_value(json).unwrap();
        assert!(back.furniture.is_empty() && back.fences.is_empty() && back.structures.is_empty());
    }

    #[test]
    fn command_json_shape() {
        let json = r#"{"type":"addWalls","level":"00000000-0000-0000-0000-000000000000","points":[[0,0],[1,0]],"closed":false,"kind":"interior","thickness":null}"#;
        let c: Command = serde_json::from_str(json).unwrap();
        assert!(matches!(c, Command::AddWalls { .. }));
    }
    #[test]
    fn lighting_settings_are_validated_and_do_not_touch_the_model() {
        let (mut d, _) = doc();
        let cs = execute(
            &mut d,
            Command::UpdateRender {
                patch: RenderPatch {
                    time: Some(18.5),
                    month: Some(2),
                    north: Some(-90.0),
                    preset: Some(RenderPreset::High),
                    ..Default::default()
                },
            },
        )
        .unwrap();
        // 21 March → February keeps day 21; north is normalised.
        assert_eq!((d.render.month, d.render.day), (2, 21));
        assert_eq!(d.render.north, 270.0);
        assert_eq!(d.render.preset, RenderPreset::High);
        // Lighting never rebuilds geometry.
        assert_eq!(
            cs.affected_levels(&d, &d),
            Some(std::collections::BTreeSet::new())
        );
        for bad in [
            RenderPatch {
                time: Some(25.0),
                ..Default::default()
            },
            RenderPatch {
                month: Some(13),
                ..Default::default()
            },
            RenderPatch {
                day: Some(29),
                ..Default::default()
            },
            RenderPatch {
                latitude: Some(91.0),
                ..Default::default()
            },
            RenderPatch {
                exposure: Some(0.0),
                ..Default::default()
            },
        ] {
            let e = execute(&mut d, Command::UpdateRender { patch: bad }).unwrap_err();
            assert!(matches!(e, CoreError::InvalidValue(_)));
        }
        assert_eq!(d.render.time, 18.5);
        // A day that does not exist in the new month is clamped.
        execute(
            &mut d,
            Command::UpdateRender {
                patch: RenderPatch {
                    month: Some(1),
                    day: Some(31),
                    ..Default::default()
                },
            },
        )
        .unwrap();
        execute(
            &mut d,
            Command::UpdateRender {
                patch: RenderPatch {
                    month: Some(4),
                    ..Default::default()
                },
            },
        )
        .unwrap();
        assert_eq!((d.render.month, d.render.day), (4, 30));
        // Old projects without lighting load with the defaults.
        let mut json = serde_json::to_value(&d).unwrap();
        json.as_object_mut().unwrap().remove("render");
        json.as_object_mut().unwrap().remove("views");
        let old: Document = serde_json::from_value(json).unwrap();
        assert_eq!(old.render, RenderSettings::default());
        assert!(old.views.is_empty());
    }

    #[test]
    fn views_are_saved_edited_and_deleted_with_undo() {
        let (mut d, _) = doc();
        let add = |d: &mut Document, name: &str| {
            execute(
                d,
                Command::AddView {
                    name: name.into(),
                    position: DVec3::new(10.0, 5.0, 10.0),
                    target: DVec3::new(0.0, 1.0, 0.0),
                    fov: 45.0,
                    time: None,
                },
            )
        };
        add(&mut d, "Street").unwrap();
        let cs = add(&mut d, "Garden").unwrap();
        assert_eq!(
            d.views.iter().map(|v| v.name.as_str()).collect::<Vec<_>>(),
            ["Street", "Garden"]
        );
        let id = d.views[1].id;
        execute(
            &mut d,
            Command::UpdateView {
                id,
                patch: serde_json::from_str(r#"{"name":"Garden at dusk","time":19.0}"#).unwrap(),
            },
        )
        .unwrap();
        assert_eq!(d.views[1].time, Some(19.0));
        // `null` returns the view to the project's time.
        execute(
            &mut d,
            Command::UpdateView {
                id,
                patch: serde_json::from_str(r#"{"time":null}"#).unwrap(),
            },
        )
        .unwrap();
        assert_eq!(d.views[1].time, None);
        assert_eq!(d.views[1].name, "Garden at dusk");
        assert!(add(&mut d, " ").is_err());
        assert!(execute(
            &mut d,
            Command::AddView {
                name: "x".into(),
                position: DVec3::ONE,
                target: DVec3::ONE,
                fov: 45.0,
                time: None
            }
        )
        .is_err());
        execute(&mut d, Command::DeleteView { id }).unwrap();
        assert_eq!(d.views.len(), 1);
        assert!(execute(&mut d, Command::DeleteView { id }).is_err());
        // Undoing the second add removes it again.
        let mut d2 = d.clone();
        d2.views.push(SavedView {
            id,
            name: "Garden".into(),
            position: DVec3::new(10.0, 5.0, 10.0),
            target: DVec3::new(0.0, 1.0, 0.0),
            fov: 45.0,
            time: None,
        });
        cs.apply(&mut d2, false);
        assert_eq!(d2.views.len(), 1);
    }

    #[test]
    fn only_spotlights_take_a_beam_angle() {
        let (mut d, l) = doc();
        for kind in [FurnitureKind::Downlight, FurnitureKind::PendantLamp] {
            execute(
                &mut d,
                Command::AddFurniture {
                    level: l,
                    kind,
                    position: v(1.0, 1.0),
                    rotation: 0.0,
                },
            )
            .unwrap();
        }
        let id_of = |d: &Document, k| d.furniture.values().find(|f| f.kind == k).unwrap().id;
        let spot = id_of(&d, FurnitureKind::Downlight);
        let pendant = id_of(&d, FurnitureKind::PendantLamp);
        let beam = |id, b| Command::UpdateFurniture {
            id,
            patch: FurniturePatch {
                light_beam: Some(b),
                ..Default::default()
            },
        };
        execute(&mut d, beam(spot, 30.0)).unwrap();
        assert_eq!(d.furniture[&spot].light.as_ref().unwrap().beam, Some(30.0));
        assert!(execute(&mut d, beam(spot, 5.0)).is_err());
        assert!(execute(&mut d, beam(pendant, 30.0)).is_err());
    }

    #[test]
    fn a_free_form_roof_keeps_its_outline_and_takes_its_own_colour() {
        let (mut d, l) = doc();
        let pts = vec![v(0.0, 0.0), v(8.0, 0.0), v(10.0, 5.0), v(3.0, 7.0)];
        let add = |points: Vec<DVec2>, shape| Command::AddRoofOutline {
            level: l,
            points,
            shape,
        };
        assert!(execute(&mut d, add(pts.clone(), RoofShape::Gable)).is_err());
        execute(&mut d, add(pts.clone(), RoofShape::Hip)).unwrap();
        let id = only(&d.roofs);
        let r = &d.roofs[&id];
        let world: Vec<DVec2> = r
            .outline
            .as_ref()
            .unwrap()
            .iter()
            .map(|p| *p + r.center)
            .collect();
        assert!(world.iter().zip(&pts).all(|(a, b)| a.distance(*b) < 1e-9));
        let color = |c: &str| Command::UpdateRoof {
            id,
            patch: RoofPatch {
                color: Some(c.into()),
                ..Default::default()
            },
        };
        execute(&mut d, color("#336699")).unwrap();
        assert_eq!(d.roofs[&id].color.as_deref(), Some("#336699"));
        assert!(execute(&mut d, color("blue")).is_err());
        execute(&mut d, color("")).unwrap();
        assert_eq!(d.roofs[&id].color, None);
    }

    #[test]
    fn auto_roof_follows_an_angled_house_when_the_shape_allows() {
        let (mut d, l) = doc();
        execute(
            &mut d,
            Command::AddWalls {
                level: l,
                points: vec![v(0.0, 0.0), v(9.0, 0.0), v(12.0, 6.0), v(0.0, 6.0)],
                closed: true,
                kind: WallKind::Exterior,
                thickness: None,
            },
        )
        .unwrap();
        execute(
            &mut d,
            Command::AutoRoof {
                level: l,
                shape: RoofShape::Hip,
            },
        )
        .unwrap();
        let id = only(&d.roofs);
        assert_eq!(d.roofs[&id].outline.as_ref().unwrap().len(), 4);
        let shape = |s| Command::UpdateRoof {
            id,
            patch: RoofPatch {
                shape: Some(s),
                ..Default::default()
            },
        };
        execute(&mut d, shape(RoofShape::Gable)).unwrap();
        assert!(d.roofs[&id].outline.is_none(), "a gable uses the rectangle");
        execute(&mut d, shape(RoofShape::Flat)).unwrap();
        assert!(d.roofs[&id].outline.is_some());
    }

    #[test]
    fn a_mixed_set_moves_together_in_one_step() {
        let (mut d, l) = doc();
        rect(&mut d, l, 0.0, 0.0, 5.0, 4.0);
        execute(
            &mut d,
            Command::AddFurniture {
                level: l,
                kind: FurnitureKind::Chair,
                position: v(1.0, 1.0),
                rotation: 0.0,
            },
        )
        .unwrap();
        execute(
            &mut d,
            Command::AddFence {
                level: l,
                points: vec![v(0.0, 8.0), v(5.0, 8.0)],
                style: FenceStyle::Picket,
            },
        )
        .unwrap();
        let set = ElementSet {
            walls: d.walls.keys().copied().collect(),
            furniture: d.furniture.keys().copied().collect(),
            fences: d.fences.keys().copied().collect(),
            ..Default::default()
        };
        let before = d.clone();
        let cs = execute(
            &mut d,
            Command::MoveElements {
                elements: set,
                delta: v(2.0, -1.0),
            },
        )
        .unwrap();
        assert_eq!(d.furniture.values().next().unwrap().position, v(3.0, 0.0));
        assert_eq!(d.fences.values().next().unwrap().points[1], v(7.0, 7.0));
        for (id, w) in &before.walls {
            assert!(d.walls[id].start.distance(w.start + v(2.0, -1.0)) < 1e-9);
        }
        cs.apply(&mut d, false);
        assert_eq!(d, before);
    }

    #[test]
    fn image_materials_come_and_go_with_their_picture() {
        let (mut d, l) = doc();
        let asset = ProjectAsset {
            id: "img1".into(),
            name: "Batik".into(),
            format: "image".into(),
            file_name: "batik.jpg".into(),
            sha256: "x".into(),
            native_size: [0.0; 3],
            license: String::new(),
            license_note: None,
            author: None,
            source_url: None,
            triangles: 0,
            materials: vec![],
        };
        let mut m = d.materials["paint-white"].clone();
        m.id = "custom-1".into();
        m.name = "Batik".into();
        m.texture = Some(image_texture_ref("img1", "texture.jpg"));
        let add = Command::AddImageMaterial {
            asset: asset.clone(),
            material: m.clone(),
        };
        execute(&mut d, add.clone()).unwrap();
        assert!(execute(&mut d, add).is_err(), "same id twice");
        assert_eq!(
            execute(&mut d, Command::PurgeUnusedAssets),
            Err(CoreError::NoOp)
        );
        rect(&mut d, l, 0.0, 0.0, 5.0, 4.0);
        let w = *d.walls.keys().next().unwrap();
        let paint = |m: &str| Command::UpdateWall {
            id: w,
            patch: WallPatch {
                material: Some(m.into()),
                ..Default::default()
            },
        };
        execute(&mut d, paint("custom-1")).unwrap();
        let del = |id: &str| Command::DeleteMaterial { id: id.into() };
        assert!(execute(&mut d, del("custom-1")).is_err(), "in use");
        execute(&mut d, paint("paint-white")).unwrap();
        execute(&mut d, del("custom-1")).unwrap();
        assert!(d.assets.is_empty() && !d.materials.contains_key("custom-1"));
        assert!(execute(&mut d, del("wood-oak")).is_err(), "built in");
        assert!(d.materials.contains_key("water"));
    }
}
