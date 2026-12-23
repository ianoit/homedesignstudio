//! Parametric furniture, fixtures and lights.
//!
//! Every item is generated from its kind and its size (width × depth ×
//! height), so resizing keeps proportions sensible (legs stay legs, cushions
//! stay cushions). Items are built in a local frame centred on the footprint,
//! back edge at `y = -depth/2` (against a wall), front at `+depth/2`, floor at
//! `z = 0`. Everything is generated offline; no external assets are used.
use serde::{Deserialize, Serialize};

use crate::solids::{ellipse, rect, Kit};
use crate::{DVec2, DVec3};

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, ts_rs::TS,
)]
#[serde(rename_all = "camelCase")]
pub enum FurnitureKind {
    // Living room
    Sofa,
    Armchair,
    CoffeeTable,
    TvCabinet,
    Television,
    Bookshelf,
    Rug,
    Plant,
    FloorLamp,
    // Bedroom
    SingleBed,
    DoubleBed,
    Wardrobe,
    Nightstand,
    DressingTable,
    Desk,
    Chair,
    TableLamp,
    // Kitchen and dining
    KitchenCabinet,
    WallCabinet,
    KitchenIsland,
    KitchenSink,
    Refrigerator,
    Stove,
    Oven,
    DiningTable,
    // Bathroom
    Toilet,
    Shower,
    Bathtub,
    Washbasin,
    Mirror,
    BathroomCabinet,
    // Lighting, comfort and decoration
    CeilingLamp,
    PendantLamp,
    WallLamp,
    Downlight,
    PanelLight,
    CeilingFan,
    AirConditioner,
    WallArt,
    // Facade decoration
    FacadePanel,
    VerticalSlats,
    HorizontalSlats,
    Cornice,
    WindowSurround,
    Shutters,
    ClassicColumn,
    PlanterBox,
    Vase,
    // Outdoor
    OutdoorTable,
    OutdoorChair,
    SunLounger,
    Umbrella,
    GardenLight,
    Tree,
    /// A model imported from a file; its geometry comes from the asset
    /// (`Furniture::asset`), not from this module. Not in [`CATALOG`].
    Imported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum FurnitureCategory {
    Living,
    Bedroom,
    Kitchen,
    Bathroom,
    Lighting,
    Decor,
    Outdoor,
    /// Decoration for outside walls.
    Facade,
}

/// What an item hangs from. Floor and wall items measure their elevation
/// from the floor; ceiling items measure it down from the ceiling.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum Mount {
    Floor,
    Wall,
    Ceiling,
}

/// Material slots. `MAIN` and `ACCENT` use the item's own materials; the
/// others are fixed finishes (chrome, glass, …).
pub const MAIN: usize = 0;
pub const ACCENT: usize = 1;
pub const METAL: usize = 2;
pub const GLASS: usize = 3;
pub const CERAMIC: usize = 4;
pub const DARK: usize = 5;
pub const FOLIAGE: usize = 6;
pub const SOIL: usize = 7;
pub const MIRROR: usize = 8;
/// Glowing part of a light (shade, globe); emissive while the light is on.
pub const GLOW: usize = 9;
pub const SLOT_COUNT: usize = 10;

/// Built-in material of a fixed slot.
pub fn slot_material(slot: usize) -> Option<&'static str> {
    Some(match slot {
        METAL => "metal-chrome",
        GLASS => "glass-clear",
        CERAMIC => "ceramic-white",
        DARK => "plastic-black",
        FOLIAGE => "foliage",
        SOIL => "soil",
        MIRROR => "mirror",
        GLOW => "lamp-shade",
        _ => return None,
    })
}

/// Default light of a lamp.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct LightDefaults {
    /// `#rrggbb`.
    pub color: String,
    /// Luminous intensity in candela.
    pub intensity: f64,
    /// Distance in metres where the light fades out.
    pub range: f64,
    /// Whether the lamp starts switched on.
    pub on: bool,
    /// Spotlights: default full cone angle in degrees.
    pub beam: Option<f64>,
}

