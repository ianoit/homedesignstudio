//! Writes a two-storey sample house with roofs, a balcony, a terrace, a
//! garage door and a facade style. Usage:
//! `cargo run -p hds-project --example sample_house -- out.hds`
use hds_core::commands::Command;
use hds_core::{execute, BalconyKind, Document, FacadeStyle, OpeningKind, RoofShape, WallKind};
use glam::DVec2;

fn v(x: f64, y: f64) -> DVec2 {
    DVec2::new(x, y)
}

fn main() -> anyhow::Result<()> {
    let out = std::env::args().nth(1).unwrap_or_else(|| "sample-house.hds".into());
    let mut d = Document::new("Sample house");
    let g = d.levels[0].id;
    let run = |d: &mut Document, c: Command| execute(d, c).map(|_| ()).map_err(|e| anyhow::anyhow!("{e}"));
    run(&mut d, Command::AddWalls { level: g, points: vec![v(0.0, 0.0), v(10.0, 0.0), v(10.0, 8.0), v(0.0, 8.0)], closed: true, kind: WallKind::Exterior, thickness: None })?;
    run(&mut d, Command::AddWalls { level: g, points: vec![v(6.0, 0.0), v(6.0, 8.0)], closed: false, kind: WallKind::Interior, thickness: None })?;
    let front = |d: &Document, lvl| d.walls.values().find(|w| w.level == lvl && w.kind == WallKind::Exterior && w.start.y > 7.9 && w.end.y > 7.9).unwrap().id;
    let fw = front(&d, g);
    run(&mut d, Command::AddOpening { wall: fw, kind: OpeningKind::GarageDoor, offset: 8.0, width: None, height: None, sill: None })?;
    run(&mut d, Command::AddOpening { wall: fw, kind: OpeningKind::Door, offset: 4.5, width: None, height: None, sill: None })?;
    run(&mut d, Command::AddOpening { wall: fw, kind: OpeningKind::Window, offset: 2.0, width: Some(1.6), height: None, sill: None })?;
    run(&mut d, Command::AddLevel { name: None, copy_from: None })?;
    let u = d.levels[1].id;
    run(&mut d, Command::AddWalls { level: u, points: vec![v(0.0, 0.0), v(10.0, 0.0), v(10.0, 8.0), v(0.0, 8.0)], closed: true, kind: WallKind::Exterior, thickness: None })?;
    run(&mut d, Command::AddWalls { level: u, points: vec![v(4.0, 0.0), v(4.0, 8.0)], closed: false, kind: WallKind::Interior, thickness: None })?;
    let uw = front(&d, u);
    let len = |d: &Document| d.walls[&uw].length();
    let flip = d.walls[&uw].start.x > d.walls[&uw].end.x;
    let at = |x: f64, l: f64| if flip { l - x } else { x };
    let l = len(&d);
    run(&mut d, Command::AddOpening { wall: uw, kind: OpeningKind::Door, offset: at(5.0, l), width: None, height: None, sill: None })?;
    run(&mut d, Command::AddOpening { wall: uw, kind: OpeningKind::Window, offset: at(2.0, l), width: None, height: None, sill: None })?;
    run(&mut d, Command::AddOpening { wall: uw, kind: OpeningKind::Window, offset: at(8.0, l), width: None, height: None, sill: None })?;
    // Balcony above the terrace, in front of the upper floor.
    run(&mut d, Command::AddBalcony { level: u, kind: BalconyKind::Balcony, center: v(5.0, 8.075 + 0.6), size: v(4.0, 1.2), rotation: 0.0 })?;
    run(&mut d, Command::AddBalcony { level: g, kind: BalconyKind::Terrace, center: v(3.0, 9.075), size: v(6.0, 2.0), rotation: 0.0 })?;
    run(&mut d, Command::ApplyFacadeStyle { style: FacadeStyle::TropicalModern, roofs: false })?;
    run(&mut d, Command::AutoRoof { level: u, shape: RoofShape::Hip })?;
    hds_project::save(&d, std::path::Path::new(&out), "sample")?;
    println!("wrote {out}");
    Ok(())
}
