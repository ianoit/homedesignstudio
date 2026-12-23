//! The parametric building document. Units are metres everywhere.
use std::collections::BTreeMap;

use glam::{DVec2, DVec3};
use serde::{Deserialize, Serialize};

use crate::ids::*;
use crate::materials;

/// Current document schema version. Bump on breaking changes and add a
/// migration in `hds-project`.
pub const FORMAT_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    pub format_version: u32,
    pub meta: ProjectMeta,
    pub settings: Settings,
    /// Ordered bottom to top.
    pub levels: Vec<Level>,
    #[ts(type = "Record<WallId, Wall>")]
    pub walls: BTreeMap<WallId, Wall>,
    #[ts(type = "Record<OpeningId, Opening>")]
    pub openings: BTreeMap<OpeningId, Opening>,
    #[ts(type = "Record<RoomTagId, RoomTag>")]
    pub room_tags: BTreeMap<RoomTagId, RoomTag>,
    #[serde(default)]
    #[ts(type = "Record<ColumnId, Column>")]
    pub columns: BTreeMap<ColumnId, Column>,
    #[serde(default)]
    #[ts(type = "Record<AnnotationId, Annotation>")]
    pub annotations: BTreeMap<AnnotationId, Annotation>,
    #[serde(default)]
    #[ts(type = "Record<StairId, Stair>")]
    pub stairs: BTreeMap<StairId, Stair>,
    #[serde(default)]
    #[ts(type = "Record<RoofId, Roof>")]
    pub roofs: BTreeMap<RoofId, Roof>,
    #[serde(default)]
    #[ts(type = "Record<BalconyId, Balcony>")]
    pub balconies: BTreeMap<BalconyId, Balcony>,
    #[serde(default)]
    #[ts(type = "Record<FurnitureId, Furniture>")]
    pub furniture: BTreeMap<FurnitureId, Furniture>,
    #[serde(default)]
    #[ts(type = "Record<FenceId, Fence>")]
    pub fences: BTreeMap<FenceId, Fence>,
    #[serde(default)]
    #[ts(type = "Record<StructureId, Structure>")]
    pub structures: BTreeMap<StructureId, Structure>,
    #[ts(type = "Record<string, Material>")]
    pub materials: BTreeMap<String, Material>,
    /// Imported 3D models used by this project (metadata; the mesh and
    /// texture data live in the package's `assets/<id>/` folder).
    #[serde(default)]
    #[ts(type = "Record<string, ProjectAsset>")]
    pub assets: BTreeMap<String, ProjectAsset>,
    /// Sun, sky and render quality of the 3D view.
    #[serde(default)]
    pub render: RenderSettings,
    /// Saved camera views for presentations, in display order.
    #[serde(default)]
    pub views: Vec<SavedView>,
}

/// Quality of the 3D view. Higher presets cost more GPU time; editing works
/// with any of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum RenderPreset {
    /// No shadows, no sky lighting: for slow computers and huge models.
    Draft,
    /// Sun shadows and sky lighting (the default).
    Standard,
    /// Soft shadows, ambient occlusion and lamp shadows.
    High,
    /// Like High with finer shadows and occlusion; meant for images.
    Presentation,
}

/// Where and when the house stands, which sets the sun, plus exposure.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase", default)]
pub struct RenderSettings {
    pub preset: RenderPreset,
    /// Date (1-12, 1-31); the year does not matter for the sun.
    pub month: u32,
    pub day: u32,
    /// Clock time at the site in hours (0 to 24).
    pub time: f64,
    /// Site latitude (degrees, north positive) and longitude (east positive).
    pub latitude: f64,
    pub longitude: f64,
    /// Site time zone in hours from UTC (Jakarta +7).
    pub utc_offset: f64,
    /// Direction of north on the plan, degrees clockwise from "up".
    pub north: f64,
    /// Exposure multiplier (1 = neutral).
    pub exposure: f64,
}