/// Static description of one catalog item.
pub struct Spec {
    pub kind: FurnitureKind,
    pub name: &'static str,
    pub category: FurnitureCategory,
    /// Width (x), depth (y), height in metres.
    pub size: [f64; 3],
    pub mount: Mount,
    /// Default elevation (see [`Mount`]).
    pub elevation: f64,
    pub material: &'static str,
    pub accent: &'static str,
    /// Takes part in collision checks (rugs and wall art do not).
    pub collides: bool,
    /// Extra search words.
    pub tags: &'static str,
    /// Lamp light (colour, candela, range, on).
    pub light: Option<(&'static str, f64, f64, bool)>,
}

use FurnitureCategory as C;
use FurnitureKind as K;
use Mount::*;

macro_rules! item {
    ($k:ident, $name:expr, $cat:ident, [$w:expr, $d:expr, $h:expr], $mount:ident, $elev:expr, $mat:expr, $acc:expr, $col:expr, $tags:expr, $light:expr) => {
        Spec {
            kind: K::$k,
            name: $name,
            category: C::$cat,
            size: [$w, $d, $h],
            mount: $mount,
            elevation: $elev,
            material: $mat,
            accent: $acc,
            collides: $col,
            tags: $tags,
            light: $light,
        }
    };
}

/// Placeholder spec of imported models (size and materials come from the asset).
pub const IMPORTED: Spec = item!(
    Imported,
    "Imported model",
    Decor,
    [1.0, 1.0, 1.0],
    Floor,
    0.0,
    "paint-white",
    "paint-white",
    true,
    "imported model asset",
    None
);

/// The built-in catalog, in display order.
pub const CATALOG: &[Spec] = &[
    item!(
        Sofa,
        "Sofa",
        Living,
        [2.1, 0.9, 0.85],
        Floor,
        0.0,
        "fabric-grey",
        "wood-walnut",
        true,
        "couch settee three seater",
        None
    ),
    item!(
        Armchair,
        "Armchair",
        Living,
        [0.85, 0.85, 0.85],
        Floor,
        0.0,
        "fabric-beige",
        "wood-walnut",
        true,
        "chair seat lounge",
        None
    ),
    item!(
        CoffeeTable,
        "Coffee table",
        Living,
        [1.1, 0.6, 0.42],
        Floor,
        0.0,
        "wood-oak",
        "metal-black",
        true,
        "table low",
        None
    ),
    item!(
        TvCabinet,
        "TV cabinet",
        Living,
        [1.8, 0.45, 0.5],
        Floor,
        0.0,
        "wood-walnut",
        "metal-black",
        true,
        "media console sideboard",
        None
    ),
    item!(
        Television,
        "Television",
        Living,
        [1.25, 0.06, 0.75],
        Wall,
        1.0,
        "plastic-black",
        "plastic-black",
        true,
        "tv screen",
        None
    ),
    item!(
        Bookshelf,
        "Bookshelf",
        Living,
        [0.9, 0.35, 1.9],
        Floor,
        0.0,
        "wood-oak",
        "fabric-blue",
        true,
        "shelves books storage",
        None
    ),
    item!(
        Rug,
        "Carpet",
        Living,
        [2.0, 1.4, 0.01],
        Floor,
        0.0,
        "fabric-beige",
        "fabric-beige",
        false,
        "rug mat",
        None
    ),
    item!(
        Plant,
        "Plant",
        Living,
        [0.5, 0.5, 1.2],
        Floor,
        0.0,
        "foliage",
        "ceramic-dark",
        true,
        "pot green decorative",
        None
    ),
    item!(
        FloorLamp,
        "Floor lamp",
        Lighting,
        [0.4, 0.4, 1.6],
        Floor,
        0.0,
        "metal-black",
        "metal-black",
        true,
        "standing light",
        Some(("#ffd8a8", 40.0, 6.0, true))
    ),
    item!(
        SingleBed,
        "Single bed",
        Bedroom,
        [1.0, 2.05, 0.9],
        Floor,
        0.0,
        "wood-oak",
        "fabric-white",
        true,
        "bed",
        None
    ),
    item!(
        DoubleBed,
        "Double bed",
        Bedroom,
        [1.7, 2.15, 1.0],
        Floor,
        0.0,
        "wood-walnut",
        "fabric-white",
        true,
        "bed queen king",
        None
    ),
    item!(
        Wardrobe,
        "Wardrobe",
        Bedroom,
        [1.2, 0.6, 2.1],
        Floor,
        0.0,
        "laminate-white",
        "metal-chrome",
        true,
        "closet cupboard",
        None
    ),
    item!(
        Nightstand,
        "Nightstand",
        Bedroom,
        [0.45, 0.4, 0.5],
        Floor,
        0.0,
        "wood-walnut",
        "metal-chrome",
        true,
        "bedside table",
        None
    ),
    item!(
        DressingTable,
        "Dressing table",
        Bedroom,
        [1.0, 0.45, 1.5],
        Floor,
        0.0,
        "laminate-white",
        "wood-oak",
        true,
        "vanity makeup mirror",
        None
    ),
    item!(
        Desk,
        "Desk",
        Bedroom,
        [1.2, 0.6, 0.75],
        Floor,
        0.0,
        "wood-oak",
        "metal-black",
        true,
        "office work table study",
        None
    ),
    item!(
        Chair,
        "Chair",
        Bedroom,
        [0.45, 0.5, 0.9],
        Floor,
        0.0,
        "wood-oak",
        "metal-black",
        true,
        "dining desk seat",
        None
    ),
    item!(
        TableLamp,
        "Table lamp",
        Lighting,
        [0.3, 0.3, 0.5],
        Floor,
        0.5,
        "ceramic-dark",
        "ceramic-dark",
        false,
        "bedside light",
        Some(("#ffd8a8", 25.0, 4.0, true))
    ),
    item!(
        KitchenCabinet,
        "Kitchen cabinet",
        Kitchen,
        [1.8, 0.6, 0.9],
        Floor,
        0.0,
        "laminate-white",
        "granite-dark",
        true,
        "counter base cupboard worktop",
        None
    ),
    item!(
        WallCabinet,
        "Wall cabinet",
        Kitchen,
        [1.2, 0.35, 0.7],
        Wall,
        1.45,
        "laminate-white",
        "metal-chrome",
        true,
        "upper cupboard",
        None
    ),
    item!(
        KitchenIsland,
        "Kitchen island",
        Kitchen,
        [1.8, 0.9, 0.9],
        Floor,
        0.0,
        "wood-walnut",
        "marble-white",
        true,
        "counter breakfast bar",
        None
    ),
    item!(
        KitchenSink,
        "Kitchen sink",
        Kitchen,
        [1.0, 0.6, 0.9],
        Floor,
        0.0,
        "laminate-white",
        "granite-dark",
        true,
        "basin tap faucet",
        None
    ),
    item!(
        Refrigerator,
        "Refrigerator",
        Kitchen,
        [0.7, 0.7, 1.85],
        Floor,
        0.0,
        "metal-aluminium",
        "plastic-black",
        true,
        "fridge freezer",
        None
    ),
    item!(
        Stove,
        "Stove",
        Kitchen,
        [0.6, 0.6, 0.9],
        Floor,
        0.0,
        "metal-white",
        "plastic-black",
        true,
        "cooker hob range burner",
        None
    ),
    item!(
        Oven,
        "Oven",
        Kitchen,
        [0.6, 0.6, 0.9],
        Floor,
        0.0,
        "metal-aluminium",
        "plastic-black",
        true,
        "baking",
        None
    ),
    item!(
        DiningTable,
        "Dining table",
        Kitchen,
        [1.6, 0.9, 0.75],
        Floor,
        0.0,
        "wood-oak",
        "wood-oak",
        true,
        "table eat",
        None
    ),
    item!(
        Toilet,
        "Toilet",
        Bathroom,
        [0.4, 0.7, 0.8],
        Floor,
        0.0,
        "ceramic-white",
        "ceramic-white",
        true,
        "wc lavatory",
        None
    ),
    item!(
        Shower,
        "Shower",
        Bathroom,
        [0.9, 0.9, 2.0],
        Floor,
        0.0,
        "ceramic-white",
        "metal-chrome",
        true,
        "cabin enclosure",
        None
    ),
    item!(
        Bathtub,
        "Bathtub",
        Bathroom,
        [1.7, 0.75, 0.55],
        Floor,
        0.0,
        "ceramic-white",
        "metal-chrome",
        true,
        "bath tub",
        None
    ),
    item!(
        Washbasin,
        "Washbasin",
        Bathroom,
        [0.55, 0.45, 0.9],
        Floor,
        0.0,
        "ceramic-white",
        "metal-chrome",
        true,
        "sink lavatory",
        None
    ),
    item!(
        Mirror,
        "Mirror",
        Bathroom,
        [0.6, 0.03, 0.8],
        Wall,
        1.1,
        "metal-black",
        "metal-black",
        false,
        "looking glass",
        None
    ),
    item!(
        BathroomCabinet,
        "Bathroom cabinet",
        Bathroom,
        [0.6, 0.15, 0.7],
        Wall,
        1.3,
        "laminate-white",
        "laminate-white",
        true,
        "medicine cabinet mirror",
        None
    ),
    item!(
        CeilingLamp,
        "Ceiling lamp",
        Lighting,
        [0.4, 0.4, 0.15],
        Ceiling,
        0.0,
        "metal-white",
        "metal-white",
        false,
        "light flush mount",
        Some(("#fff1dc", 80.0, 7.0, true))
    ),
    item!(
        PendantLamp,
        "Pendant lamp",
        Lighting,
        [0.35, 0.35, 0.8],
        Ceiling,
        0.0,
        "metal-black",
        "metal-black",
        false,
        "hanging light",
        Some(("#ffd8a8", 60.0, 6.0, true))
    ),
    item!(
        WallLamp,
        "Wall lamp",
        Lighting,
        [0.15, 0.2, 0.25],
        Wall,
        1.8,
        "metal-black",
        "metal-black",
        false,
        "sconce exterior outdoor light",
        Some(("#ffd8a8", 30.0, 5.0, true))
    ),
    item!(
        Downlight,
        "Recessed spotlight",
        Lighting,
        [0.1, 0.1, 0.03],
        Ceiling,
        0.0,
        "metal-white",
        "metal-white",
        false,
        "downlight spot recessed can light",
        Some(("#ffe2bd", 300.0, 6.0, true))
    ),
    item!(
        PanelLight,
        "LED panel",
        Lighting,
        [0.6, 0.6, 0.03],
        Ceiling,
        0.0,
        "metal-white",
        "metal-white",
        false,
        "panel office square flat light",
        Some(("#fff6ea", 200.0, 7.0, true))
    ),
    item!(
        CeilingFan,
        "Ceiling fan",
        Lighting,
        [1.2, 1.2, 0.4],
        Ceiling,
        0.0,
        "metal-white",
        "wood-walnut",
        false,
        "fan",
        Some(("#fff1dc", 50.0, 6.0, false))
    ),
    item!(
        AirConditioner,
        "Air conditioner",
        Decor,
        [0.9, 0.22, 0.3],
        Wall,
        2.2,
        "metal-white",
        "metal-white",
        true,
        "ac split unit cooling",
        None
    ),
    item!(
        WallArt,
        "Wall art",
        Decor,
        [0.8, 0.03, 0.6],
        Wall,
        1.4,
        "metal-black",
        "paint-sage",
        false,
        "picture painting frame",
        None
    ),
    item!(
        Vase,
        "Vase",
        Decor,
        [0.25, 0.25, 0.4],
        Floor,
        0.0,
        "ceramic-dark",
        "ceramic-dark",
        true,
        "decoration pot",
        None
    ),
    item!(
        OutdoorTable,
        "Outdoor table",
        Outdoor,
        [1.0, 1.0, 0.74],
        Floor,
        0.0,
        "wood-oak",
        "metal-black",
        true,
        "garden patio table round",
        None
    ),
    item!(
        OutdoorChair,
        "Outdoor chair",
        Outdoor,
        [0.65, 0.7, 0.85],
        Floor,
        0.0,
        "wood-oak",
        "fabric-beige",
        true,
        "garden patio chair",
        None
    ),
    item!(
        SunLounger,
        "Sun lounger",
        Outdoor,
        [0.7, 1.9, 0.75],
        Floor,
        0.0,
        "wood-oak",
        "fabric-white",
        true,
        "deck chair pool",
        None
    ),
    item!(
        Umbrella,
        "Garden umbrella",
        Outdoor,
        [2.5, 2.5, 2.4],
        Floor,
        0.0,
        "fabric-beige",
        "metal-black",
        true,
        "parasol shade",
        None
    ),
    item!(
        GardenLight,
        "Garden light",
        Outdoor,
        [0.15, 0.15, 0.8],
        Floor,
        0.0,
        "metal-black",
        "metal-black",
        true,
        "bollard post exterior outdoor light lamp",
        Some(("#ffd8a8", 20.0, 5.0, true))
    ),
    item!(
        Tree,
        "Tree",
        Outdoor,
        [2.5, 2.5, 4.5],
        Floor,
        0.0,
        "foliage",
        "wood-walnut",
        true,
        "garden plant landscape",
        None
    ),
    item!(
        FacadePanel,
        "Facade panel",
        Facade,
        [1.8, 0.05, 2.4],
        Wall,
        0.3,
        "wood-cladding",
        "metal-black",
        false,
        "cladding exterior board decorative",
        None
    ),
    item!(
        VerticalSlats,
        "Vertical slats",
        Facade,
        [1.5, 0.09, 2.6],
        Wall,
        0.2,
        "wood-walnut",
        "metal-black",
        false,
        "battens screen exterior louvre decorative",
        None
    ),
    item!(
        HorizontalSlats,
        "Horizontal slats",
        Facade,
        [1.5, 0.09, 1.2],
        Wall,
        1.0,
        "wood-walnut",
        "metal-black",
        false,
        "louvre sun screen exterior decorative",
        None
    ),
    item!(
        Cornice,
        "Cornice",
        Facade,
        [3.0, 0.2, 0.2],
        Wall,
        2.75,
        "plaster-exterior",
        "plaster-exterior",
        false,
        "moulding molding band classic lis exterior",
        None
    ),
    item!(
        WindowSurround,
        "Window surround",
        Facade,
        [1.5, 0.08, 1.5],
        Wall,
        0.75,
        "paint-white",
        "paint-white",
        false,
        "frame trim moulding exterior",
        None
    ),
    item!(
        Shutters,
        "Window shutters",
        Facade,
        [2.2, 0.05, 1.2],
        Wall,
        0.9,
        "wood-walnut",
        "wood-walnut",
        false,
        "louvre traditional jendela exterior",
        None
    ),
    item!(
        PlanterBox,
        "Planter box",
        Facade,
        [1.2, 0.25, 0.45],
        Wall,
        0.45,
        "wood-oak",
        "foliage",
        false,
        "window box flowers plants exterior",
        None
    ),
    item!(
        ClassicColumn,
        "Classic column",
        Facade,
        [0.45, 0.45, 3.0],
        Floor,
        0.0,
        "plaster-exterior",
        "plaster-exterior",
        true,
        "pillar pilar decorative porch exterior",
        None
    ),
];

pub fn spec(kind: FurnitureKind) -> &'static Spec {
    if kind == K::Imported {
        return &IMPORTED;
    }
    CATALOG
        .iter()
        .find(|s| s.kind == kind)
        .expect("every kind is in the catalog")
}

