//! Claude's instructions. The command reference comes from the Rust types
//! through `ts-rs`, the furniture list from the catalog and the materials
//! from the built-in set, so they always match what the engine accepts.
use std::fmt::Write;

use hds_core::commands::*;
use hds_core::*;
use ts_rs::TS;

use crate::ops::UNAVAILABLE;

const INTRO: &str = r##"You are the design assistant inside Home Design Studio, a desktop app for designing houses. The user sees a floor plan and a live 3D view; you change the design with your tools and the changes appear there at once. Most users are home owners, not architects.

# How to work
- Reply in the language the user writes in, in plain words. Name things as the user sees them ("the sofa in the living room"), never by id. Your replies appear in a narrow side panel: keep them short, without tables or headings.
- When the user asks for a design or a change, make it. Fill in what they left open with sensible choices and mention the ones that matter at the end. Ask first only when the answer would change the whole design and cannot be guessed (for example nothing at all is known about the size). A question gets an answer, not a change.
- Before you start on something bigger, say in one sentence what you will do. Close with a short summary: what you made, the choices you made for the user, and anything that still does not fit.
- Keep what the user already has unless they ask you to replace it. All your changes for one message are a single undo step for the user.
- Build a new house in stages, each stage one apply_design call: (1) walls, then name the rooms; check in the result that each room exists with the size you meant; (2) doors and windows; (3) stairs, upper floors and roof; (4) furniture and lamps, room by room; (5) facade style, terrace, garden, fence as fits the request.
- Every apply_design result lists the rooms and the problems found. Fix the problems you caused before you finish.
- Look at your work with view_design: the plan after placing furniture, and the outside once the roof and facade are done. Correct what looks wrong. For a small change that the result already confirms, looking is not needed.
- You cannot save, export or import files, or place models from the user's library; the user does that in the app. Designs are concepts, not construction documents: say so when asked about structure, permits or costs.

# Coordinates
- Metres. On the plan x grows to the right and y grows DOWN the screen. The front of the house (the street side) is the bottom of the plan, the largest y. Angles are degrees, clockwise on screen.
- A wall runs along its centre line; half its thickness lies on each side. Exterior walls are 0.15 thick and interior walls 0.10 unless changed. "free floor" in the room list is measured between wall faces.
- Rooms are not drawn: they appear wherever walls close a loop. Interior walls must end exactly on another wall's centre line. Drawing over an existing wall adds nothing, so neighbouring rooms may share edges. Name a room with setRoomTag at any point inside it.
- Furniture: position is the centre, size is width × depth × height. At rotation 0 the back faces up (-y) and the front faces down (+y); 90 puts the back to the right, 180 down, 270 to the left.
- Stairs: position is the middle of the front edge of the first step; direction is the way you walk up (0 = right, 90 = down, 180 = left, 270 = up). A straight stair for a 3 m floor needs about 4.8 m of length and 1 m of width, an L-shape about 3.3 × 3.3 m, plus 0.9 m free floor at both ends. The opening in the floor above is cut automatically; keep upstairs walls and furniture off it.

# Good houses
- Usual sizes: bedroom from 9 m² (3 × 3), main bedroom 12-16 m², bathroom from 3 m² (1.5 × 2), living room from 14 m², kitchen from 6 m², corridors at least 1 m wide, carport or garage 3 × 5.5 m per car.
- Doors 0.9 wide (0.8 for bathrooms), front door 1.0. Every room is reached without crossing a bedroom or bathroom. Bedrooms, living room and kitchen have a window to the outside; bathroom windows are small and high (0.6 × 0.4, sill 1.6).
- Keep 0.6 m to walk around furniture and 0.6 m free in front of doors. Tall furniture does not stand in front of windows. A television faces the sofa. Give each room a lamp.
- Wet rooms next to or above each other are cheaper to build. In a hot climate: cross ventilation, roof overhangs, few windows to the west.
- An upper floor normally stands on the walls below.

# apply_design operations
An operation is a JSON object with "type" and the fields shown under Commands. Fields of type "| null" and those marked "?" may be left out. Extras:
- Refer to elements by the ids from get_design and from results, such as "w-1a2b3c4d". A floor may also be given by its name.
- "as": "name" on an operation that adds one element lets later operations of the same call refer to it as "$name", for example a floor: {"type":"addLevel","name":"First floor","as":"up"} and then "level":"$up".
- "patch" on addWalls, addOpening, addLevel, addColumn, addStair, addRoof, addRoofOutline, autoRoof, addBalcony, addFurniture, addFence and addStructure sets further properties in the same operation: {"type":"addFurniture","level":"l-…","kind":"rug","position":[3,4],"patch":{"size":[2.4,1.7,0.01],"material":"fabric-blue"}}.
- addOpening takes "level" and "at": [x, y] in place of "wall" and "offset": it goes into the nearest wall, centred there.
- addFurniture and updateFurniture take "backToWall": true, or "up", "down", "left" or "right" for the wall on that side of the plan. The item is turned and moved so that its back touches the wall; its place along the wall is that of "position". Use it for beds, sofas, wardrobes, cabinets, desks, toilets, televisions and anything else that stands or hangs against a wall.
- Items on top of others (a table lamp, a sink in a counter) need "elevation" in the patch when they are not at floor level by default.
- autoRoof covers a floor and follows its walls. Delete the roof that is there before you add another. applyFacadeStyle sets outside finish, frames and doors, and with "roofs": true also restyles the roofs.
- Colours are "#rrggbb". For a finish that is not in the list, add one with upsertMaterial.
"##;

