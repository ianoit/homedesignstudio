//! Writes a two-storey sample house with roofs, a balcony, a terrace, a
//! garage door, a facade style, furniture and lamps, a fence, a pergola and
//! a canopy. Usage:
//! `cargo run -p hds-project --example sample_house -- out.hds`
use glam::DVec2;
use hds_core::commands::{Command, FurniturePatch};
use hds_core::{
    execute, BalconyKind, Document, FacadeStyle, FenceStyle, FurnitureKind as K, LevelId,
    OpeningKind, RoofShape, StructureKind, WallKind,
};

fn v(x: f64, y: f64) -> DVec2 {
    DVec2::new(x, y)
}

fn run(d: &mut Document, c: Command) -> anyhow::Result<()> {
    execute(d, c)
        .map(|_| ())
        .map_err(|e| anyhow::anyhow!("{e}"))
}

/// Add a catalog item, then move it to `pose(width, depth)` → (centre,
/// rotation), optionally with another width. Returns the item's width.
fn place_w(
    d: &mut Document,
    level: LevelId,
    kind: K,
    width: Option<f64>,
    pose: impl Fn(f64, f64) -> (DVec2, f64),
) -> anyhow::Result<f64> {
    let before: std::collections::HashSet<_> = d.furniture.keys().copied().collect();
    run(
        d,
        Command::AddFurniture {
            level,
            kind,
            position: DVec2::ZERO,
            rotation: 0.0,
        },
    )?;
    let f = d
        .furniture
        .values()
        .find(|f| !before.contains(&f.id))
        .unwrap();
    let (id, mut size) = (f.id, f.size);
    if let Some(w) = width {
        size.x = w;
    }
    let (position, rotation) = pose(size.x, size.y);
    run(
        d,
        Command::UpdateFurniture {
            id,
            patch: FurniturePatch {
                position: Some(position),
                rotation: Some(rotation),
                size: width.map(|_| size),
                ..Default::default()
            },
        },
    )?;
    Ok(size.x)
}

fn place(
    d: &mut Document,
    level: LevelId,
    kind: K,
    pose: impl Fn(f64, f64) -> (DVec2, f64),
) -> anyhow::Result<f64> {
    place_w(d, level, kind, None, pose)
}

/// Items side by side with their backs to a wall face, starting at `start`
/// and running along `along`; `out` points into the room. A width replaces
/// the catalog width (cabinet runs are cut to fit).
fn row(
    d: &mut Document,
    level: LevelId,
    kinds: &[(K, Option<f64>)],
    start: DVec2,
    along: DVec2,
    out: DVec2,
    rot: f64,
) -> anyhow::Result<()> {
    let mut s = 0.0;
    for &(k, w) in kinds {
        s += place_w(d, level, k, w, |w, dp| {
            (start + along * (s + w / 2.0) + out * (dp / 2.0), rot)
        })?;
    }
    Ok(())
}