/// Days in a month of a non-leap year.
pub fn days_in_month(month: u32) -> u32 {
    match month {
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

impl Default for RenderSettings {
    fn default() -> Self {
        RenderSettings {
            preset: RenderPreset::Standard,
            month: 3,
            day: 21,
            time: 14.0,
            latitude: -6.2,
            longitude: 106.85,
            utc_offset: 7.0,
            north: 0.0,
            exposure: 1.0,
        }
    }
}

/// A saved 3D camera (3D coordinates, Y up).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct SavedView {
    pub id: ViewId,
    pub name: String,
    #[ts(as = "[f64; 3]")]
    pub position: DVec3,
    #[ts(as = "[f64; 3]")]
    pub target: DVec3,
    /// Vertical field of view in degrees.
    pub fov: f64,
    /// Clock time for this view (`None` keeps the project's time).
    #[serde(default)]
    pub time: Option<f64>,
}

/// An imported model used in the project. Its materials are document
/// materials with ids `asset:<id>:<n>` (category `imported`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct ProjectAsset {
    pub id: String,
    pub name: String,
    /// Original format (`dae`, `glb`, …).
    pub format: String,
    pub file_name: String,
    /// SHA-256 of the original file.
    pub sha256: String,
    /// Size of the stored model in metres (width, depth, height).
    pub native_size: [f64; 3],
    /// Licence label and notes, author and source, copied from the library
    /// so the project documents where its models came from.
    pub license: String,
    pub license_note: Option<String>,
    pub author: Option<String>,
    pub source_url: Option<String>,
    pub triangles: u32,
    /// Material ids, in model material order.
    pub materials: Vec<String>,
}

/// Document material id of an imported model's material.
/// Material texture reference to a user's own image: `image:<id>/<file>`,
/// tiled every `texture_scale` metres. The bytes live with the project's
/// other assets (`ProjectAsset::format` is `"image"`).
pub fn image_texture_ref(asset: &str, file: &str) -> String {
    format!("image:{asset}/{file}")
}

/// Asset id of an `image:<id>/<file>` texture reference.
pub fn image_texture_asset(texture: &str) -> Option<&str> {
    texture
        .strip_prefix("image:")?
        .split_once('/')
        .map(|(a, _)| a)
}

pub fn asset_material_id(asset: &str, index: usize) -> String {
    format!("asset:{asset}:{index}")
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct ProjectMeta {
    pub name: String,
    pub description: String,
    #[ts(type = "number")]
    pub created_unix: u64,
    #[ts(type = "number")]
    pub modified_unix: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum LengthUnit {
    Millimeters,
    Centimeters,
    Meters,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub display_unit: LengthUnit,
    pub default_level_height: f64,
    pub exterior_wall_thickness: f64,
    pub interior_wall_thickness: f64,
    pub slab_thickness: f64,
    pub grid_size: f64,
    pub default_wall_material: String,
    pub default_floor_material: String,
    #[serde(default = "default_exterior_material")]
    pub default_exterior_material: String,
    #[serde(default = "default_frame_material")]
    pub window_frame_material: String,
    #[serde(default = "default_door_material")]
    pub door_material: String,
    /// Last facade style applied (for display only).
    #[serde(default)]
    pub facade_style: Option<FacadeStyle>,
}

fn default_frame_material() -> String {
    materials::DEFAULT_FRAME_MATERIAL.into()
}
fn default_door_material() -> String {
    materials::DEFAULT_DOOR_MATERIAL.into()
}

fn default_exterior_material() -> String {
    materials::DEFAULT_EXTERIOR_MATERIAL.into()
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            display_unit: LengthUnit::Meters,
            default_level_height: 3.0,
            exterior_wall_thickness: 0.15,
            interior_wall_thickness: 0.10,
            slab_thickness: 0.12,
            grid_size: 0.1,
            default_wall_material: materials::DEFAULT_WALL_MATERIAL.into(),
            default_floor_material: materials::DEFAULT_FLOOR_MATERIAL.into(),
            default_exterior_material: default_exterior_material(),
            window_frame_material: default_frame_material(),
            door_material: default_door_material(),
            facade_style: None,
        }
    }
}

