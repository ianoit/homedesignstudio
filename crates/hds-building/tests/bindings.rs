//! TypeScript bindings for the IPC protocol, generated from the Rust types.
//!
//! The committed file `apps/desktop/src/types/generated.ts` must match the
//! Rust definitions; this test fails when it is stale. Regenerate with:
//! `HDS_UPDATE_BINDINGS=1 cargo test -p hds-building --test bindings`
use ts_rs::TS;

macro_rules! decls {
    ($($t:ty),* $(,)?) => {
        vec![$(format!("export {}", <$t as TS>::decl())),*]
    };
}

fn generate() -> String {
    use hds_building::*;
    use hds_core::commands::*;
    use hds_core::*;
    let items = decls![
        // Identifiers
        LevelId,
        WallId,
        OpeningId,
        RoomTagId,
        ColumnId,
        AnnotationId,
        StairId,
        RoofId,
        BalconyId,
        FurnitureId,
        FenceId,
        StructureId,
        ViewId,
        // Document
        Document,
        ProjectMeta,
        LengthUnit,
        Settings,
        Level,
        WallKind,
        Wall,
        OpeningKind,
        Opening,
        RoomKind,
        RoomTag,
        ColumnShape,
        Column,
        StairShape,
        TurnSide,
        Stair,
        RoofShape,
        Roof,
        BalconyKind,
        Balcony,
        FacadeStyle,
        AnnotationKind,
        Annotation,
        MaterialCategory,
        Material,
        FurnitureKind,
        FurnitureCategory,
        Mount,
        FurnitureLight,
        Furniture,
        FenceStyle,
        Fence,
        StructureKind,
        Structure,
        ProjectAsset,
        RenderPreset,
        RenderSettings,
        SavedView,
        hds_geometry::furniture::LightDefaults,
        hds_geometry::furniture::CatalogItem,
        // Commands
        Command,
        WallPatch,
        OpeningPatch,
        LevelPatch,
        SettingsPatch,
        ColumnPatch,
        StairPatch,
        RoofPatch,
        BalconyPatch,
        FurniturePatch,
        FencePatch,
        StructurePatch,
        ElementSet,
        RenderPatch,
        ViewPatch,
        WallAnchor,
        // Derived state and scene
        Snapshot,
        Update,
        Room,
        hds_floorplan::DetectedRoom,
        StairInfo,
        stairs::Step,
        RoofInfo,
        PlanItemKind,
        PlanItem,
        LightInfo,
        LightKind,
        SunInfo,
        ElementKind,
        SceneElement,
        ScenePatch,
        hds_geometry::mesh::Mesh,
        // Project files
        hds_project::RecoveryInfo,
        hds_project::RecentEntry,
        // Asset library
        hds_assets::Units,
        hds_assets::ImportInfo,
        hds_assets::ConverterInfo,
        hds_assets::library::License,
        hds_assets::library::AssetEntry,
        hds_assets::library::ImportMeta,
        hds_assets::library::AssetPatch,
        hds_assets::library::ImportOutcome,
        // Export
        hds_export::PlanOptions,
        hds_export::Paper,
        hds_export::SheetOptions,
        hds_export::DrawingFormat,
        hds_export::PlanExportOptions,
        hds_export::ModelFormat,
        hds_export::ModelOptions,
        hds_export::ReportTable,
        hds_export::Report,
        hds_export::report::LevelRow,
        hds_export::report::RoomRow,
        hds_export::report::QuantityRow,
        hds_export::report::MaterialRow,
        hds_export::report::Totals,
        hds_export::ElevationFrame,
        hds_export::PresentationOptions,
        // Claude design agent
        hds_agent::AgentEvent,
        hds_agent::End,
        hds_agent::ModelChoice,
        hds_agent::PictureView,
        hds_agent::PictureRequest,
    ];
    let mut out = String::from(
        "// Generated from the Rust protocol types by crates/hds-building/tests/bindings.rs.\n\
         // Do not edit. Regenerate: HDS_UPDATE_BINDINGS=1 cargo test -p hds-building --test bindings\n\
         /* eslint-disable */\n\n",
    );
    for d in items {
        out.push_str(&d);
        out.push_str("\n\n");
    }
    out
}

#[test]
fn typescript_bindings_are_up_to_date() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../apps/desktop/src/types/generated.ts");
    let fresh = generate();
    if std::env::var_os("HDS_UPDATE_BINDINGS").is_some() {
        std::fs::write(&path, &fresh).unwrap();
        return;
    }
    let current = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        current == fresh,
        "{} is out of date with the Rust types. Run: HDS_UPDATE_BINDINGS=1 cargo test -p hds-building --test bindings",
        path.display()
    );
}

fn catalog_ts() -> String {
    let items = hds_building::furnishing::catalog();
    // One item per line keeps diffs readable.
    let lines: Vec<String> = items
        .iter()
        .map(|i| format!("  {}", serde_json::to_string(i).unwrap()))
        .collect();
    let json = format!("[\n{}\n]", lines.join(",\n"));
    format!(
        "// Generated from hds_geometry::furniture::CATALOG by crates/hds-building/tests/bindings.rs.\n\
         // Do not edit. Regenerate: HDS_UPDATE_BINDINGS=1 cargo test -p hds-building --test bindings\n\
         import type {{ CatalogItem }} from './generated';\n\n\
         export const FURNITURE_CATALOG: CatalogItem[] = {json};\n"
    )
}

#[test]
fn furniture_catalog_is_up_to_date() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../apps/desktop/src/types/catalog.generated.ts");
    let fresh = catalog_ts();
    if std::env::var_os("HDS_UPDATE_BINDINGS").is_some() {
        std::fs::write(&path, &fresh).unwrap();
        return;
    }
    let current = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        current == fresh,
        "{} is out of date. Run: HDS_UPDATE_BINDINGS=1 cargo test -p hds-building --test bindings",
        path.display()
    );
}