fn main() -> anyhow::Result<()> {
    let out = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "sample-house.hds".into());
    let mut d = Document::new("Sample house");
    let g = d.levels[0].id;
    run(
        &mut d,
        Command::AddWalls {
            level: g,
            points: vec![v(0.0, 0.0), v(10.0, 0.0), v(10.0, 8.0), v(0.0, 8.0)],
            closed: true,
            kind: WallKind::Exterior,
            thickness: None,
        },
    )?;
    run(
        &mut d,
        Command::AddWalls {
            level: g,
            points: vec![v(6.0, 0.0), v(6.0, 8.0)],
            closed: false,
            kind: WallKind::Interior,
            thickness: None,
        },
    )?;
    let front = |d: &Document, lvl| {
        d.walls
            .values()
            .find(|w| {
                w.level == lvl && w.kind == WallKind::Exterior && w.start.y > 7.9 && w.end.y > 7.9
            })
            .unwrap()
            .id
    };
    let fw = front(&d, g);
    run(
        &mut d,
        Command::AddOpening {
            wall: fw,
            kind: OpeningKind::GarageDoor,
            offset: 8.0,
            width: None,
            height: None,
            sill: None,
        },
    )?;
    run(
        &mut d,
        Command::AddOpening {
            wall: fw,
            kind: OpeningKind::Door,
            offset: 4.5,
            width: None,
            height: None,
            sill: None,
        },
    )?;
    run(
        &mut d,
        Command::AddOpening {
            wall: fw,
            kind: OpeningKind::Window,
            offset: 2.0,
            width: Some(1.6),
            height: None,
            sill: None,
        },
    )?;
    run(
        &mut d,
        Command::AddLevel {
            name: None,
            copy_from: None,
        },
    )?;
    let u = d.levels[1].id;
    run(
        &mut d,
        Command::AddWalls {
            level: u,
            points: vec![v(0.0, 0.0), v(10.0, 0.0), v(10.0, 8.0), v(0.0, 8.0)],
            closed: true,
            kind: WallKind::Exterior,
            thickness: None,
        },
    )?;
    run(
        &mut d,
        Command::AddWalls {
            level: u,
            points: vec![v(4.0, 0.0), v(4.0, 8.0)],
            closed: false,
            kind: WallKind::Interior,
            thickness: None,
        },
    )?;
    let uw = front(&d, u);
    let len = |d: &Document| d.walls[&uw].length();
    let flip = d.walls[&uw].start.x > d.walls[&uw].end.x;
    let at = |x: f64, l: f64| if flip { l - x } else { x };
    let l = len(&d);
    run(
        &mut d,
        Command::AddOpening {
            wall: uw,
            kind: OpeningKind::Door,
            offset: at(5.0, l),
            width: None,
            height: None,
            sill: None,
        },
    )?;
    run(
        &mut d,
        Command::AddOpening {
            wall: uw,
            kind: OpeningKind::Window,
            offset: at(2.0, l),
            width: None,
            height: None,
            sill: None,
        },
    )?;
    run(
        &mut d,
        Command::AddOpening {
            wall: uw,
            kind: OpeningKind::Window,
            offset: at(8.0, l),
            width: None,
            height: None,
            sill: None,
        },
    )?;
    // Balcony above the terrace, in front of the upper floor.
    run(
        &mut d,
        Command::AddBalcony {
            level: u,
            kind: BalconyKind::Balcony,
            center: v(5.0, 8.075 + 0.6),
            size: v(4.0, 1.2),
            rotation: 0.0,
        },
    )?;
    run(
        &mut d,
        Command::AddBalcony {
            level: g,
            kind: BalconyKind::Terrace,
            center: v(3.0, 9.075),
            size: v(6.0, 2.0),
            rotation: 0.0,
        },
    )?;
    run(
        &mut d,
        Command::ApplyFacadeStyle {
            style: FacadeStyle::TropicalModern,
            roofs: false,
        },
    )?;
    run(
        &mut d,
        Command::AutoRoof {
            level: u,
            shape: RoofShape::Hip,
        },
    )?;
    furnish(&mut d, g, u)?;
    hds_project::save(
        &d,
        &Default::default(),
        std::path::Path::new(&out),
        "sample",
    )?;
    println!("wrote {out}");
    Ok(())
}