/// A storey. `elevation` is the finished floor level of this storey.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct Level {
    pub id: LevelId,
    pub name: String,
    pub elevation: f64,
    /// Floor-to-ceiling height; default wall height on this level.
    pub height: f64,
    /// Slab thickness below this level's floor.
    pub slab_thickness: f64,
    pub visible: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum WallKind {
    Exterior,
    Interior,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct Wall {
    pub id: WallId,
    pub level: LevelId,
    #[ts(as = "[f64; 2]")]
    pub start: DVec2,
    #[ts(as = "[f64; 2]")]
    pub end: DVec2,
    pub thickness: f64,
    /// `None` follows the level height.
    pub height: Option<f64>,
    pub kind: WallKind,
    pub structural: bool,
    /// Finish on faces that look into a room (and on wall tops/reveals).
    pub material: String,
    /// Finish on faces that look outside (no room on that side).
    /// `None` uses `Settings::default_exterior_material`.
    #[serde(default)]
    pub exterior_material: Option<String>,
    /// Optional colour override (`#rrggbb`) on top of the material.
    pub color: Option<String>,
}

impl Wall {
    pub fn length(&self) -> f64 {
        self.start.distance(self.end)
    }
    pub fn dir(&self) -> DVec2 {
        (self.end - self.start).normalize_or_zero()
    }
    pub fn effective_height(&self, level: &Level) -> f64 {
        self.height.unwrap_or(level.height)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum OpeningKind {
    Door,
    Window,
    /// A plain hole without a door leaf or glazing.
    Opening,
    /// Sectional garage door.
    GarageDoor,
}

impl OpeningKind {
    pub fn label(self) -> &'static str {
        match self {
            OpeningKind::Door => "door",
            OpeningKind::Window => "window",
            OpeningKind::Opening => "opening",
            OpeningKind::GarageDoor => "garage door",
        }
    }
    /// Realistic defaults: (width, height, sill).
    pub fn defaults(self) -> (f64, f64, f64) {
        match self {
            OpeningKind::Door => (0.9, 2.1, 0.0),
            OpeningKind::Window => (1.2, 1.2, 0.9),
            OpeningKind::Opening => (1.0, 2.1, 0.0),
            OpeningKind::GarageDoor => (2.5, 2.2, 0.0),
        }
    }
}

/// A door, window or opening hosted by a wall.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct Opening {
    pub id: OpeningId,
    pub wall: WallId,
    pub kind: OpeningKind,
    /// Distance of the opening centre from the wall start, along the wall.
    pub offset: f64,
    pub width: f64,
    pub height: f64,
    /// Height of the bottom edge above the floor.
    pub sill: f64,
    /// Door swing side (mirrors across the wall).
    pub flip: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum RoomKind {
    Generic,
    LivingRoom,
    Bedroom,
    Bathroom,
    Kitchen,
    DiningRoom,
    Garage,
    Laundry,
    Office,
    Storage,
    Balcony,
}

impl RoomKind {
    pub fn default_name(self) -> &'static str {
        match self {
            RoomKind::Generic => "Room",
            RoomKind::LivingRoom => "Living room",
            RoomKind::Bedroom => "Bedroom",
            RoomKind::Bathroom => "Bathroom",
            RoomKind::Kitchen => "Kitchen",
            RoomKind::DiningRoom => "Dining room",
            RoomKind::Garage => "Garage",
            RoomKind::Laundry => "Laundry room",
            RoomKind::Office => "Office",
            RoomKind::Storage => "Storage room",
            RoomKind::Balcony => "Balcony",
        }
    }
    pub fn default_floor_material(self) -> &'static str {
        match self {
            RoomKind::Bathroom | RoomKind::Laundry | RoomKind::Kitchen => {
                materials::DEFAULT_WET_FLOOR_MATERIAL
            }
            RoomKind::Garage | RoomKind::Storage => "concrete",
            RoomKind::Balcony => "ceramic-light",
            _ => materials::DEFAULT_FLOOR_MATERIAL,
        }
    }
}

/// Persistent user data for a detected room. Rooms themselves are derived
/// from walls; a tag attaches to whichever detected room contains `anchor`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct RoomTag {
    pub id: RoomTagId,
    pub level: LevelId,
    #[ts(as = "[f64; 2]")]
    pub anchor: DVec2,
    pub name: String,
    pub kind: RoomKind,
    pub floor_material: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum ColumnShape {
    Rectangular,
    Round,
}

/// A free-standing column (structural or decorative).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct Column {
    pub id: ColumnId,
    pub level: LevelId,
    #[ts(as = "[f64; 2]")]
    pub position: DVec2,
    /// Width (x) and depth (y) before rotation; diameter = width for round.
    #[ts(as = "[f64; 2]")]
    pub size: DVec2,
    /// Rotation in degrees (clockwise on screen).
    pub rotation: f64,
    pub shape: ColumnShape,
    /// `None` follows the level height.
    pub height: Option<f64>,
    pub structural: bool,
    pub material: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum StairShape {
    Straight,
    /// Two flights with a square landing and a 90° turn.
    LShape,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum TurnSide {
    Left,
    Right,
}

/// A stair rising from `level` to the floor directly above it (or to the
/// top of `level` when it is the highest floor).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct Stair {
    pub id: StairId,
    pub level: LevelId,
    /// Centre of the bottom edge of the first step.
    #[ts(as = "[f64; 2]")]
    pub position: DVec2,
    /// Walking direction of the first flight in degrees (0 = +x, clockwise on screen).
    pub direction: f64,
    pub width: f64,
    pub shape: StairShape,
    /// Horizontal length of the first flight.
    pub run: f64,
    /// Horizontal length of the second flight (L-shape only).
    pub second_run: f64,
    pub turn: TurnSide,
    pub material: String,
    /// Handrails on both sides (and around the landing).
    #[serde(default = "default_true")]
    pub railing: bool,
}

