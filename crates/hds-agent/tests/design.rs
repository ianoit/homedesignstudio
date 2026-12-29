//! The agent's tools on a real engine.
use hds_agent::{ops, summary};
use hds_building::Engine;
use hds_core::{Document, FurnitureKind, OpeningKind};
use serde_json::{json, Value};

fn run(e: &mut Engine, group: u64, ops: Value) -> ops::Outcome {
    ops::apply(e, "Claude", group, ops.as_array().unwrap())
}

fn small_house() -> Engine {
    let mut e = Engine::new(Document::new("Test"), None);
    let o = run(
        &mut e,
        1,
        json!([
            { "type": "addWalls", "level": "Ground floor", "points": [[0,0],[8,0],[8,6],[0,6]], "closed": true, "kind": "exterior" },
            { "type": "addWalls", "level": "Ground floor", "points": [[4,0],[4,6]], "kind": "interior" },
            { "type": "setRoomTag", "level": "Ground floor", "anchor": [2,3], "name": "Bedroom", "kind": "bedroom" },
            { "type": "setRoomTag", "level": "Ground floor", "anchor": [6,3], "name": "Living", "kind": "livingRoom" },
            { "type": "addOpening", "level": "Ground floor", "at": [6,6], "kind": "door" },
            { "type": "addOpening", "level": "Ground floor", "at": [4,5], "kind": "door", "width": 0.8 },
            { "type": "addOpening", "level": "Ground floor", "at": [2,6.05], "kind": "window", "patch": { "sill": 0.6, "height": 1.5 } }
        ]),
    );
    assert_eq!((o.done, o.failed), (7, 0), "{}", o.report);
    e
}

#[test]
fn a_house_from_operations_is_one_undo_step() {
    let mut e = small_house();
    assert_eq!(e.rooms().count(), 2);
    let d = e.document();
    let win = d
        .openings
        .values()
        .find(|o| o.kind == OpeningKind::Window)
        .unwrap();
    assert_eq!((win.sill, win.height), (0.6, 1.5));
    let w = &d.walls[&win.wall];
    assert!((w.start + w.dir() * win.offset).distance(hds_core::DVec2::new(2.0, 6.0)) < 1e-6);
    // The next batch of the same message joins it.
    let o = run(
        &mut e,
        1,
        json!([{ "type": "autoRoof", "level": "Ground floor", "shape": "hip", "patch": { "pitch": 35, "overhang": 0.8 } }]),
    );
    assert_eq!(o.failed, 0, "{}", o.report);
    let roof = e.document().roofs.values().next().unwrap();
    assert_eq!((roof.pitch, roof.overhang), (35.0, 0.8));
    assert!(roof.follow_walls);
    assert!(o.report.contains("Problems: none"), "{}", o.report);
    let u = e.undo().unwrap();
    assert!(u.snapshot.document.walls.is_empty());
    assert!(!u.snapshot.can_undo);
}

#[test]
fn furniture_goes_flat_against_the_wall_asked_for() {
    let mut e = small_house();
    for (side, at, want, rotation) in [
        // Bedroom: x 0.075 to 3.95, y 0.075 to 5.925; the sofa is 0.9 deep.
        ("up", [2.0, 1.0], [2.0, 0.525], 0.0),
        ("down", [2.0, 1.0], [2.0, 5.475], 180.0),
        ("left", [2.0, 1.5], [0.525, 1.5], 270.0),
        ("right", [2.0, 1.5], [3.5, 1.5], 90.0),
    ] {
        let o = run(
            &mut e,
            2,
            json!([{ "type": "addFurniture", "level": "Ground floor", "kind": "sofa", "position": at, "backToWall": side, "as": "s" },
                   { "type": "updateFurniture", "id": "$s", "patch": { "name": side } }]),
        );
        assert_eq!(o.failed, 0, "{}", o.report);
        let f = e
            .document()
            .furniture
            .values()
            .find(|f| f.name == side)
            .unwrap();
        assert!(
            (f.position.x - want[0]).abs() < 1e-3 && (f.position.y - want[1]).abs() < 1e-3,
            "{side}: {:?}",
            f.position
        );
        assert_eq!(f.rotation, rotation, "{side}");
        let id = f.id;
        assert!(!summary::problems(&e)
            .iter()
            .any(|p| p.contains("runs into a wall")));
        run(
            &mut e,
            3,
            json!([{ "type": "deleteElements", "furniture": [id] }]),
        );
        assert!(e.document().furniture.is_empty());
    }
}