fn furnish(d: &mut Document, g: LevelId, u: LevelId) -> anyhow::Result<()> {
    // Ground floor, right room (x 6.05–9.925): living area and kitchen.
    place(d, g, K::Sofa, |_, dp| (v(9.925 - dp / 2.0, 3.6), 90.0))?;
    place(d, g, K::Rug, |_, _| (v(8.1, 3.6), 90.0))?;
    place(d, g, K::CoffeeTable, |_, _| (v(8.3, 3.6), 90.0))?;
    place(d, g, K::TvCabinet, |_, dp| (v(6.05 + dp / 2.0, 3.6), 270.0))?;
    place(d, g, K::FloorLamp, |w, _| {
        (v(9.925 - w / 2.0 - 0.05, 2.2), 0.0)
    })?;
    place(d, g, K::CeilingLamp, |_, _| (v(8.0, 3.6), 0.0))?;
    place(d, g, K::Plant, |w, _| {
        (v(6.05 + w / 2.0 + 0.05, 7.925 - w / 2.0 - 0.05), 0.0)
    })?;
    // Kitchen run along the back wall: 0.7 + 1.0 + 0.6 + 1.5 = 3.8 m of the 3.875 m.
    let run_items = [
        (K::Refrigerator, None),
        (K::KitchenSink, None),
        (K::Stove, None),
        (K::KitchenCabinet, Some(1.5)),
    ];
    row(
        d,
        g,
        &run_items,
        v(6.05, 0.075),
        v(1.0, 0.0),
        v(0.0, 1.0),
        0.0,
    )?;
    row(
        d,
        g,
        &[(K::WallCabinet, Some(1.5))],
        v(8.35, 0.075),
        v(1.0, 0.0),
        v(0.0, 1.0),
        0.0,
    )?;
    place(d, g, K::DiningTable, |_, _| (v(8.0, 6.1), 0.0))?;
    place(d, g, K::Chair, |_, _| (v(8.0, 5.35), 180.0))?;
    place(d, g, K::Chair, |_, _| (v(8.0, 6.85), 0.0))?;
    place(d, g, K::PendantLamp, |_, _| (v(8.0, 6.1), 0.0))?;

    // Upper floor: bedroom on the right (x 4.05–9.925), study on the left.
    place(d, u, K::DoubleBed, |_, dp| (v(7.2, 0.075 + dp / 2.0), 0.0))?;
    place(d, u, K::Nightstand, |w, dp| {
        (v(7.2 - 0.85 - w / 2.0 - 0.05, 0.075 + dp / 2.0), 0.0)
    })?;
    place(d, u, K::Nightstand, |w, dp| {
        (v(7.2 + 0.85 + w / 2.0 + 0.05, 0.075 + dp / 2.0), 0.0)
    })?;
    place(d, u, K::Wardrobe, |_, dp| (v(4.05 + dp / 2.0, 2.0), 270.0))?;
    place(d, u, K::CeilingLamp, |_, _| (v(7.0, 3.5), 0.0))?;
    place(d, u, K::Desk, |_, dp| (v(2.0, 0.075 + dp / 2.0), 0.0))?;
    place(d, u, K::Chair, |_, _| (v(2.0, 1.05), 180.0))?;
    place(d, u, K::Bookshelf, |_, dp| (v(0.075 + dp / 2.0, 4.0), 90.0))?;
    place(d, u, K::TableLamp, |_, _| (v(2.5, 0.4), 0.0))?;

    // Garden: a picket fence with a gap for the drive, garden lights, a
    // pergola with outdoor seating at the back and a tree.
    run(
        d,
        Command::AddFence {
            level: g,
            points: vec![v(-2.0, 8.5), v(-2.0, 12.0), v(-0.5, 12.0)],
            style: FenceStyle::Picket,
        },
    )?;
    run(
        d,
        Command::AddFence {
            level: g,
            points: vec![v(4.5, 12.0), v(12.0, 12.0), v(12.0, 8.5)],
            style: FenceStyle::Picket,
        },
    )?;
    place(d, g, K::GardenLight, |_, _| (v(-0.3, 11.6), 0.0))?;
    place(d, g, K::GardenLight, |_, _| (v(4.3, 11.6), 0.0))?;
    run(
        d,
        Command::AddStructure {
            level: g,
            kind: StructureKind::Pergola,
            center: v(7.5, -2.3),
            size: v(4.0, 3.0),
            rotation: 0.0,
        },
    )?;
    place(d, g, K::OutdoorTable, |_, _| (v(7.5, -2.3), 0.0))?;
    place(d, g, K::OutdoorChair, |_, _| (v(6.6, -2.3), 90.0))?;
    place(d, g, K::OutdoorChair, |_, _| (v(8.4, -2.3), 270.0))?;
    place(d, g, K::Tree, |_, _| (v(-2.5, -2.5), 0.0))?;
    // Canopy over the front window of the living room.
    run(
        d,
        Command::AddStructure {
            level: g,
            kind: StructureKind::Canopy,
            center: v(8.0, 8.075 + 0.45),
            size: v(2.0, 0.9),
            rotation: 0.0,
        },
    )?;
    Ok(())
}
