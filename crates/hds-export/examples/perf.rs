//! Performance report on a large project: `floors` storeys of an `n × n`
//! grid of 4 × 4 m rooms with doors, windows, furniture and roofs.
//!
//! `cargo run --release -p hds-export --example perf -- [n] [floors]`
use std::time::Instant;

use glam::DVec2;
use hds_building::Engine;
use hds_core::commands::Command;
use hds_core::{Document, FurnitureKind, OpeningKind, RoofShape, WallKind};
use hds_export::*;

fn time<T>(label: &str, f: impl FnOnce() -> T) -> T {
    let t = Instant::now();
    let r = f();
    println!("{label:<44} {:>9.1} ms", t.elapsed().as_secs_f64() * 1000.0);
    r
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n: usize = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(8);
    let floors: usize = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(3);
    let size = 4.0;
    let v = DVec2::new;
    let doc = Document::new("Performance house");
    let mut e = Engine::new(doc, None);
    time("build model (walls, openings, furniture)", || {
        let g = e.document().levels[0].id;
        // Every room side is its own wall segment (corners are shared nodes).
        for i in 0..=n {
            for j in 0..n {
                let c = i as f64 * size;
                let (s0, s1) = (j as f64 * size, (j + 1) as f64 * size);
                let kind = if i == 0 || i == n {
                    WallKind::Exterior
                } else {
                    WallKind::Interior
                };
                for pts in [vec![v(c, s0), v(c, s1)], vec![v(s0, c), v(s1, c)]] {
                    e.execute(Command::AddWalls {
                        level: g,
                        points: pts,
                        closed: false,
                        kind,
                        thickness: None,
                    })
                    .unwrap();
                }
            }
        }
        // A door in the middle of every interior wall piece, windows outside.
        let walls: Vec<_> = e
            .document()
            .walls
            .values()
            .map(|w| (w.id, w.kind, w.length()))
            .collect();
        for (id, kind, len) in walls {
            let k = if kind == WallKind::Exterior {
                OpeningKind::Window
            } else {
                OpeningKind::Door
            };
            if len > 2.0 {
                e.execute(Command::AddOpening {
                    wall: id,
                    kind: k,
                    offset: len / 2.0,
                    width: None,
                    height: None,
                    sill: None,
                })
                .unwrap();
            }
        }
        for i in 0..n {
            for j in 0..n {
                let c = v(i as f64 * size + 2.0, j as f64 * size + 2.0);
                for (k, d) in [
                    (FurnitureKind::DoubleBed, v(0.0, -0.6)),
                    (FurnitureKind::CeilingLamp, v(0.5, 0.5)),
                    (FurnitureKind::Chair, v(-1.2, 1.2)),
                ] {
                    e.execute(Command::AddFurniture {
                        level: g,
                        kind: k,
                        position: c + d,
                        rotation: 0.0,
                    })
                    .unwrap();
                }
            }
        }
        for _ in 1..floors {
            let top = e.document().levels.last().unwrap().id;
            e.execute(Command::AddLevel {
                name: None,
                copy_from: Some(top),
            })
            .unwrap();
        }
        let top = e.document().levels.last().unwrap().id;
        e.execute(Command::AutoRoof {
            level: top,
            shape: RoofShape::Hip,
        })
        .unwrap();
    });
    let d = e.document();
    println!(
        "model: {} floors, {} walls, {} openings, {} furniture, {} rooms",
        d.levels.len(),
        d.walls.len(),
        d.openings.len(),
        d.furniture.len(),
        e.rooms().count()
    );
    let g = e.document().levels[0].id;
    let mid = (n / 2) as f64 * size;
    time("move one corner (incremental update)", || {
        e.execute(Command::MoveNode {
            level: g,
            from: v(mid, mid),
            to: v(mid + 0.3, mid),
        })
        .unwrap()
    });
    time("undo", || e.undo());
    let snap = time("snapshot", || e.snapshot());
    let json = time("snapshot as JSON", || serde_json::to_vec(&snap).unwrap());
    println!("  snapshot JSON: {:.1} MB", json.len() as f64 / 1e6);
    let scene = time("full scene (all meshes)", || e.full_scene());
    let bin = time("full scene binary payload", || {
        hds_geometry::mesh::encode_binary(&scene).unwrap()
    });
    let tris: usize = scene.upserts.iter().map(|s| s.mesh.indices.len() / 3).sum();
    println!(
        "  {} elements, {} triangles, payload {:.1} MB",
        scene.upserts.len(),
        tris,
        bin.len() as f64 / 1e6
    );
    time("plan drawing, ground floor", || {
        plan::plan_drawing(&snap, g, &PlanOptions::default(), 10.0)
    });
    let levels: Vec<_> = snap.document.levels.iter().map(|l| l.id).collect();
    for (f, label) in [
        (DrawingFormat::Pdf, "plans PDF, all floors"),
        (DrawingFormat::Svg, "plans SVG, all floors"),
        (DrawingFormat::Dxf, "plans DXF, all floors"),
    ] {
        let o = PlanExportOptions {
            levels: levels.clone(),
            format: f,
            plan: PlanOptions::default(),
            sheet: SheetOptions::default(),
        };
        time(label, || export_plans(&snap, &o, "", "perf").unwrap());
    }
    time("report", || report(&snap));
    time("report PDF", || {
        report_pdf(&snap, &SheetOptions::default(), "")
    });
    let assets = e.assets().clone();
    time("3D model GLB", || {
        export_model(
            &scene.upserts,
            &snap.document,
            &assets,
            &Default::default(),
            &ModelOptions::default(),
            "perf",
        )
    });
    let dir = std::env::temp_dir().join("hds-perf.hds");
    time("save .hds", || {
        hds_project::save(&snap.document, &assets, &dir, "perf").unwrap()
    });
    println!(
        "  file: {:.1} MB",
        std::fs::metadata(&dir).unwrap().len() as f64 / 1e6
    );
    time("open .hds + build engine", || {
        let l = hds_project::load(&dir).unwrap();
        let mut e = Engine::with_assets(l.doc, None, l.assets);
        e.full_scene()
    });
    let _ = std::fs::remove_file(dir);
}
