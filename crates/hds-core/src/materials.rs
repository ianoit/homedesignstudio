//! Built-in offline material library.
use crate::model::{Material, MaterialCategory};

fn m(
    id: &str,
    name: &str,
    category: MaterialCategory,
    color: &str,
    roughness: f64,
    metalness: f64,
    opacity: f64,
) -> Material {
    Material {
        id: id.into(),
        name: name.into(),
        category,
        color: color.into(),
        roughness,
        metalness,
        opacity,
        texture: None,
        texture_scale: 1.0,
        texture_rotation: 0.0,
        texture_offset: [0.0, 0.0],
        double_sided: false,
    }
}

fn tex(mut m: Material, pattern: &str, scale: f64) -> Material {
    m.texture = Some(format!("procedural:{pattern}"));
    m.texture_scale = scale;
    m
}

/// Procedural patterns the renderer knows how to generate offline.
pub const PROCEDURAL_PATTERNS: &[&str] = &[
    "brick",
    "wood",
    "tiles",
    "marble",
    "stone",
    "concrete",
    "speckle",
    "roofTiles",
    "grass",
    "plaster",
    "water",
];

/// Default materials shipped with every new project.
pub fn builtin_materials() -> Vec<Material> {
    use MaterialCategory::*;
    vec![
        m(
            "paint-white",
            "White paint",
            Paint,
            "#f2f0eb",
            0.9,
            0.0,
            1.0,
        ),
        m(
            "paint-warm-grey",
            "Warm grey paint",
            Paint,
            "#c9c3b8",
            0.9,
            0.0,
            1.0,
        ),
        m("paint-sage", "Sage paint", Paint, "#a7b59e", 0.9, 0.0, 1.0),
        tex(
            m(
                "plaster-exterior",
                "Exterior plaster",
                Paint,
                "#e4ddd0",
                0.95,
                0.0,
                1.0,
            ),
            "plaster",
            1.5,
        ),
        tex(
            m(
                "ceramic-dark",
                "Dark ceramic tile",
                Ceramic,
                "#5d5a55",
                0.4,
                0.0,
                1.0,
            ),
            "tiles",
            0.6,
        ),
        tex(
            m(
                "plaster-white",
                "White plaster",
                Paint,
                "#f1efea",
                0.95,
                0.0,
                1.0,
            ),
            "plaster",
            1.5,
        ),
        tex(
            m(
                "plaster-cream",
                "Cream plaster",
                Paint,
                "#ecdfc2",
                0.95,
                0.0,
                1.0,
            ),
            "plaster",
            1.5,
        ),
        tex(
            m(
                "wood-cladding",
                "Wood cladding",
                Wood,
                "#9b6b43",
                0.75,
                0.0,
                1.0,
            ),
            "wood",
            0.8,
        ),
        m(
            "metal-white",
            "White metal",
            Metal,
            "#eeeeec",
            0.4,
            0.3,
            1.0,
        ),
        m(
            "roof-metal-grey",
            "Grey metal roofing",
            RoofTile,
            "#5b6066",
            0.45,
            0.5,
            1.0,
        ),
        tex(
            m(
                "roof-slate",
                "Slate roof tile",
                RoofTile,
                "#3d4148",
                0.7,
                0.0,
                1.0,
            ),
            "roofTiles",
            0.6,
        ),
        tex(
            m(
                "roof-terracotta",
                "Terracotta roof tile",
                RoofTile,
                "#c0673d",
                0.85,
                0.0,
                1.0,
            ),
            "roofTiles",
            0.9,
        ),
        tex(
            m(
                "concrete",
                "Exposed concrete",
                Concrete,
                "#9c9a96",
                0.95,
                0.0,
                1.0,
            ),
            "concrete",
            2.0,
        ),
        tex(
            m("brick-red", "Red brick", Brick, "#9a4a34", 0.95, 0.0, 1.0),
            "brick",
            0.8,
        ),
        tex(
            m(
                "stone-natural",
                "Natural stone",
                Stone,
                "#8c8273",
                0.9,
                0.0,
                1.0,
            ),
            "stone",
            1.2,
        ),
        tex(
            m("wood-oak", "Oak wood", Wood, "#b98a5a", 0.7, 0.0, 1.0),
            "wood",
            1.2,
        ),
        tex(
            m(
                "wood-walnut",
                "Walnut wood",
                Wood,
                "#6b4a33",
                0.65,
                0.0,
                1.0,
            ),
            "wood",
            1.2,
        ),
        tex(
            m(
                "ceramic-light",
                "Light ceramic tile",
                Ceramic,
                "#e6e2da",
                0.35,
                0.0,
                1.0,
            ),
            "tiles",
            1.2,
        ),
        tex(
            m(
                "marble-white",
                "White marble",
                Marble,
                "#ecebe7",
                0.25,
                0.0,
                1.0,
            ),
            "marble",
            1.2,
        ),
        tex(
            m(
                "granite-dark",
                "Dark granite",
                Granite,
                "#3f3f42",
                0.4,
                0.0,
                1.0,
            ),
            "speckle",
            0.6,
        ),
        m(
            "glass-clear",
            "Clear glass",
            Glass,
            "#cfe6f0",
            0.05,
            0.0,
            0.3,
        ),
        m(
            "metal-aluminium",
            "Aluminium",
            Metal,
            "#b8bcc0",
            0.35,
            0.9,
            1.0,
        ),
        m(
            "metal-black",
            "Black steel",
            Metal,
            "#2b2b2d",
            0.45,
            0.8,
            1.0,
        ),
        tex(
            m(
                "roof-clay",
                "Clay roof tile",
                RoofTile,
                "#a5532f",
                0.85,
                0.0,
                1.0,
            ),
            "roofTiles",
            0.9,
        ),
        tex(
            m("grass", "Grass", Grass, "#6f9a4a", 1.0, 0.0, 1.0),
            "grass",
            1.0,
        ),
        // Furniture and fixtures.
        m(
            "fabric-grey",
            "Grey fabric",
            Fabric,
            "#8d8f91",
            1.0,
            0.0,
            1.0,
        ),
        m(
            "fabric-beige",
            "Beige fabric",
            Fabric,
            "#cdbfa6",
            1.0,
            0.0,
            1.0,
        ),
        m(
            "fabric-blue",
            "Blue fabric",
            Fabric,
            "#4f6d8f",
            1.0,
            0.0,
            1.0,
        ),
        m(
            "fabric-white",
            "White linen",
            Fabric,
            "#f1eee8",
            1.0,
            0.0,
            1.0,
        ),
        m(
            "leather-brown",
            "Brown leather",
            Fabric,
            "#6e4529",
            0.55,
            0.0,
            1.0,
        ),
        m(
            "laminate-white",
            "White laminate",
            Paint,
            "#f4f3ef",
            0.5,
            0.0,
            1.0,
        ),
        m(
            "ceramic-white",
            "White sanitary ceramic",
            Ceramic,
            "#f7f7f5",
            0.15,
            0.0,
            1.0,
        ),
        m("metal-chrome", "Chrome", Metal, "#d9dcdf", 0.15, 1.0, 1.0),
        m(
            "plastic-black",
            "Black plastic",
            Paint,
            "#1e1f21",
            0.35,
            0.0,
            1.0,
        ),
        m("mirror", "Mirror", Glass, "#dfe6ea", 0.02, 1.0, 1.0),
        m("foliage", "Foliage", Grass, "#4b7a3a", 0.9, 0.0, 1.0),
        m("soil", "Soil", Soil, "#4a3a2c", 1.0, 0.0, 1.0),
        tex(
            m("water", "Pool water", Water, "#4fa3b8", 0.05, 0.0, 0.85),
            "water",
            2.0,
        ),
        m("lamp-shade", "Lamp shade", Fabric, "#f3ead8", 0.9, 0.0, 1.0),
    ]
}

pub const DEFAULT_WALL_MATERIAL: &str = "paint-white";
pub const DEFAULT_EXTERIOR_MATERIAL: &str = "plaster-exterior";
pub const DEFAULT_FLOOR_MATERIAL: &str = "wood-oak";
pub const DEFAULT_WET_FLOOR_MATERIAL: &str = "ceramic-light";
pub const DEFAULT_CEILING_MATERIAL: &str = "paint-white";
pub const DEFAULT_DOOR_MATERIAL: &str = "wood-walnut";
pub const DEFAULT_FRAME_MATERIAL: &str = "metal-aluminium";
pub const DEFAULT_GLASS_MATERIAL: &str = "glass-clear";
pub const DEFAULT_SLAB_MATERIAL: &str = "concrete";