impl Spec {
    pub fn light_defaults(&self) -> Option<LightDefaults> {
        self.light
            .map(|(color, intensity, range, on)| LightDefaults {
                color: color.into(),
                intensity,
                range,
                on,
                beam: match light_shape(self.kind) {
                    LightShape::Spot { beam } => Some(beam),
                    _ => None,
                },
            })
    }
}

/// Catalog entry as sent to the UI (with the plan symbol at default size).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct CatalogItem {
    pub kind: FurnitureKind,
    pub name: String,
    pub category: FurnitureCategory,
    pub size: [f64; 3],
    pub mount: Mount,
    pub elevation: f64,
    pub material: String,
    pub accent: String,
    pub collides: bool,
    /// Depth always equals width (one diameter).
    pub round: bool,
    pub tags: String,
    pub light: Option<LightDefaults>,
    /// Shown in the furniture library (false for the imported-model kind).
    pub listed: bool,
    /// Plan symbol at the default size, local frame (closed polygons).
    pub symbol: Vec<Vec<[f64; 2]>>,
}

pub fn catalog() -> Vec<CatalogItem> {
    let r = |v: f64| (v * 1e4).round() / 1e4;
    CATALOG
        .iter()
        .chain(std::iter::once(&IMPORTED))
        .map(|s| {
            let kit = build(s.kind, DVec3::from(s.size));
            let mut symbol: Vec<Vec<[f64; 2]>> = kit
                .symbol
                .closed
                .iter()
                .map(|p| p.iter().map(|q| [r(q.x), r(q.y)]).collect())
                .collect();
            symbol.extend(
                kit.symbol
                    .open
                    .iter()
                    .map(|p| p.iter().map(|q| [r(q.x), r(q.y)]).collect()),
            );
            CatalogItem {
                kind: s.kind,
                name: s.name.into(),
                category: s.category,
                size: s.size,
                mount: s.mount,
                elevation: s.elevation,
                material: s.material.into(),
                accent: s.accent.into(),
                collides: s.collides,
                round: is_round(s.kind),
                tags: s.tags.into(),
                light: s.light_defaults(),
                listed: s.kind != K::Imported,
                symbol,
            }
        })
        .collect()
}

/// Round items have one diameter: their depth always equals their width.
pub fn is_round(kind: FurnitureKind) -> bool {
    matches!(
        kind,
        K::Plant
            | K::Tree
            | K::FloorLamp
            | K::TableLamp
            | K::CeilingLamp
            | K::PendantLamp
            | K::Downlight
            | K::CeilingFan
            | K::Vase
            | K::Umbrella
            | K::GardenLight
            | K::ClassicColumn
    )
}

/// Height the item reaches above its own size (a kitchen tap above the
/// worktop). Zero for everything else.
pub fn extra_height(kind: FurnitureKind) -> f64 {
    if kind == K::KitchenSink {
        0.3
    } else {
        0.0
    }
}

/// Where the light of a lamp comes from, local `(x, y, z)`.
pub fn light_emitter(kind: FurnitureKind, size: DVec3) -> Option<DVec3> {
    let (_w, d, h) = (size.x, size.y, size.z);
    Some(match kind {
        K::FloorLamp => DVec3::new(0.0, 0.0, h - 0.15),
        K::TableLamp => DVec3::new(0.0, 0.0, h * 0.75),
        K::CeilingLamp => DVec3::new(0.0, 0.0, h * 0.3),
        K::PendantLamp => DVec3::new(0.0, 0.0, h * 0.12),
        K::WallLamp => DVec3::new(0.0, d * 0.5 - globe_radius(size), h * 0.5),
        K::CeilingFan => DVec3::new(0.0, 0.0, h * 0.25),
        K::GardenLight => DVec3::new(0.0, 0.0, h - 0.09),
        K::Downlight | K::PanelLight => DVec3::new(0.0, 0.0, 0.0),
        _ => return None,
    })
}

/// How a lamp spreads its light.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LightShape {
    /// In every direction (bulbs, globes, shades).
    Point,
    /// A downward cone; `beam` is the default full cone angle in degrees.
    Spot { beam: f64 },
    /// A flat glowing rectangle facing down. The 3D view approximates it
    /// with a wide, soft-edged downward light that casts shadows.
    Panel,
}

pub fn light_shape(kind: FurnitureKind) -> LightShape {
    match kind {
        K::Downlight => LightShape::Spot { beam: 60.0 },
        K::PanelLight => LightShape::Panel,
        _ => LightShape::Point,
    }
}

fn globe_radius(size: DVec3) -> f64 {
    (size.x * 0.5)
        .min((size.y - 0.03) * 0.5)
        .min(size.z * 0.4)
        .max(0.02)
}

fn v2(x: f64, y: f64) -> DVec2 {
    DVec2::new(x, y)
}
fn v3(x: f64, y: f64, z: f64) -> DVec3 {
    DVec3::new(x, y, z)
}

/// Four legs inset from the footprint corners (not drawn on the plan).
#[allow(clippy::too_many_arguments)]
fn legs(k: &mut Kit, slot: usize, hw: f64, hd: f64, inset: f64, size: f64, z0: f64, z1: f64) {
    let s = size.min(hw).min(hd);
    k.hidden(|k| {
        for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let (cx, cy) = (sx * (hw - inset - s * 0.5), sy * (hd - inset - s * 0.5));
            k.bx(
                slot,
                cx - s * 0.5,
                cx + s * 0.5,
                cy - s * 0.5,
                cy + s * 0.5,
                z0,
                z1,
            );
        }
    });
}

/// Fronts of `n` doors/drawers between `x0..x1` on the front face.
#[allow(clippy::too_many_arguments)]
fn fronts(
    k: &mut Kit,
    slot: usize,
    handle: Option<usize>,
    x0: f64,
    x1: f64,
    y_back: f64,
    y_front: f64,
    z0: f64,
    z1: f64,
    n: usize,
    handle_low: bool,
) {
    let n = n.max(1);
    let gap = 0.004;
    let fw = (x1 - x0) / n as f64;
    let hy = y_front - y_back;
    let door_front = if handle.is_some() {
        y_front - hy * 0.4
    } else {
        y_front
    };
    k.hidden(|k| {
        for i in 0..n {
            let a = x0 + fw * i as f64 + gap;
            let b = a + fw - 2.0 * gap;
            k.bx(slot, a, b, y_back, door_front, z0 + gap, z1 - gap);
            if let Some(hs) = handle {
                // Handle beside the meeting edge of door pairs, centred otherwise.
                let hx = if n == 1 {
                    (a + b) * 0.5
                } else if i % 2 == 0 {
                    b - 0.04
                } else {
                    a + 0.04
                };
                let (hz0, hz1) = if handle_low {
                    (z0 + 0.04, z0 + 0.04 + (z1 - z0).min(0.6) * 0.3)
                } else {
                    (z1 - 0.04 - (z1 - z0).min(0.6) * 0.3, z1 - 0.04)
                };
                k.bx(
                    hs,
                    hx - 0.008,
                    hx + 0.008,
                    door_front,
                    y_front,
                    hz0.max(z0),
                    hz1.min(z1),
                );
            }
        }
    });
}

