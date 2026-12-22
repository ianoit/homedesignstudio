//! Built-in offline material library.
use crate::model::{Material, MaterialCategory};

fn m(id: &str, name: &str, category: MaterialCategory, color: &str, roughness: f64, metalness: f64, opacity: f64) -> Material {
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
    }
}

/// Default materials shipped with every new project.
pub fn builtin_materials() -> Vec<Material> {
    use MaterialCategory::*;
    vec![
        m("paint-white", "White paint", Paint, "#f2f0eb", 0.9, 0.0, 1.0),
        m("paint-warm-grey", "Warm grey paint", Paint, "#c9c3b8", 0.9, 0.0, 1.0),
        m("paint-sage", "Sage paint", Paint, "#a7b59e", 0.9, 0.0, 1.0),
        m("concrete", "Exposed concrete", Concrete, "#9c9a96", 0.95, 0.0, 1.0),
        m("brick-red", "Red brick", Brick, "#9a4a34", 0.95, 0.0, 1.0),
        m("stone-natural", "Natural stone", Stone, "#8c8273", 0.9, 0.0, 1.0),
        m("wood-oak", "Oak wood", Wood, "#b98a5a", 0.7, 0.0, 1.0),
        m("wood-walnut", "Walnut wood", Wood, "#6b4a33", 0.65, 0.0, 1.0),
        m("ceramic-light", "Light ceramic tile", Ceramic, "#e6e2da", 0.35, 0.0, 1.0),
        m("marble-white", "White marble", Marble, "#ecebe7", 0.25, 0.0, 1.0),
        m("granite-dark", "Dark granite", Granite, "#3f3f42", 0.4, 0.0, 1.0),
        m("glass-clear", "Clear glass", Glass, "#cfe6f0", 0.05, 0.0, 0.3),
        m("metal-aluminium", "Aluminium", Metal, "#b8bcc0", 0.35, 0.9, 1.0),
        m("metal-black", "Black steel", Metal, "#2b2b2d", 0.45, 0.8, 1.0),
        m("roof-clay", "Clay roof tile", RoofTile, "#a5532f", 0.85, 0.0, 1.0),
        m("grass", "Grass", Grass, "#6f9a4a", 1.0, 0.0, 1.0),
    ]
}

pub const DEFAULT_WALL_MATERIAL: &str = "paint-white";
pub const DEFAULT_FLOOR_MATERIAL: &str = "wood-oak";
pub const DEFAULT_WET_FLOOR_MATERIAL: &str = "ceramic-light";
pub const DEFAULT_CEILING_MATERIAL: &str = "paint-white";
pub const DEFAULT_DOOR_MATERIAL: &str = "wood-walnut";
pub const DEFAULT_FRAME_MATERIAL: &str = "metal-aluminium";
pub const DEFAULT_GLASS_MATERIAL: &str = "glass-clear";
pub const DEFAULT_SLAB_MATERIAL: &str = "concrete";