#[test]
fn mistakes_are_reported_and_change_nothing() {
    let mut e = small_house();
    let before = e.document().clone();
    let o = run(
        &mut e,
        4,
        json!([
            { "type": "addFurniture", "level": "Ground floor", "kind": "sofa", "position": [6,3], "colour": "#ff0000" },
            { "type": "addFurniture", "level": "Ground floor", "kind": "sofa", "position": [6,3], "patch": { "material": "no-such" } },
            { "type": "addFurniture", "level": "Attic", "kind": "sofa", "position": [6,3] },
            { "type": "updateFurniture", "id": "f-00000000", "patch": {} },
            { "type": "addOpening", "level": "Ground floor", "at": [6,3], "kind": "door" },
            { "type": "fly" },
            { "type": "purgeUnusedAssets" },
            "sofa"
        ]),
    );
    assert_eq!((o.done, o.failed), (0, 8), "{}", o.report);
    assert!(o.update.is_none());
    assert_eq!(*e.document(), before);
    assert!(
        o.report
            .contains("unknown field colour; this operation has"),
        "{}",
        o.report
    );
    assert!(o.report.contains("no element Attic"), "{}", o.report);
    assert!(o.report.contains("no wall within 60 cm"), "{}", o.report);
}

#[test]
fn a_long_list_of_choices_is_given_once() {
    let mut e = small_house();
    let bed = json!({ "type": "addFurniture", "level": "Ground floor", "kind": "bed", "position": [6,3] });
    let o = run(&mut e, 1, json!([bed, bed, bed]));
    assert_eq!(o.failed, 3);
    assert_eq!(o.report.matches("doubleBed").count(), 1, "{}", o.report);
    assert_eq!(o.report.matches("see the list above").count(), 2);
}

#[test]
fn floors_named_in_the_same_call_and_renamed_rooms() {
    let mut e = small_house();
    let o = run(
        &mut e,
        5,
        json!([
            { "type": "addLevel", "name": "Up", "as": "up", "patch": { "height": 2.8 } },
            { "type": "addWalls", "level": "$up", "points": [[0,0],[8,0],[8,6],[0,6]], "closed": true, "kind": "exterior", "patch": { "material": "paint-sage" } },
            { "type": "setRoomTag", "level": "Ground floor", "anchor": [1,1], "name": "Main bedroom", "kind": "bedroom" }
        ]),
    );
    assert_eq!(o.failed, 0, "{}", o.report);
    let d = e.document();
    assert_eq!(d.levels[1].height, 2.8);
    assert_eq!(d.walls_on(d.levels[1].id).count(), 4);
    assert!(d
        .walls_on(d.levels[1].id)
        .all(|w| w.material == "paint-sage"));
    assert_eq!(d.room_tags.len(), 2, "renamed, not labelled twice");
    let p = summary::problems(&e).join("\n");
    assert!(p.contains("no stair leads up to \"Up\""), "{p}");
    assert!(p.contains("\"Up\" has no roof"), "{p}");
    assert!(p.contains("has no door"), "{p}");
}

#[test]
fn the_summary_names_everything_by_a_usable_id() {
    let mut e = small_house();
    let o = run(
        &mut e,
        6,
        json!([
            { "type": "addFurniture", "level": "Ground floor", "kind": "wardrobe", "position": [6,5.4], "backToWall": "down" },
            { "type": "addFence", "level": "Ground floor", "points": [[-2,8],[10,8]], "style": "picket" }
        ]),
    );
    assert_eq!(o.failed, 0, "{}", o.report);
    assert!(
        o.report.contains("stands in the way of door"),
        "{}",
        o.report
    );
    let text = summary::design(&e, None);
    let id = text
        .split_whitespace()
        .find(|w| w.starts_with("f-"))
        .unwrap()
        .to_string();
    let o = run(
        &mut e,
        6,
        json!([{ "type": "updateFurniture", "id": id, "backToWall": "left", "patch": { "position": [6, 2] } }]),
    );
    assert_eq!(o.failed, 0, "{}", o.report);
    let f = e.document().furniture.values().next().unwrap();
    assert_eq!(f.kind, FurnitureKind::Wardrobe);
    assert!((f.position.x - 4.35).abs() < 1e-3, "{:?}", f.position);
    assert!(!o.report.contains("in the way"), "{}", o.report);
    for part in [
        "\"Bedroom\"",
        "free floor x 0.07 to 3.95",
        "picket",
        "w-",
        "o-",
    ] {
        assert!(text.contains(part), "{part} missing in\n{text}");
    }
}