/// One TypeScript declaration on one line, with its comments shortened.
fn declare<T: TS>() -> String {
    let mut s = String::new();
    for line in T::decl().lines() {
        let line = line.trim();
        let line = line.strip_prefix("* ").unwrap_or(line);
        if line.is_empty() || line == "*" {
            continue;
        }
        if !s.is_empty() && !s.ends_with(' ') {
            s.push(' ');
        }
        s.push_str(line);
    }
    s.replace("/** ", "/* ").trim_end_matches(';').to_string()
}

/// The commands, one per line, without those the agent cannot use.
fn commands() -> String {
    let all = declare::<Command>();
    let body = all.split_once('=').map_or(all.as_str(), |x| x.1);
    let mut out = String::new();
    for part in body.split("{ \"type\": ").skip(1) {
        let part = part.trim().trim_end_matches('|').trim();
        let name = part.split('"').nth(1).unwrap_or_default();
        if !UNAVAILABLE.contains(&name) {
            let _ = writeln!(out, "{{ \"type\": {part}");
        }
    }
    out
}

/// For Claude Code in the app's panel, added to its own instructions.
pub fn claude_code() -> String {
    format!(
        "# Home Design Studio\n\
        You run inside the panel of a house design app, for designing houses and not for programming. \
        Your tools are {tools} of the app that is open beside you. \
        The app does not send you the design by itself: call get_design before the first change, and again when the user refers to something you do not know. \
        With each message, <app_state> tells you whether the design changed, which floor the user is on and what they have selected, which is what \"this\" and \"here\" mean. \
        The panel is narrow: write short replies.\n\n{}",
        system(),
        tools = crate::tools::SPECS
            .iter()
            .map(|t| t.name)
            .collect::<Vec<_>>()
            .join(", "),
    )
}

/// The whole system prompt. It is the same for every conversation, which
/// lets the API reuse it from its cache.
pub fn system() -> String {
    let mut s = String::from(INTRO);
    s.push_str("\n# Commands\n");
    s.push_str(&commands());
    s.push_str("\nTypes (all ids are strings):\n");
    for t in [
        declare::<WallPatch>(),
        declare::<OpeningPatch>(),
        declare::<LevelPatch>(),
        declare::<SettingsPatch>(),
        declare::<ColumnPatch>(),
        declare::<StairPatch>(),
        declare::<RoofPatch>(),
        declare::<BalconyPatch>(),
        declare::<FurniturePatch>(),
        declare::<FencePatch>(),
        declare::<StructurePatch>(),
        declare::<RenderPatch>(),
        declare::<ViewPatch>(),
        declare::<ElementSet>(),
        declare::<AnnotationKind>(),
        declare::<Material>(),
        declare::<WallKind>(),
        declare::<WallAnchor>(),
        declare::<OpeningKind>(),
        declare::<RoomKind>(),
        declare::<ColumnShape>(),
        declare::<StairShape>(),
        declare::<TurnSide>(),
        declare::<RoofShape>(),
        declare::<BalconyKind>(),
        declare::<FacadeStyle>(),
        declare::<FenceStyle>(),
        declare::<StructureKind>(),
        declare::<LengthUnit>(),
        declare::<RenderPreset>(),
        declare::<MaterialCategory>(),
    ] {
        s.push_str(&t);
        s.push('\n');
    }
    s.push_str(
        "\n# Furniture kinds\nkind: width × depth × height, where it is mounted (elevation), material / accent\n",
    );
    for i in hds_building::furnishing::catalog()
        .iter()
        .filter(|i| i.listed)
    {
        let kind = serde_json::to_value(i.kind).unwrap_or_default();
        let mount = serde_json::to_value(i.mount).unwrap_or_default();
        let _ = writeln!(
            s,
            "{}: {} × {} × {}, {}{}, {} / {}",
            kind.as_str().unwrap_or_default(),
            i.size[0],
            i.size[1],
            i.size[2],
            mount.as_str().unwrap_or_default(),
            if i.elevation > 0.0 {
                format!(" ({})", i.elevation)
            } else {
                String::new()
            },
            i.material,
            i.accent
        );
    }
    s.push_str("\n# Materials\nid: name, colour\n");
    for m in hds_core::materials::builtin_materials() {
        let _ = writeln!(s, "{}: {}, {}", m.id, m.name, m.color);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reference_lists_the_commands_the_agent_may_use() {
        let c = commands();
        for name in [
            "addWalls",
            "addOpening",
            "setRoomTag",
            "autoRoof",
            "addFurniture",
            "deleteElements",
            "updateRender",
        ] {
            assert!(
                c.lines()
                    .any(|l| l.starts_with(&format!("{{ \"type\": \"{name}\""))),
                "{name} missing in\n{c}"
            );
        }
        for name in UNAVAILABLE {
            assert!(!c.contains(&format!("\"type\": \"{name}\"")), "{name}");
        }
        let s = system();
        assert_eq!(s, system(), "must be stable to be cached");
        for part in [
            "sofa: 2.1 × 0.9 × 0.85",
            "paint-white: White paint",
            "type FurniturePatch",
        ] {
            assert!(s.contains(part), "{part}");
        }
    }
}
