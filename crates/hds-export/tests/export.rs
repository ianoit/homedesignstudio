//! End-to-end exports of a small two-storey house: plans (PDF, SVG, DXF),
//! reports, presentation, and 3D models read back with the app's own
//! importers.
use std::sync::Arc;

use glam::DVec2;
use hds_building::{Engine, Snapshot};
use hds_core::commands::Command;
use hds_core::{AnnotationKind, Document, FurnitureKind, OpeningKind, RoofShape, WallKind};
use hds_export::drawing::{Layer, Shape};
use hds_export::*;

fn house() -> Engine {
    let doc = Document::new("Rumah Contoh");
    let g = doc.levels[0].id;
    let mut e = Engine::new(doc, None);
    let v = DVec2::new;
    e.execute(Command::AddWalls {
        level: g,
        points: vec![v(0.0, 0.0), v(10.0, 0.0), v(10.0, 8.0), v(0.0, 8.0)],
        closed: true,
        kind: WallKind::Exterior,
        thickness: None,
    })
    .unwrap();
    e.execute(Command::AddWalls {
        level: g,
        points: vec![v(6.0, 0.0), v(6.0, 8.0)],
        closed: false,
        kind: WallKind::Interior,
        thickness: None,
    })
    .unwrap();
    let find = |e: &Engine, f: &dyn Fn(&hds_core::Wall) -> bool| {
        e.document().walls.values().find(|w| f(w)).unwrap().id
    };
    let front = find(&e, &|w| w.start.y > 7.9 && w.end.y > 7.9);
    let inner = find(&e, &|w| w.kind == WallKind::Interior);
    e.execute(Command::AddOpening {
        wall: front,
        kind: OpeningKind::Window,
        offset: 2.0,
        width: None,
        height: None,
        sill: None,
    })
    .unwrap();
    e.execute(Command::AddOpening {
        wall: front,
        kind: OpeningKind::Door,
        offset: 8.0,
        width: None,
        height: None,
        sill: None,
    })
    .unwrap();
    e.execute(Command::AddOpening {
        wall: inner,
        kind: OpeningKind::Door,
        offset: 4.0,
        width: None,
        height: None,
        sill: None,
    })
    .unwrap();
    e.execute(Command::AddFurniture {
        level: g,
        kind: FurnitureKind::Sofa,
        position: v(3.0, 0.6),
        rotation: 0.0,
    })
    .unwrap();
    e.execute(Command::AddAnnotation {
        level: g,
        kind: AnnotationKind::Text {
            position: v(3.0, 4.0),
            text: "Ruang keluarga".into(),
            size: 0.3,
        },
    })
    .unwrap();
    e.execute(Command::AddLevel {
        name: None,
        copy_from: Some(g),
    })
    .unwrap();
    let top = e.document().levels[1].id;
    e.execute(Command::AutoRoof {
        level: top,
        shape: RoofShape::Hip,
    })
    .unwrap();
    e
}

fn snap(e: &Engine) -> Snapshot {
    e.snapshot()
}

fn all_levels(s: &Snapshot) -> Vec<hds_core::LevelId> {
    s.document.levels.iter().map(|l| l.id).collect()
}

