//! Facade style presets: coordinated exterior, frame, door and roof choices.
use hds_geometry::roof::RoofShape;

use crate::model::FacadeStyle;

pub struct StyleSpec {
    pub label: &'static str,
    pub exterior: &'static str,
    pub frame: &'static str,
    pub door: &'static str,
    pub roof_material: &'static str,
    pub roof_shape: RoofShape,
    pub pitch: f64,
    pub overhang: f64,
}

pub fn spec(style: FacadeStyle) -> StyleSpec {
    use FacadeStyle::*;
    use RoofShape::*;
    let s = |label, exterior, frame, door, roof_material, roof_shape, pitch, overhang| StyleSpec {
        label,
        exterior,
        frame,
        door,
        roof_material,
        roof_shape,
        pitch,
        overhang,
    };
    match style {
        ModernMinimalist => s(
            "Modern minimalist",
            "plaster-white",
            "metal-black",
            "wood-walnut",
            "concrete",
            Flat,
            0.0,
            0.3,
        ),
        TropicalModern => s(
            "Tropical modern",
            "plaster-white",
            "metal-black",
            "wood-oak",
            "roof-slate",
            Hip,
            30.0,
            1.0,
        ),
        Scandinavian => s(
            "Scandinavian",
            "plaster-white",
            "metal-black",
            "wood-oak",
            "roof-metal-grey",
            Gable,
            40.0,
            0.3,
        ),
        Industrial => s(
            "Industrial",
            "brick-red",
            "metal-black",
            "metal-black",
            "roof-metal-grey",
            Shed,
            10.0,
            0.4,
        ),
        Contemporary => s(
            "Contemporary",
            "plaster-exterior",
            "metal-aluminium",
            "wood-walnut",
            "roof-metal-grey",
            Shed,
            8.0,
            0.6,
        ),
        Classic => s(
            "Classic",
            "plaster-cream",
            "metal-white",
            "wood-walnut",
            "roof-clay",
            Hip,
            30.0,
            0.5,
        ),
        Mediterranean => s(
            "Mediterranean",
            "plaster-white",
            "wood-walnut",
            "wood-walnut",
            "roof-terracotta",
            Hip,
            22.0,
            0.4,
        ),
        TraditionalIndonesian => s(
            "Traditional Indonesian",
            "wood-cladding",
            "wood-walnut",
            "wood-walnut",
            "roof-clay",
            Gable,
            40.0,
            1.0,
        ),
        JapaneseMinimalist => s(
            "Japanese minimalist",
            "plaster-white",
            "wood-oak",
            "wood-oak",
            "roof-slate",
            Gable,
            25.0,
            0.8,
        ),
    }
}

pub const ALL: [FacadeStyle; 9] = [
    FacadeStyle::ModernMinimalist,
    FacadeStyle::TropicalModern,
    FacadeStyle::Scandinavian,
    FacadeStyle::Industrial,
    FacadeStyle::Contemporary,
    FacadeStyle::Classic,
    FacadeStyle::Mediterranean,
    FacadeStyle::TraditionalIndonesian,
    FacadeStyle::JapaneseMinimalist,
];