fn default_true() -> bool {
    true
}

pub use hds_geometry::roof::RoofShape;

/// A roof over a rectangle, sitting on top of `level`'s walls.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct Roof {
    pub id: RoofId,
    pub level: LevelId,
    #[ts(as = "[f64; 2]")]
    pub center: DVec2,
    /// Length (along the ridge, before rotation) and width of the covered
    /// rectangle, measured to the outer face of the walls.
    #[ts(as = "[f64; 2]")]
    pub size: DVec2,
    /// Rotation in degrees (clockwise on screen).
    pub rotation: f64,
    pub shape: RoofShape,
    /// Pitch in degrees.
    pub pitch: f64,
    pub overhang: f64,
    pub thickness: f64,
    pub material: String,
    /// Colour override (`#rrggbb`) of this roof's covering.
    #[serde(default)]
    pub color: Option<String>,
    /// Raise (or lower) the roof relative to the top of the floor's walls.
    #[serde(default)]
    pub base_offset: f64,
    /// Wall-face outline (L, T, U or free-form) in the roof's local frame
    /// (relative to `center`, before rotation). `None` = the `size` rectangle.
    #[serde(default)]
    #[ts(as = "Option<Vec<[f64; 2]>>")]
    pub outline: Option<Vec<DVec2>>,
    /// Refit to the floor's walls whenever they change (roofs made with
    /// Auto roof). Moving or resizing the roof by hand turns this off.
    #[serde(default)]
    pub follow_walls: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum BalconyKind {
    /// Cantilevered slab with railings, usually on an upper floor.
    Balcony,
    /// Paved area at floor level, usually on the ground floor.
    Terrace,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct Balcony {
    pub id: BalconyId,
    pub level: LevelId,
    pub kind: BalconyKind,
    #[ts(as = "[f64; 2]")]
    pub center: DVec2,
    #[ts(as = "[f64; 2]")]
    pub size: DVec2,
    pub rotation: f64,
    pub thickness: f64,
    pub material: String,
    /// Railings on edges that are not against a wall.
    pub railing: bool,
    pub railing_height: f64,
}

pub use hds_geometry::exterior::{FenceStyle, StructureKind};
pub use hds_geometry::furniture::{FurnitureCategory, FurnitureKind, Mount};

/// Light of a lamp.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct FurnitureLight {
    pub on: bool,
    /// `#rrggbb`.
    pub color: String,
    /// Luminous intensity in candela.
    pub intensity: f64,
    /// Distance in metres where the light fades out.
    pub range: f64,
    /// Spotlights: full cone angle in degrees (`None` uses the catalog's).
    #[serde(default)]
    pub beam: Option<f64>,
}

/// A piece of furniture, fixture, lamp or outdoor item from the catalog.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct Furniture {
    pub id: FurnitureId,
    pub level: LevelId,
    pub kind: FurnitureKind,
    pub name: String,
    /// Centre of the footprint.
    #[ts(as = "[f64; 2]")]
    pub position: DVec2,
    /// Degrees, clockwise on screen. 0 = front facing +y (down the screen).
    pub rotation: f64,
    /// Width, depth, height.
    #[ts(as = "[f64; 3]")]
    pub size: DVec3,
    /// Floor and wall items: bottom above the floor. Ceiling items: gap
    /// between the item's top and the ceiling.
    pub elevation: f64,
    pub material: String,
    pub accent_material: String,
    /// Colour override (`#rrggbb`) of the main material.
    pub color: Option<String>,
    pub light: Option<FurnitureLight>,
    /// Imported model shown instead of a catalog item (kind `imported`).
    #[serde(default)]
    pub asset: Option<String>,
}

/// A fence or garden wall along a polyline.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct Fence {
    pub id: FenceId,
    pub level: LevelId,
    #[ts(as = "Vec<[f64; 2]>")]
    pub points: Vec<DVec2>,
    pub height: f64,
    pub style: FenceStyle,
    /// Largest distance between posts.
    pub post_spacing: f64,
    pub material: String,
}