#[test]
fn plan_drawing_has_clean_walls_symbols_and_labels() {
    let e = house();
    let s = snap(&e);
    let g = s.document.levels[0].id;
    let d = plan::plan_drawing(&s, g, &PlanOptions::default(), 10.0);
    // Wall outline rings: outer ring + the two rooms' inner faces, cut by
    // three doorways and the window into separate runs.
    let wall_lines: Vec<&Vec<DVec2>> = d
        .items
        .iter()
        .filter(|i| i.layer == Layer::Walls)
        .filter_map(|i| match &i.shape {
            Shape::Line { pts, .. } => Some(pts),
            _ => None,
        })
        .collect();
    assert!(!wall_lines.is_empty());
    // No outline segment runs inside a wall (along a centreline).
    for l in &wall_lines {
        for w in l.windows(2) {
            // A run *along* a centreline has both ends on it (jambs cross it).
            let along_x =
                w.iter().all(|p| p.y.abs() < 1e-6) && w.iter().any(|p| p.x > 0.3 && p.x < 9.7);
            let along_y = w.iter().all(|p| (p.x - 6.0).abs() < 1e-6)
                && w.iter().any(|p| p.y > 0.3 && p.y < 7.7);
            assert!(!along_x && !along_y, "outline along a centreline: {w:?}");
        }
    }
    let arcs = d
        .items
        .iter()
        .filter(|i| matches!(i.shape, Shape::Arc { .. }))
        .count();
    assert_eq!(arcs, 2, "one swing per door");
    let texts: Vec<String> = d
        .items
        .iter()
        .filter_map(|i| match &i.shape {
            Shape::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect();
    assert!(texts.iter().any(|t| t.ends_with(" m²")), "{texts:?}");
    assert!(texts.iter().any(|t| t == "Ruang keluarga"));
    assert!(
        texts.iter().any(|t| t == "10 m" || t.starts_with("10.")),
        "overall width: {texts:?}"
    );
    // Black and white leaves rooms unfilled.
    let bw = plan::plan_drawing(
        &s,
        g,
        &PlanOptions {
            colour: false,
            ..Default::default()
        },
        10.0,
    );
    assert!(!bw.items.iter().any(|i| i.layer == Layer::Rooms));
}

#[test]
fn plans_export_as_pdf_svg_and_dxf() {
    let e = house();
    let s = snap(&e);
    let o = PlanExportOptions {
        levels: all_levels(&s),
        format: DrawingFormat::Pdf,
        plan: PlanOptions::default(),
        sheet: SheetOptions::default(),
    };
    let r = export_plans(&s, &o, "23 Dec 2026", "Rumah").unwrap();
    assert_eq!(r.files.len(), 1);
    let pdf = String::from_utf8_lossy(&r.files[0].bytes).to_string();
    assert!(pdf.contains("/Count 2"), "one page per floor");
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);

    let svg = export_plans(
        &s,
        &PlanExportOptions {
            format: DrawingFormat::Svg,
            ..o.clone()
        },
        "",
        "Rumah",
    )
    .unwrap();
    let names: Vec<&str> = svg.files.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(
        names,
        ["Rumah - Ground floor.svg", "Rumah - First floor.svg"]
    );
    let text = String::from_utf8(svg.files[0].bytes.clone()).unwrap();
    assert!(text.contains("2 / 2") || text.contains("1 / 2"));
    assert!(text.contains("Conceptual design only"));

    let dxf = export_plans(
        &s,
        &PlanExportOptions {
            format: DrawingFormat::Dxf,
            ..o.clone()
        },
        "",
        "Rumah",
    )
    .unwrap();
    let t = String::from_utf8_lossy(&dxf.files[0].bytes).to_string();
    assert!(t.contains("GROUND_FLOOR-A-WALL") && t.contains("FIRST_FLOOR-A-WALL"));
    assert_eq!(dxf.warnings.len(), 1);

    // A fixed scale that is far too large warns instead of failing.
    let big = PlanExportOptions {
        sheet: SheetOptions {
            paper: Paper::A4,
            scale: 20,
            ..Default::default()
        },
        ..o.clone()
    };
    let r = export_plans(&s, &big, "", "Rumah").unwrap();
    assert_eq!(r.warnings.len(), 2, "{:?}", r.warnings);

    assert!(export_plans(
        &s,
        &PlanExportOptions {
            levels: vec![],
            ..o
        },
        "",
        "x"
    )
    .is_err());
}

#[test]
fn report_counts_and_areas() {
    let e = house();
    let s = snap(&e);
    let r = report(&s);
    assert_eq!(r.totals.levels, 2);
    assert_eq!(r.totals.rooms, 4);
    assert_eq!(r.totals.windows, 2);
    assert_eq!(r.totals.doors, 4);
    let q = |item: &str| {
        r.quantities
            .iter()
            .find(|x| x.item == item)
            .map(|x| x.quantity)
            .unwrap_or(-1.0)
    };
    assert!((q("Exterior walls, length") - 72.0).abs() < 1e-6);
    assert!((q("Interior walls, length") - 16.0).abs() < 1e-6);
    // Floor finishes add up to the net area.
    let floors: f64 = r
        .materials
        .iter()
        .filter(|m| m.used_for == "Floor")
        .map(|m| m.area)
        .sum();
    assert!((floors - r.totals.net_area).abs() < 1e-6);
    // A hip roof's sloped covering is larger than the eave footprint but not absurdly so.
    let roof: f64 = r
        .materials
        .iter()
        .filter(|m| m.used_for == "Roof covering")
        .map(|m| m.area)
        .sum();
    let eave = &s.roofs[0].eave;
    let footprint = hds_geometry::polygon::area(eave);
    assert!(
        roof > footprint && roof < footprint * 1.6,
        "{roof} vs {footprint}"
    );
    let csv = report::report_csv(&r, ReportTable::Rooms);
    assert!(csv.starts_with('\u{feff}'));
    assert_eq!(csv.lines().count(), 1 + 4);
    let pdf = report_pdf(&s, &SheetOptions::default(), "today");
    assert!(pdf.starts_with(b"%PDF"));
}

fn picture(title: &str) -> Picture {
    let jpeg = include_bytes!("data/four-by-two.jpg").to_vec();
    Picture {
        title: title.into(),
        jpeg: Arc::new(jpeg),
        width: 4,
        height: 2,
    }
}

#[test]
fn presentation_set_has_cover_plans_elevations_views_and_schedule() {
    let e = house();
    let s = snap(&e);
    let frame = |side: &str| ElevationFrame {
        side: side.into(),
        u0: -0.5,
        u1: 10.5,
        v0: -0.2,
        v1: 8.5,
    };
    let elevations: Vec<_> = ["front", "back", "left", "right"]
        .iter()
        .map(|f| (frame(f), picture(f)))
        .collect();
    let pics = vec![
        picture("Street view"),
        picture("Garden"),
        picture("Living room"),
    ];
    let (pdf, warnings) = presentation_pdf(
        &s,
        &pics,
        &elevations,
        &PresentationOptions::default(),
        "23 Dec 2026",
    );
    assert!(warnings.is_empty(), "{warnings:?}");
    let t = String::from_utf8_lossy(&pdf).to_string();
    // Cover + 2 plans + 2 elevation sheets + 1 sheet of two views + schedule.
    assert!(
        t.contains("/Count 7"),
        "{}",
        t.matches("/Type /Page").count()
    );
    // The same picture bytes are separate objects (one per picture), never re-encoded.
    assert!(t.contains("/DCTDecode"));
    let el = elevations_pdf(&s, &elevations, &SheetOptions::default(), "").unwrap();
    assert!(String::from_utf8_lossy(&el).contains("/Count 2"));
}

fn write_all(dir: &std::path::Path, files: &[ExportFile]) -> std::path::PathBuf {
    for f in files {
        std::fs::write(dir.join(&f.name), &f.bytes).unwrap();
    }
    dir.join(&files[0].name)
}

#[test]
fn models_round_trip_through_the_importers() {
    let mut e = house();
    let s = snap(&e);
    let scene = e.full_scene();
    let assets = e.assets().clone();
    let dir = std::env::temp_dir().join(format!("hds-export-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    // A procedural texture for one material in use, as the UI would send it.
    let mut patterns = PatternImages::new();
    let wall_mat = &s.document.materials[&s.document.settings.default_exterior_material];
    let png = {
        let mut out = Vec::new();
        let mut enc = png::Encoder::new(&mut out, 2, 2);
        enc.set_color(png::ColorType::Rgb);
        enc.write_header()
            .unwrap()
            .write_image_data(&[200, 100, 50, 10, 20, 30, 40, 50, 60, 70, 80, 90])
            .unwrap();
        out
    };
    if let Some(p) = wall_mat
        .texture
        .as_deref()
        .and_then(|t| t.strip_prefix("procedural:"))
    {
        patterns.insert(format!("{p}|{}", wall_mat.color), png.clone());
    }
    let opts = ModelOptions::default();
    let glb = export_model(
        &scene.upserts,
        &s.document,
        &assets,
        &patterns,
        &opts,
        "house",
    );
    assert!(glb.triangles > 500);
    let path = write_all(&dir, &glb.files);
    let back = hds_assets::import_file(&path, &Default::default()).unwrap();
    let tris: usize = back
        .model
        .parts
        .iter()
        .map(|p| p.mesh.indices.len() / 3)
        .sum();
    assert_eq!(tris, glb.triangles);
    // Width of the house including the roof overhang, height of two floors plus roof.
    assert!(
        back.model.size[0] > 10.0 && back.model.size[0] < 12.5,
        "{:?}",
        back.model.size
    );
    assert!(
        back.model.size[2] > 5.5 && back.model.size[2] < 12.0,
        "{:?}",
        back.model.size
    );
    if !patterns.is_empty() {
        assert!(
            !back.model.textures.is_empty(),
            "the pattern image is embedded"
        );
    }

    let gltf = export_model(
        &scene.upserts,
        &s.document,
        &assets,
        &patterns,
        &ModelOptions {
            format: ModelFormat::Gltf,
            ..opts.clone()
        },
        "house",
    );
    assert!(gltf.files.iter().any(|f| f.name == "house.bin"));
    let back = hds_assets::import_file(&write_all(&dir, &gltf.files), &Default::default()).unwrap();
    assert_eq!(
        back.model
            .parts
            .iter()
            .map(|p| p.mesh.indices.len() / 3)
            .sum::<usize>(),
        gltf.triangles
    );

    let obj = export_model(
        &scene.upserts,
        &s.document,
        &assets,
        &patterns,
        &ModelOptions {
            format: ModelFormat::Obj,
            ..opts.clone()
        },
        "house",
    );
    let back = hds_assets::import_file(&write_all(&dir, &obj.files), &Default::default()).unwrap();
    assert_eq!(
        back.model
            .parts
            .iter()
            .map(|p| p.mesh.indices.len() / 3)
            .sum::<usize>(),
        obj.triangles
    );

    // STL at 1:100 in millimetres: the 10 m house is about 10 cm long.
    let stl = export_model(
        &scene.upserts,
        &s.document,
        &assets,
        &patterns,
        &ModelOptions {
            format: ModelFormat::Stl,
            stl_scale: 100,
            ..opts.clone()
        },
        "house",
    );
    let back = hds_assets::import_file(&write_all(&dir, &stl.files), &Default::default()).unwrap();
    assert!(
        back.model.size[0] > 0.10 && back.model.size[0] < 0.125,
        "{:?}",
        back.model.size
    );

    // Leaving out the roof and furniture drops their triangles.
    let bare = export_model(
        &scene.upserts,
        &s.document,
        &assets,
        &patterns,
        &ModelOptions {
            roofs: false,
            furniture: false,
            ..opts
        },
        "bare",
    );
    assert!(bare.triangles < glb.triangles);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_users_picture_travels_with_the_project_and_the_model() {
    let mut e = house();
    let jpeg = include_bytes!("data/four-by-two.jpg").to_vec();
    let (id, model, cmd) = hds_building::assets::image_material(
        "batik_biru.jpg",
        jpeg.clone(),
        hds_core::MaterialCategory::Ceramic,
        1.5,
    )
    .unwrap();
    e.insert_asset(id.clone(), Arc::new(model));
    e.execute(cmd).unwrap();
    let mat = e
        .document()
        .materials
        .values()
        .find(|m| m.name == "batik biru")
        .unwrap()
        .id
        .clone();
    let wall = *e.document().walls.keys().next().unwrap();
    e.execute(Command::UpdateWall {
        id: wall,
        patch: hds_core::commands::WallPatch {
            material: Some(mat.clone()),
            exterior_material: Some(mat),
            ..Default::default()
        },
    })
    .unwrap();
    // Save, open, export.
    let path = std::env::temp_dir().join(format!("hds-texture-{}.hds", std::process::id()));
    hds_project::save(e.document(), e.assets(), &path, "test").unwrap();
    let l = hds_project::load(&path).unwrap();
    let _ = std::fs::remove_file(&path);
    assert!(l.warnings.is_empty(), "{:?}", l.warnings);
    assert_eq!(l.assets[&id].textures[0].bytes, jpeg);
    let mut e = Engine::with_assets(l.doc, None, l.assets);
    let scene = e.full_scene();
    let x = export_model(
        &scene.upserts,
        e.document(),
        e.assets(),
        &PatternImages::new(),
        &ModelOptions {
            format: ModelFormat::Gltf,
            ..Default::default()
        },
        "h",
    );
    assert!(x.files.iter().any(|f| f.bytes == jpeg), "picture exported");
    assert!(hds_building::assets::image_material(
        "x.txt",
        b"nope".to_vec(),
        hds_core::MaterialCategory::Paint,
        1.0
    )
    .is_err());
}
