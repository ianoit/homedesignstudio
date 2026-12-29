//! Snapshot fixture for the frontend UI tests (`apps/desktop/src/test/`).
//!
//! The committed JSON is a real engine snapshot of a small house, so the UI
//! tests run against the true protocol shape instead of hand-written mocks.
//! Ids are random, so this test compares the *structure* (keys and value
//! types) of the committed file with a fresh snapshot and fails when the
//! protocol changed. Regenerate with:
//! `HDS_UPDATE_BINDINGS=1 cargo test -p hds-building --test ui_fixture`
use glam::DVec2;
use hds_building::Engine;
use hds_core::commands::Command;
use hds_core::{
    Document, FenceStyle, FurnitureKind, OpeningKind, RoofShape, StructureKind, WallKind,
};
use serde_json::Value;

/// 10 × 8 m single-storey house: exterior walls, one interior wall, a window
/// on the front wall, an automatic hip roof, a sofa, a floor lamp, a fence
/// and a pergola.
fn fixture() -> Value {
    let doc = Document::new("UI test house");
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
    let front = e
        .document()
        .walls
        .values()
        .find(|w| w.start.y > 7.9 && w.end.y > 7.9)
        .unwrap()
        .id;
    e.execute(Command::AddOpening {
        wall: front,
        kind: OpeningKind::Window,
        offset: 2.0,
        width: None,
        height: None,
        sill: None,
    })
    .unwrap();
    e.execute(Command::AutoRoof {
        level: g,
        shape: RoofShape::Hip,
    })
    .unwrap();
    // Furniture: a sofa against the back wall of the left room, a floor lamp,
    // a fence and a pergola in the garden.
    e.execute(Command::AddFurniture {
        level: g,
        kind: FurnitureKind::Sofa,
        position: v(3.0, 0.525),
        rotation: 0.0,
    })
    .unwrap();
    e.execute(Command::AddFurniture {
        level: g,
        kind: FurnitureKind::FloorLamp,
        position: v(5.0, 1.0),
        rotation: 0.0,
    })
    .unwrap();
    e.execute(Command::AddFence {
        level: g,
        points: vec![v(-2.0, 10.0), v(12.0, 10.0)],
        style: FenceStyle::Picket,
    })
    .unwrap();
    e.execute(Command::AddStructure {
        level: g,
        kind: StructureKind::Pergola,
        center: v(3.0, -3.0),
        size: v(4.0, 3.0),
        rotation: 0.0,
    })
    .unwrap();
    serde_json::to_value(e.snapshot()).unwrap()
}

fn is_id_map(m: &serde_json::Map<String, Value>) -> bool {
    !m.is_empty() && m.keys().all(|k| uuid::Uuid::parse_str(k).is_ok())
}

/// Structure of a JSON value: object keys and value kinds, with id-keyed maps
/// reduced to the set of their entries' structures.
fn shape(v: &Value) -> Value {
    match v {
        Value::Null => Value::String("null".into()),
        Value::Bool(_) => Value::String("bool".into()),
        Value::Number(_) => Value::String("number".into()),
        Value::String(_) => Value::String("string".into()),
        Value::Array(a) => {
            let mut s: Vec<String> = a.iter().map(|x| shape(x).to_string()).collect();
            s.sort();
            s.dedup();
            Value::Array(s.into_iter().map(Value::String).collect())
        }
        Value::Object(m) if is_id_map(m) => {
            let mut s: Vec<String> = m.values().map(|x| shape(x).to_string()).collect();
            s.sort();
            s.dedup();
            serde_json::json!({ "$idMap": s })
        }
        // Sorted: the order of fields is not part of the protocol.
        Value::Object(m) => {
            let sorted: std::collections::BTreeMap<_, _> =
                m.iter().map(|(k, x)| (k.clone(), shape(x))).collect();
            Value::Object(sorted.into_iter().collect())
        }
    }
}

#[test]
fn ui_test_fixture_matches_the_protocol() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../apps/desktop/src/test/fixture-snapshot.json");
    let fresh = fixture();
    if std::env::var_os("HDS_UPDATE_BINDINGS").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, serde_json::to_string_pretty(&fresh).unwrap() + "\n").unwrap();
        return;
    }
    let current: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap_or_default())
        .unwrap_or(Value::Null);
    assert!(
        shape(&current) == shape(&fresh),
        "{} no longer matches the snapshot protocol. Run: HDS_UPDATE_BINDINGS=1 cargo test -p hds-building --test ui_fixture",
        path.display()
    );
}