/// A canopy or pergola.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct Structure {
    pub id: StructureId,
    pub level: LevelId,
    pub kind: StructureKind,
    #[ts(as = "[f64; 2]")]
    pub center: DVec2,
    /// Width (along the wall) and depth (away from it, towards local +y).
    #[ts(as = "[f64; 2]")]
    pub size: DVec2,
    pub rotation: f64,
    /// Canopy: underside at the wall. Pergola: top of the rafters.
    pub height: f64,
    pub thickness: f64,
    /// Canopy slope in degrees.
    pub pitch: f64,
    /// Canopy: posts under the front edge.
    pub posts: bool,
    /// Pergola rafter spacing.
    pub spacing: f64,
    /// Posts, beams and brackets.
    pub material: String,
    /// Canopy covering.
    pub cover_material: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum FacadeStyle {
    ModernMinimalist,
    TropicalModern,
    Scandinavian,
    Industrial,
    Contemporary,
    Classic,
    Mediterranean,
    TraditionalIndonesian,
    JapaneseMinimalist,
}

/// 2D-only drawing annotations.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum AnnotationKind {
    Text {
        #[ts(as = "[f64; 2]")]
        position: DVec2,
        text: String,
        size: f64,
    },
    /// Measured distance between two points, drawn offset to the left.
    Dimension {
        #[ts(as = "[f64; 2]")]
        start: DVec2,
        #[ts(as = "[f64; 2]")]
        end: DVec2,
        offset: f64,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct Annotation {
    pub id: AnnotationId,
    pub level: LevelId,
    #[serde(flatten)]
    pub kind: AnnotationKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum MaterialCategory {
    Concrete,
    Brick,
    Stone,
    Ceramic,
    Wood,
    Glass,
    Metal,
    Paint,
    Marble,
    Granite,
    RoofTile,
    Fabric,
    Grass,
    Soil,
    Water,
    /// Materials of imported models (not offered in material pickers).
    Imported,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct Material {
    pub id: String,
    pub name: String,
    pub category: MaterialCategory,
    /// Base colour `#rrggbb`.
    pub color: String,
    pub roughness: f64,
    pub metalness: f64,
    pub opacity: f64,
    /// Texture reference: `procedural:<pattern>` for built-in generated
    /// textures, or a path inside the project package (Phase 7).
    pub texture: Option<String>,
    /// Size in metres of one texture tile.
    pub texture_scale: f64,
    /// Texture rotation in degrees.
    #[serde(default)]
    pub texture_rotation: f64,
    /// Texture shift in metres along its own axes.
    #[serde(default)]
    pub texture_offset: [f64; 2],
    /// Render both faces (imported models often have single-sided faces).
    #[serde(default)]
    pub double_sided: bool,
}

pub fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

impl Document {
    /// A new empty project with one ground floor and the built-in materials.
    pub fn new(name: impl Into<String>) -> Self {
        let settings = Settings::default();
        let ground = Level {
            id: LevelId::new(),
            name: "Ground floor".into(),
            elevation: 0.0,
            height: settings.default_level_height,
            slab_thickness: settings.slab_thickness,
            visible: true,
        };
        let now = now_unix();
        Self {
            format_version: FORMAT_VERSION,
            meta: ProjectMeta {
                name: name.into(),
                description: String::new(),
                created_unix: now,
                modified_unix: now,
            },
            settings,
            levels: vec![ground],
            walls: BTreeMap::new(),
            openings: BTreeMap::new(),
            room_tags: BTreeMap::new(),
            columns: BTreeMap::new(),
            annotations: BTreeMap::new(),
            stairs: BTreeMap::new(),
            roofs: BTreeMap::new(),
            balconies: BTreeMap::new(),
            furniture: BTreeMap::new(),
            fences: BTreeMap::new(),
            structures: BTreeMap::new(),
            materials: materials::builtin_materials()
                .into_iter()
                .map(|m| (m.id.clone(), m))
                .collect(),
            assets: BTreeMap::new(),
            render: RenderSettings::default(),
            views: Vec::new(),
        }
    }

    pub fn level(&self, id: LevelId) -> Option<&Level> {
        self.levels.iter().find(|l| l.id == id)
    }

    pub fn walls_on(&self, level: LevelId) -> impl Iterator<Item = &Wall> {
        self.walls.values().filter(move |w| w.level == level)
    }

    pub fn openings_on_wall(&self, wall: WallId) -> impl Iterator<Item = &Opening> {
        self.openings.values().filter(move |o| o.wall == wall)
    }

    pub fn level_of_opening(&self, o: &Opening) -> Option<LevelId> {
        self.walls.get(&o.wall).map(|w| w.level)
    }
}