/// Build an item at a given size. Meshes are indexed by slot.
pub fn build(kind: FurnitureKind, size: DVec3) -> Kit {
    let mut k = Kit::new(SLOT_COUNT);
    let (w, d, h) = (size.x.max(0.02), size.y.max(0.005), size.z.max(0.005));
    let (hw, hd) = (w * 0.5, d * 0.5);
    let m = MAIN;
    let a = ACCENT;
    match kind {
        K::Sofa | K::Armchair => {
            let leg = (h * 0.12).min(0.12);
            let seat = (h * 0.5).min(0.45).max(leg + 0.05);
            let arm_w = (w * 0.1).clamp(0.05, 0.2);
            let back_d = (d * 0.22).clamp(0.05, 0.25);
            let arm_h = (seat + (h - seat) * 0.45).min(h);
            legs(&mut k, a, hw, hd, 0.03, 0.05, 0.0, leg);
            k.bx(
                m,
                -hw + arm_w,
                hw - arm_w,
                -hd + back_d,
                hd,
                leg,
                seat - 0.08,
            );
            k.bx(m, -hw, hw, -hd, -hd + back_d, leg, h);
            k.bx(m, -hw, -hw + arm_w, -hd + back_d, hd, leg, arm_h);
            k.bx(m, hw - arm_w, hw, -hd + back_d, hd, leg, arm_h);
            let inner = w - 2.0 * arm_w;
            let n = ((inner / 0.65).round() as usize).max(1);
            let cw = inner / n as f64;
            for i in 0..n {
                let x0 = -hw + arm_w + cw * i as f64;
                k.bx(
                    m,
                    x0 + 0.005,
                    x0 + cw - 0.005,
                    -hd + back_d,
                    hd - 0.01,
                    seat - 0.08,
                    seat,
                );
            }
        }
        K::CoffeeTable | K::DiningTable | K::Desk => {
            let top_t = 0.035_f64.min(h * 0.2);
            k.bx(m, -hw, hw, -hd, hd, h - top_t, h);
            let leg_slot = if kind == K::DiningTable { m } else { a };
            legs(&mut k, leg_slot, hw, hd, 0.04, 0.05, 0.0, h - top_t);
            if kind == K::CoffeeTable {
                k.hidden(|k| {
                    k.bx(
                        m,
                        -hw + 0.06,
                        hw - 0.06,
                        -hd + 0.06,
                        hd - 0.06,
                        h * 0.25,
                        h * 0.25 + 0.02,
                    )
                });
            }
            if kind == K::Desk && w > 0.9 {
                // Drawer unit under the right end.
                let x0 = hw - (w * 0.33).min(0.42);
                k.hidden(|k| {
                    k.bx(m, x0, hw - 0.04, -hd + 0.04, hd - 0.02, 0.08, h - top_t);
                });
                fronts(
                    &mut k,
                    m,
                    Some(METAL),
                    x0,
                    hw - 0.04,
                    hd - 0.02,
                    hd,
                    0.08,
                    h - top_t,
                    1,
                    false,
                );
            }
        }
        K::TvCabinet
        | K::Nightstand
        | K::Wardrobe
        | K::KitchenCabinet
        | K::WallCabinet
        | K::BathroomCabinet
        | K::KitchenSink
        | K::KitchenIsland => {
            let is_kitchen = matches!(kind, K::KitchenCabinet | K::KitchenSink | K::KitchenIsland);
            let wall_hung = matches!(kind, K::WallCabinet | K::BathroomCabinet);
            let plinth = if wall_hung {
                0.0
            } else if is_kitchen {
                (h * 0.11).min(0.1)
            } else {
                (h * 0.1).min(0.08)
            };
            let top_t = if is_kitchen {
                0.04_f64.min(h * 0.1)
            } else {
                0.0
            };
            let front_t = 0.02_f64.min(d * 0.1);
            let back_overhang = if kind == K::KitchenIsland && d > 0.8 {
                0.25
            } else {
                0.0
            };
            let body_front = hd - front_t - if is_kitchen { 0.02 } else { 0.0 };
            // Plinth (or legs for small furniture).
            if plinth > 0.0 {
                if kind == K::TvCabinet || kind == K::Nightstand {
                    legs(&mut k, a, hw, hd, 0.03, 0.04, 0.0, plinth);
                } else {
                    k.hidden(|k| {
                        k.bx(
                            DARK,
                            -hw + 0.02,
                            hw - 0.02,
                            -hd + back_overhang + 0.02,
                            body_front - 0.05,
                            0.0,
                            plinth,
                        )
                    });
                }
            }
            let body_top = h - top_t;
            k.bx(
                m,
                -hw,
                hw,
                -hd + back_overhang,
                body_front,
                plinth,
                body_top,
            );
            if top_t > 0.0 {
                if kind == K::KitchenSink {
                    // Worktop around the basin.
                    let (bw, bd) = (
                        (w - 0.2).clamp(0.2, 0.8) * 0.5,
                        (d - 0.2).clamp(0.15, 0.45) * 0.5,
                    );
                    let cy = 0.0;
                    k.bx(a, -hw, hw, -hd, cy - bd, h - top_t, h);
                    k.bx(a, -hw, hw, cy + bd, hd, h - top_t, h);
                    k.bx(a, -hw, -bw, cy - bd, cy + bd, h - top_t, h);
                    k.bx(a, bw, hw, cy - bd, cy + bd, h - top_t, h);
                    // Basin and tap.
                    k.hidden(|k| {
                        k.bx(METAL, -bw, bw, cy - bd, cy + bd, h - 0.2, h - 0.19);
                        for (x0, x1, y0, y1) in [
                            (-bw, bw, cy - bd, cy - bd + 0.01),
                            (-bw, bw, cy + bd - 0.01, cy + bd),
                            (-bw, -bw + 0.01, cy - bd, cy + bd),
                            (bw - 0.01, bw, cy - bd, cy + bd),
                        ] {
                            k.bx(METAL, x0, x1, y0, y1, h - 0.2, h);
                        }
                    });
                    let ty = cy - bd - 0.05;
                    k.cyl(METAL, v2(0.0, ty), 0.02, h, h + 0.3);
                    k.beam(
                        METAL,
                        v3(0.0, ty, h + 0.28),
                        v3(0.0, ty + 0.2, h + 0.28),
                        0.03,
                        0.03,
                    );
                    k.line(vec![
                        v2(-bw, cy - bd),
                        v2(bw, cy - bd),
                        v2(bw, cy + bd),
                        v2(-bw, cy + bd),
                        v2(-bw, cy - bd),
                    ]);
                } else {
                    k.bx(a, -hw, hw, -hd, hd, h - top_t, h);
                }
            }
            let n = match kind {
                K::Wardrobe => ((w / 0.5).round() as usize).max(1),
                K::Nightstand => 1,
                K::BathroomCabinet => 1,
                _ => ((w / 0.6).round() as usize).max(1),
            };
            let front_slot = if kind == K::BathroomCabinet {
                MIRROR
            } else {
                m
            };
            let handle = match kind {
                K::BathroomCabinet => None,
                K::TvCabinet | K::Nightstand => Some(a),
                K::Wardrobe | K::WallCabinet => Some(a),
                _ => Some(METAL),
            };
            fronts(
                &mut k,
                front_slot,
                handle,
                -hw,
                hw,
                body_front,
                hd - if is_kitchen { 0.02 } else { 0.0 },
                plinth.max(0.0),
                body_top,
                n,
                kind == K::WallCabinet,
            );
        }
        K::Television => {
            k.bx(DARK, -hw, hw, -hd, hd, 0.0, h);
            k.hidden(|k| {
                k.bx(
                    GLASS,
                    -hw + 0.015,
                    hw - 0.015,
                    hd - 0.002,
                    hd,
                    0.015,
                    h - 0.015,
                )
            });
        }
        K::Bookshelf => {
            let t = 0.02_f64.min(w * 0.1);
            k.bx(m, -hw, -hw + t, -hd, hd, 0.0, h);
            k.bx(m, hw - t, hw, -hd, hd, 0.0, h);
            k.bx(m, -hw + t, hw - t, -hd, hd, h - t, h);
            k.hidden(|k| {
                k.bx(m, -hw + t, hw - t, -hd, -hd + 0.01, 0.0, h - t);
                k.bx(m, -hw + t, hw - t, -hd, hd, 0.0, 0.06);
            });
            let shelves = (((h - 0.06) / 0.35).floor() as usize).max(1);
            let gap = (h - 0.06 - t) / shelves as f64;
            for i in 0..shelves {
                let z = 0.06 + gap * i as f64;
                if i > 0 {
                    k.hidden(|k| k.bx(m, -hw + t, hw - t, -hd + 0.01, hd, z - t, z));
                }
                // A row of books of varying height and thickness.
                let mut x = -hw + t + 0.01;
                let mut j = 0;
                while x < hw - t - 0.06 && (i + j) % 7 != 6 {
                    let bt = 0.025 + 0.012 * ((i * 3 + j * 5) % 4) as f64;
                    let bh = (gap - 0.03) * (0.7 + 0.08 * ((i + j * 2) % 4) as f64);
                    let x1 = (x + bt).min(hw - t - 0.005);
                    k.hidden(|k| {
                        k.bx(
                            a,
                            x,
                            x1,
                            -hd + 0.03,
                            hd - 0.03,
                            z,
                            (z + bh).min(z + gap - t - 0.01),
                        )
                    });
                    x = x1 + 0.003;
                    j += 1;
                }
            }
        }
        K::Rug => {
            k.bx(m, -hw, hw, -hd, hd, 0.0, h);
            k.line(vec![
                v2(-hw + 0.08, -hd + 0.08),
                v2(hw - 0.08, -hd + 0.08),
                v2(hw - 0.08, hd - 0.08),
                v2(-hw + 0.08, hd - 0.08),
                v2(-hw + 0.08, -hd + 0.08),
            ]);
        }
        K::Plant | K::Tree => {
            let r = hw.min(hd);
            if kind == K::Plant {
                let pr = r * 0.6;
                let ph = (h * 0.3).min(0.4);
                k.frustum(a, v2(0.0, 0.0), pr * 0.75, pr, 0.0, ph);
                k.hidden(|k| {
                    k.cyl(SOIL, v2(0.0, 0.0), pr * 0.92, ph, ph + 0.01);
                    k.cyl(SOIL, v2(0.0, 0.0), 0.015, ph, h * 0.6);
                });
                let fr = r.min((h - ph) * 0.4);
                k.ball(m, v2(0.0, 0.0), h - fr, fr);
                let sr = fr * 0.6;
                k.ball(m, v2((r - sr) * 0.8, 0.0), h - fr * 1.6, sr);
                k.ball(m, v2(-(r - sr) * 0.7, (r - sr) * 0.4), h - fr * 1.4, sr);
            } else {
                let trunk_h = h * 0.45;
                k.hidden(|k| {
                    k.frustum(
                        a,
                        v2(0.0, 0.0),
                        (r * 0.08).max(0.05),
                        (r * 0.05).max(0.03),
                        0.0,
                        trunk_h + r * 0.3,
                    )
                });
                let cr = r.min(h * 0.32);
                k.ball(m, v2(0.0, 0.0), h - cr, cr);
                let sr = cr * 0.62;
                for (i, (dx, dy)) in [(0.6, 0.2), (-0.55, 0.35), (0.05, -0.6)]
                    .into_iter()
                    .enumerate()
                {
                    let off = (r - sr).max(0.0);
                    k.ball(
                        m,
                        v2(dx * off, dy * off),
                        h - cr * (1.25 + 0.1 * i as f64),
                        sr,
                    );
                }
            }
        }
        K::FloorLamp | K::TableLamp => {
            let r = hw.min(hd);
            if kind == K::FloorLamp {
                k.cyl(m, v2(0.0, 0.0), r * 0.7, 0.0, 0.03);
                k.hidden(|k| k.cyl(m, v2(0.0, 0.0), 0.012, 0.03, h - 0.3));
                k.frustum(GLOW, v2(0.0, 0.0), r, r * 0.7, h - 0.32, h);
            } else {
                k.frustum(m, v2(0.0, 0.0), r * 0.45, r * 0.3, 0.0, h * 0.45);
                k.hidden(|k| k.cyl(METAL, v2(0.0, 0.0), 0.01, h * 0.45, h * 0.55));
                k.frustum(GLOW, v2(0.0, 0.0), r, r * 0.65, h * 0.5, h);
            }
        }
        K::SingleBed | K::DoubleBed => {
            let leg = (h * 0.1).min(0.1);
            let frame_top = (h * 0.35).min(0.35).max(leg + 0.05);
            let mattress_top = (frame_top + 0.2).min(h * 0.7);
            let pillow_top = (mattress_top + 0.1).min(h);
            let head_t = 0.06_f64.min(d * 0.1);
            legs(&mut k, m, hw, hd, 0.02, 0.06, 0.0, leg);
            k.bx(m, -hw, hw, -hd, -hd + head_t, 0.0, h);
            k.bx(m, -hw, hw, -hd + head_t, hd, leg, frame_top);
            k.bx(
                a,
                -hw + 0.03,
                hw - 0.03,
                -hd + head_t + 0.02,
                hd - 0.03,
                frame_top,
                mattress_top,
            );
            let n = if w >= 1.3 { 2 } else { 1 };
            let pw = (w - 0.12) / n as f64;
            for i in 0..n {
                let x0 = -hw + 0.06 + pw * i as f64;
                k.bx(
                    a,
                    x0 + 0.03,
                    x0 + pw - 0.03,
                    -hd + head_t + 0.06,
                    -hd + head_t + 0.06 + (d * 0.18).min(0.4),
                    mattress_top,
                    pillow_top,
                );
            }
            // Folded duvet edge.
            let fold = -hd + d * 0.42;
            k.line(vec![v2(-hw + 0.03, fold), v2(hw - 0.03, fold)]);
        }
        K::DressingTable => {
            let top = (h * 0.5).min(0.76);
            let top_t = 0.03;
            k.bx(m, -hw, hw, -hd, hd, top - top_t, top);
            legs(&mut k, m, hw, hd, 0.02, 0.04, 0.0, top - top_t);
            let mw = (w * 0.3).min(0.45);
            k.hidden(|k| {
                k.bx(a, -mw - 0.02, mw + 0.02, -hd, -hd + 0.02, top, h);
                k.bx(
                    MIRROR,
                    -mw,
                    mw,
                    -hd + 0.02,
                    -hd + 0.025,
                    top + 0.02,
                    h - 0.02,
                );
            });
            fronts(
                &mut k,
                m,
                Some(a),
                -hw + 0.02,
                hw - 0.02,
                hd - 0.02,
                hd,
                top - top_t - 0.16,
                top - top_t,
                2,
                false,
            );
        }
        K::Chair | K::OutdoorChair => {
            let seat = (h * 0.5).min(0.46);
            let seat_t = 0.04;
            let back_t = 0.04_f64.min(d * 0.15);
            let leg_slot = if kind == K::Chair { a } else { m };
            legs(&mut k, leg_slot, hw, hd, 0.01, 0.035, 0.0, seat - seat_t);
            k.bx(m, -hw, hw, -hd + back_t, hd, seat - seat_t, seat);
            k.bx(m, -hw, hw, -hd, -hd + back_t, seat - seat_t, h);
            if kind == K::OutdoorChair {
                let arm = 0.05_f64.min(w * 0.1);
                let arm_h = (seat + 0.22).min(h);
                k.bx(m, -hw, -hw + arm, -hd + back_t, hd, arm_h - 0.03, arm_h);
                k.bx(m, hw - arm, hw, -hd + back_t, hd, arm_h - 0.03, arm_h);
                k.bx(
                    a,
                    -hw + arm + 0.01,
                    hw - arm - 0.01,
                    -hd + back_t,
                    hd - 0.02,
                    seat,
                    seat + 0.06,
                );
            }
        }
        K::Refrigerator => {
            k.bx(m, -hw, hw, -hd, hd - 0.03, 0.0, h);
            let split = h * 0.35;
            k.hidden(|k| {
                k.bx(
                    m,
                    -hw + 0.005,
                    hw - 0.005,
                    hd - 0.03,
                    hd - 0.012,
                    0.01,
                    split - 0.005,
                );
                k.bx(
                    m,
                    -hw + 0.005,
                    hw - 0.005,
                    hd - 0.03,
                    hd - 0.012,
                    split + 0.005,
                    h - 0.01,
                );
                k.bx(
                    a,
                    hw - 0.07,
                    hw - 0.05,
                    hd - 0.012,
                    hd,
                    split + 0.05,
                    split + 0.45,
                );
                k.bx(
                    a,
                    hw - 0.07,
                    hw - 0.05,
                    hd - 0.012,
                    hd,
                    split - 0.3,
                    split - 0.05,
                );
            });
        }
        K::Stove | K::Oven => {
            k.bx(m, -hw, hw, -hd, hd - 0.02, 0.0, h - 0.03);
            k.bx(a, -hw, hw, -hd, hd - 0.02, h - 0.03, h - 0.01);
            if kind == K::Stove {
                for (x, y) in [(-0.25, -0.25), (0.25, -0.25), (0.25, 0.22), (-0.25, 0.22)] {
                    k.cyl(
                        METAL,
                        v2(x * w, y * d),
                        (w.min(d) * 0.12).min(0.09),
                        h - 0.01,
                        h,
                    );
                }
            } else {
                k.hidden(|k| k.bx(a, -hw, hw, -hd, -hd + 0.06, h - 0.01, h));
            }
            k.hidden(|k| {
                k.bx(
                    a,
                    -hw + 0.03,
                    hw - 0.03,
                    hd - 0.02,
                    hd - 0.005,
                    0.12,
                    h - 0.2,
                );
                k.bx(
                    METAL,
                    -hw + 0.08,
                    hw - 0.08,
                    hd - 0.005,
                    hd,
                    h - 0.24,
                    h - 0.21,
                );
            });
        }
        K::Toilet => {
            let tank_d = (d * 0.25).min(0.2);
            let seat_h = (h * 0.52).min(0.42);
            k.bx(m, -hw, hw, -hd, -hd + tank_d, seat_h - 0.05, h);
            let bowl_ry = (d - tank_d) * 0.5;
            let cy = -hd + tank_d + bowl_ry;
            k.hidden(|k| {
                k.ecyl(
                    m,
                    v2(0.0, cy - bowl_ry * 0.2),
                    hw * 0.55,
                    bowl_ry * 0.6,
                    0.0,
                    seat_h - 0.06,
                )
            });
            k.ecyl(m, v2(0.0, cy), hw * 0.95, bowl_ry, seat_h - 0.06, seat_h);
            k.line(
                ellipse(v2(0.0, cy + bowl_ry * 0.1), hw * 0.6, bowl_ry * 0.65, 16)
                    .into_iter()
                    .chain(std::iter::once(v2(hw * 0.6, cy + bowl_ry * 0.1)))
                    .collect(),
            );
        }
        K::Shower => {
            let tray = 0.05_f64.min(h * 0.1);
            k.bx(m, -hw, hw, -hd, hd, 0.0, tray);
            k.hidden(|k| {
                k.bx(GLASS, -hw, hw - 0.01, hd - 0.01, hd, tray, h - 0.1);
                k.bx(GLASS, hw - 0.01, hw, -hd, hd, tray, h - 0.1);
                k.bx(a, -hw, hw, hd - 0.015, hd, h - 0.1, h - 0.08);
                k.bx(a, hw - 0.015, hw, -hd, hd, h - 0.1, h - 0.08);
                k.cyl(
                    a,
                    v2(-hw + 0.08, -hd + 0.08),
                    0.012,
                    1.0_f64.min(h * 0.5),
                    h - 0.05,
                );
                k.beam(
                    a,
                    v3(-hw + 0.08, -hd + 0.08, h - 0.05),
                    v3(-hw + 0.08, -hd + 0.25, h - 0.05),
                    0.02,
                    0.02,
                );
                k.cyl(
                    a,
                    v2(-hw + 0.08, -hd + 0.27),
                    0.07_f64.min(hw * 0.4),
                    h - 0.07,
                    h - 0.04,
                );
            });
            k.line(vec![v2(-hw, -hd), v2(hw, hd)]);
            k.line(vec![v2(-hw, hd), v2(hw, -hd)]);
            k.cyl(METAL, v2(0.0, 0.0), 0.04, tray, tray + 0.002);
        }
        K::Bathtub => {
            let t = 0.08_f64.min(w * 0.1).min(d * 0.15);
            k.bx(m, -hw, hw, -hd, -hd + t, 0.0, h);
            k.bx(m, -hw, hw, hd - t, hd, 0.0, h);
            k.bx(m, -hw, -hw + t, -hd + t, hd - t, 0.0, h);
            k.bx(m, hw - t, hw, -hd + t, hd - t, 0.0, h);
            k.hidden(|k| {
                k.bx(
                    m,
                    -hw + t,
                    hw - t,
                    -hd + t,
                    hd - t,
                    0.0,
                    0.12_f64.min(h * 0.3),
                );
                k.bx(a, -hw + t * 0.25, -hw + t * 0.75, -0.03, 0.03, h - 0.001, h);
            });
            k.line(
                ellipse(v2(0.0, 0.0), hw - t - 0.05, hd - t - 0.03, 20)
                    .into_iter()
                    .chain(std::iter::once(v2(hw - t - 0.05, 0.0)))
                    .collect(),
            );
        }
        K::Washbasin => {
            let rim = h - 0.12;
            k.hidden(|k| {
                k.frustum(
                    m,
                    v2(0.0, -hd * 0.3),
                    hw.min(hd) * 0.45,
                    hw.min(hd) * 0.65,
                    0.0,
                    rim - 0.15,
                )
            });
            k.ecyl(m, v2(0.0, 0.0), hw, hd, rim - 0.15, rim);
            k.hidden(|k| {
                k.cyl(a, v2(0.0, -hd + 0.05), 0.02, rim, h);
                k.beam(
                    a,
                    v3(0.0, -hd + 0.05, h - 0.02),
                    v3(0.0, -hd + 0.16, h - 0.02),
                    0.025,
                    0.025,
                );
            });
            k.line(
                ellipse(v2(0.0, hd * 0.1), hw * 0.7, hd * 0.6, 16)
                    .into_iter()
                    .chain(std::iter::once(v2(hw * 0.7, hd * 0.1)))
                    .collect(),
            );
        }
        K::FacadePanel => {
            // Boards of about 60 × 60 cm on a backing, with open joints.
            let back = d * 0.5;
            k.bx(a, -hw, hw, -hd, -hd + back, 0.0, h);
            let nx = ((w / 0.6).round() as usize).max(1);
            let nz = ((h / 0.6).round() as usize).max(1);
            let (cw, ch) = (w / nx as f64, h / nz as f64);
            let g = 0.006_f64.min(cw * 0.1).min(ch * 0.1);
            for i in 0..nx {
                for j in 0..nz {
                    let (x, z) = (-hw + cw * i as f64, ch * j as f64);
                    let board =
                        |k: &mut Kit| k.bx(m, x + g, x + cw - g, -hd + back, hd, z + g, z + ch - g);
                    // One row is enough for the plan symbol.
                    if j == 0 {
                        board(&mut k);
                    } else {
                        k.hidden(|k| board(k));
                    }
                }
            }
        }
        K::VerticalSlats => {
            let rail = d * 0.35;
            let rh = 0.05_f64.min(h * 0.1);
            k.hidden(|k| {
                for z in [h * 0.12, h * 0.88 - rh] {
                    k.bx(a, -hw, hw, -hd, -hd + rail, z, z + rh);
                }
            });
            let n = ((w / 0.1).round() as usize).max(2);
            let t = (w / n as f64 * 0.45).min(0.05);
            for i in 0..n {
                let x = -hw + t * 0.5 + (w - t) * i as f64 / (n - 1) as f64;
                k.bx(m, x - t * 0.5, x + t * 0.5, -hd + rail, hd, 0.0, h);
            }
        }
        K::HorizontalSlats => {
            let post = d * 0.35;
            let pw = 0.05_f64.min(w * 0.1);
            for x in [-hw, hw - pw] {
                k.bx(a, x, x + pw, -hd, -hd + post, 0.0, h);
            }
            let n = ((h / 0.1).round() as usize).max(2);
            let t = (h / n as f64 * 0.45).min(0.05);
            for i in 0..n {
                let z = (h - t) * i as f64 / (n - 1) as f64;
                let slat = |k: &mut Kit| k.bx(m, -hw, hw, -hd + post, hd, z, z + t);
                if i == 0 {
                    slat(&mut k);
                } else {
                    k.hidden(|k| slat(k));
                }
            }
        }
        K::Cornice => {
            // Three steps growing outwards towards the top.
            for (i, f) in [0.45, 0.7, 1.0].into_iter().enumerate() {
                let (z0, z1) = (h * i as f64 / 3.0, h * (i + 1) as f64 / 3.0);
                k.bx(m, -hw, hw, -hd, -hd + d * f, z0, z1);
            }
        }
        K::WindowSurround => {
            let t = 0.12_f64.min(w * 0.2).min(h * 0.2);
            let face = hd - d * 0.3;
            k.bx(m, -hw, -hw + t, -hd, face, t * 0.6, h - t);
            k.bx(m, hw - t, hw, -hd, face, t * 0.6, h - t);
            k.bx(m, -hw, hw, -hd, face, h - t, h);
            // The sill stands out further than the frame.
            k.bx(m, -hw, hw, -hd, hd, 0.0, t * 0.6);
        }
        K::Shutters => {
            // One louvred leaf on each side of the window.
            let leaf = (w * 0.23).max(0.1);
            let t = (leaf * 0.12).min(0.05);
            for x0 in [-hw, hw - leaf] {
                let x1 = x0 + leaf;
                k.bx(m, x0, x0 + t, -hd, hd, 0.0, h);
                k.bx(m, x1 - t, x1, -hd, hd, 0.0, h);
                k.bx(m, x0 + t, x1 - t, -hd, hd, 0.0, t);
                k.hidden(|k| {
                    k.bx(m, x0 + t, x1 - t, -hd, hd, h - t, h);
                    let n = (((h - 2.0 * t) / 0.06).floor() as usize).max(1);
                    let step = (h - 2.0 * t) / n as f64;
                    for i in 0..n {
                        let z = t + step * (i as f64 + 0.2);
                        k.bx(m, x0 + t, x1 - t, -hd * 0.6, hd * 0.6, z, z + step * 0.6);
                    }
                });
            }
        }
        K::PlanterBox => {
            let box_h = h * 0.55;
            k.bx(m, -hw, hw, -hd, hd, 0.0, box_h);
            let n = ((w / (d * 0.9)).round() as usize).max(1);
            let r = (w / n as f64 * 0.5).min(hd).min(h - box_h) * 0.98;
            for i in 0..n {
                let x = -hw + w * (i as f64 + 0.5) / n as f64;
                k.ball(a, v2(x, 0.0), h - r, r);
            }
        }
        K::ClassicColumn => {
            let r = hw.min(hd);
            let base = 0.12_f64.min(h * 0.1);
            let cap = 0.18_f64.min(h * 0.12);
            let c = v2(0.0, 0.0);
            k.cyl(m, c, r, 0.0, base * 0.6);
            k.frustum(m, c, r * 0.92, r * 0.8, base * 0.6, base);
            k.frustum(m, c, r * 0.76, r * 0.64, base, h - cap);
            k.frustum(m, c, r * 0.68, r * 0.92, h - cap, h - cap * 0.4);
            k.cyl(m, c, r, h - cap * 0.4, h);
        }
        K::Mirror | K::WallArt => {
            let frame = 0.025_f64.min(w * 0.1).min(h * 0.1);
            k.bx(m, -hw, hw, -hd, hd - 0.004, 0.0, h);
            let face = if kind == K::Mirror { MIRROR } else { a };
            k.hidden(|k| {
                k.bx(
                    face,
                    -hw + frame,
                    hw - frame,
                    hd - 0.004,
                    hd,
                    frame,
                    h - frame,
                )
            });
        }
        K::CeilingLamp => {
            k.cyl(m, v2(0.0, 0.0), hw.min(hd) * 0.5, h - 0.02, h);
            k.frustum(
                GLOW,
                v2(0.0, 0.0),
                hw.min(hd),
                hw.min(hd) * 0.85,
                0.0,
                h - 0.02,
            );
        }
        K::Downlight => {
            // Trim ring flush with the ceiling and the glowing lens inside it.
            let r = hw.min(hd);
            k.cyl(m, v2(0.0, 0.0), r, h - 0.006, h);
            k.cyl(GLOW, v2(0.0, 0.0), r * 0.75, 0.0, h - 0.006);
        }
        K::PanelLight => {
            let f = (hw.min(hd) * 0.08).clamp(0.01, 0.03);
            k.bx(m, -hw, hw, -hd, hd, h - 0.008, h);
            k.bx(GLOW, -hw + f, hw - f, -hd + f, hd - f, 0.0, h - 0.008);
        }
        K::PendantLamp => {
            let r = hw.min(hd);
            k.cyl(m, v2(0.0, 0.0), 0.05_f64.min(r), h - 0.02, h);
            k.hidden(|k| k.cyl(DARK, v2(0.0, 0.0), 0.004, h * 0.3, h - 0.02));
            k.frustum(GLOW, v2(0.0, 0.0), r, r * 0.3, 0.0, h * 0.3);
        }
        K::WallLamp => {
            let r = globe_radius(size);
            k.bx(m, -hw, hw, -hd, -hd + 0.02, 0.0, h);
            k.hidden(|k| {
                k.beam(
                    m,
                    v3(0.0, -hd + 0.02, h * 0.5),
                    v3(0.0, hd - r, h * 0.5),
                    0.02,
                    0.02,
                )
            });
            k.ball(GLOW, v2(0.0, hd - r), h * 0.5, r);
        }
        K::CeilingFan => {
            let r = hw.min(hd);
            k.hidden(|k| k.cyl(METAL, v2(0.0, 0.0), 0.015, h * 0.55, h));
            k.cyl(m, v2(0.0, 0.0), 0.1_f64.min(r * 0.3), h * 0.35, h * 0.55);
            k.frustum(
                GLOW,
                v2(0.0, 0.0),
                0.06_f64.min(r * 0.2),
                0.09_f64.min(r * 0.28),
                0.0,
                h * 0.35,
            );
            for i in 0..5 {
                let t = i as f64 / 5.0 * std::f64::consts::TAU;
                let dir = v2(t.cos(), t.sin());
                let (r0, r1) = (0.1_f64.min(r * 0.3), r);
                k.obox(
                    a,
                    dir * ((r0 + r1) * 0.5 - 0.0),
                    dir,
                    (r1 - r0) * 0.5 - 0.06,
                    0.06_f64.min(r * 0.15),
                    h * 0.42,
                    h * 0.44,
                );
            }
        }
        K::AirConditioner => {
            k.bx(m, -hw, hw, -hd, hd - 0.005, 0.0, h);
            k.hidden(|k| {
                k.bx(
                    DARK,
                    -hw + 0.04,
                    hw - 0.04,
                    hd - 0.005,
                    hd,
                    0.03,
                    0.08_f64.min(h * 0.4),
                )
            });
        }
        K::Vase => {
            let r = hw.min(hd);
            k.frustum(m, v2(0.0, 0.0), r * 0.6, r, 0.0, h * 0.6);
            k.frustum(m, v2(0.0, 0.0), r, r * 0.45, h * 0.6, h);
        }
        K::OutdoorTable => {
            k.ecyl(m, v2(0.0, 0.0), hw, hd, h - 0.03, h);
            k.hidden(|k| {
                k.cyl(a, v2(0.0, 0.0), 0.035, 0.03, h - 0.03);
                k.ecyl(a, v2(0.0, 0.0), hw * 0.4, hd * 0.4, 0.0, 0.03);
            });
        }
        K::SunLounger => {
            let bed = (h * 0.4).min(0.32);
            let back_len = (d * 0.35).min(0.7);
            legs(&mut k, m, hw, hd, 0.03, 0.05, 0.0, bed - 0.05);
            k.bx(m, -hw, hw, -hd + back_len, hd, bed - 0.05, bed);
            k.bx(
                a,
                -hw + 0.03,
                hw - 0.03,
                -hd + back_len,
                hd - 0.03,
                bed,
                bed + 0.05,
            );
            // Inclined back rest rising towards the head end.
            let y0 = -hd + back_len;
            let rise = h - bed;
            let run = {
                let r = (back_len * back_len - rise * rise).max(0.0).sqrt();
                if r > back_len * 0.4 {
                    r
                } else {
                    back_len * 0.4
                }
            };
            k.quad_slab(
                a,
                [
                    v3(-hw + 0.03, y0, bed),
                    v3(hw - 0.03, y0, bed),
                    v3(hw - 0.03, y0 - run, h - 0.05),
                    v3(-hw + 0.03, y0 - run, h - 0.05),
                ],
                0.05,
            );
            k.hidden(|k| {
                k.beam(
                    m,
                    v3(-hw + 0.02, y0, bed - 0.03),
                    v3(-hw + 0.02, y0 - run, h - 0.06),
                    0.03,
                    0.03,
                );
                k.beam(
                    m,
                    v3(hw - 0.02, y0, bed - 0.03),
                    v3(hw - 0.02, y0 - run, h - 0.06),
                    0.03,
                    0.03,
                );
            });
        }
        K::Umbrella => {
            let r = hw.min(hd);
            let cone_h = (r * 0.3).min(h * 0.3);
            k.hidden(|k| {
                k.cyl(DARK, v2(0.0, 0.0), 0.25_f64.min(r * 0.3), 0.0, 0.08);
                k.cyl(a, v2(0.0, 0.0), 0.02, 0.0, h - 0.02);
            });
            k.frustum(m, v2(0.0, 0.0), r, 0.03, h - cone_h - 0.02, h - 0.02);
            k.cyl(a, v2(0.0, 0.0), 0.03, h - 0.02, h);
            for i in 0..8 {
                let t = i as f64 / 8.0 * std::f64::consts::TAU;
                k.line(vec![v2(0.0, 0.0), v2(t.cos() * r, t.sin() * r)]);
            }
        }
        K::GardenLight => {
            let r = hw.min(hd);
            k.cyl(m, v2(0.0, 0.0), r, 0.0, h - 0.15);
            k.hidden(|k| k.cyl(GLOW, v2(0.0, 0.0), r * 0.85, h - 0.15, h - 0.03));
            k.cyl(m, v2(0.0, 0.0), r, h - 0.03, h);
        }
        K::Imported => {
            // Only used when the asset's data is missing: an outline on the
            // plan and nothing in 3D.
            k.symbol.closed.push(rect(-hw, hw, -hd, hd));
        }
    }
    k
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bounds(kit: &Kit) -> (DVec3, DVec3) {
        let mut lo = DVec3::splat(f64::INFINITY);
        let mut hi = DVec3::splat(f64::NEG_INFINITY);
        for m in &kit.meshes {
            if let Some((a, b)) = m.bounds() {
                lo = lo.min(a);
                hi = hi.max(b);
            }
        }
        (lo, hi)
    }

    #[test]
    fn catalog_is_complete_and_unique() {
        let mut kinds: Vec<_> = CATALOG.iter().map(|s| s.kind).collect();
        kinds.sort();
        kinds.dedup();
        assert_eq!(kinds.len(), CATALOG.len(), "duplicate catalog entries");
        // Every category from the brief has items.
        for c in [
            C::Living,
            C::Bedroom,
            C::Kitchen,
            C::Bathroom,
            C::Lighting,
            C::Decor,
            C::Outdoor,
            C::Facade,
        ] {
            assert!(CATALOG.iter().any(|s| s.category == c), "{c:?} is empty");
        }
        // Lamps define where their light comes from.
        for s in CATALOG {
            if is_round(s.kind) {
                assert_eq!(s.size[0], s.size[1], "{:?} is round", s.kind);
            }
            assert_eq!(
                s.light.is_some(),
                light_emitter(s.kind, DVec3::from(s.size)).is_some(),
                "{:?}",
                s.kind
            );
        }
    }

    /// Every item fills its size box (within 1 mm) and never pokes out of it,
    /// at the default size and when resized.
    #[test]
    fn every_item_fits_its_size_at_any_size() {
        for s in CATALOG {
            let scales = if is_round(s.kind) {
                [
                    DVec3::ONE,
                    DVec3::new(1.5, 1.5, 1.2),
                    DVec3::new(0.7, 0.7, 0.9),
                ]
            } else {
                [
                    DVec3::ONE,
                    DVec3::new(1.5, 0.8, 1.2),
                    DVec3::new(0.7, 1.3, 0.9),
                ]
            };
            for scale in scales {
                let size = DVec3::from(s.size) * scale;
                let kit = build(s.kind, size);
                let (lo, hi) = bounds(&kit);
                // Mesh space is (x, height, y).
                let (lo, hi) = (DVec3::new(lo.x, lo.z, lo.y), DVec3::new(hi.x, hi.z, hi.y));
                let extent = DVec3::new(size.x * 0.5, size.y * 0.5, size.z + extra_height(s.kind));
                let tol = 1e-3;
                assert!(
                    lo.x >= -extent.x - tol && hi.x <= extent.x + tol,
                    "{:?} x {lo} {hi} size {size}",
                    s.kind
                );
                assert!(
                    lo.y >= -extent.y - tol && hi.y <= extent.y + tol,
                    "{:?} y {lo} {hi} size {size}",
                    s.kind
                );
                assert!(
                    lo.z >= -tol && hi.z <= extent.z + tol,
                    "{:?} z {lo} {hi} size {size}",
                    s.kind
                );
                // And it really uses the space it claims (round items fill the
                // inscribed circle, so allow some slack on the footprint).
                assert!(hi.x - lo.x >= size.x * 0.75, "{:?} too narrow", s.kind);
                assert!(hi.y - lo.y >= size.y * 0.75, "{:?} too shallow", s.kind);
                assert!(
                    hi.z >= size.z * 0.95,
                    "{:?} too low: {} of {}",
                    s.kind,
                    hi.z,
                    size.z
                );
            }
        }
    }

    /// The collision parts wrap the model: every vertex lies in some part,
    /// and no part pokes out of the size box.
    #[test]
    fn collision_parts_wrap_every_item() {
        for s in CATALOG {
            let size = DVec3::from(s.size);
            let kit = build(s.kind, size);
            assert!(!kit.parts.is_empty(), "{:?} has no parts", s.kind);
            let inside = |p: DVec3| {
                kit.parts.iter().any(|q| {
                    p.z >= q.z0 - 1e-3 && p.z <= q.z1 + 1e-3 && {
                        let n = q.hull.len();
                        (0..n).all(|i| {
                            (q.hull[(i + 1) % n] - q.hull[i]).perp_dot(p.truncate() - q.hull[i])
                                >= -1e-3 * (q.hull[(i + 1) % n] - q.hull[i]).length()
                        })
                    }
                })
            };
            for m in &kit.meshes {
                for v in m.positions.chunks(3) {
                    let p = DVec3::new(v[0] as f64, v[2] as f64, v[1] as f64);
                    assert!(inside(p), "{:?}: vertex {p} outside every part", s.kind);
                }
            }
            for q in &kit.parts {
                assert!(
                    q.z0 >= -1e-3 && q.z1 <= size.z + extra_height(s.kind) + 1e-3,
                    "{:?} part height",
                    s.kind
                );
                for p in &q.hull {
                    assert!(
                        p.x.abs() <= size.x * 0.5 + 1e-3 && p.y.abs() <= size.y * 0.5 + 1e-3,
                        "{:?} part outside footprint",
                        s.kind
                    );
                }
            }
        }
    }

    #[test]
    fn every_item_is_closed_and_has_a_plan_symbol() {
        for s in CATALOG {
            let kit = build(s.kind, DVec3::from(s.size));
            let vol: f64 = kit.meshes.iter().map(|m| m.volume()).sum();
            assert!(vol > 0.0, "{:?} volume {vol}", s.kind);
            assert!(
                !kit.symbol.closed.is_empty(),
                "{:?} has no plan symbol",
                s.kind
            );
            for poly in &kit.symbol.closed {
                for p in poly {
                    assert!(
                        p.x.abs() <= s.size[0] * 0.5 + 1e-3 && p.y.abs() <= s.size[1] * 0.5 + 1e-3,
                        "{:?} symbol outside footprint",
                        s.kind
                    );
                }
            }
        }
    }

    #[test]
    fn lamps_glow_and_their_light_is_inside_the_item() {
        for s in CATALOG.iter().filter(|s| s.light.is_some()) {
            let size = DVec3::from(s.size);
            let kit = build(s.kind, size);
            assert!(
                !kit.meshes[GLOW].is_empty(),
                "{:?} has no glowing part",
                s.kind
            );
            let e = light_emitter(s.kind, size).unwrap();
            assert!(
                e.x.abs() <= size.x * 0.5
                    && e.y.abs() <= size.y * 0.5
                    && e.z >= 0.0
                    && e.z <= size.z,
                "{:?}",
                s.kind
            );
        }
    }

    #[test]
    fn a_double_bed_has_two_pillows_and_a_single_one() {
        let pillows = |kind| {
            let k = build(kind, DVec3::from(spec(kind).size));
            // Pillows are accent boxes above the mattress: count accent solids
            // on the plan (mattress + pillows).
            k.symbol.closed.len()
        };
        assert_eq!(pillows(K::DoubleBed), pillows(K::SingleBed) + 1);
    }

    #[test]
    fn wider_sofa_gets_more_seat_cushions() {
        let cushions = |w: f64| build(K::Sofa, DVec3::new(w, 0.9, 0.85)).symbol.closed.len();
        assert!(cushions(3.0) > cushions(1.6));
    }

    #[test]
    fn fixed_slots_have_builtin_materials() {
        for slot in 0..SLOT_COUNT {
            assert_eq!(slot_material(slot).is_some(), slot >= METAL);
        }
    }
}
