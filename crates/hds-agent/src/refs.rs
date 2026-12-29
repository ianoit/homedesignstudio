//! Short ids for elements. A UUID costs Claude some 25 tokens and is easy
//! to get wrong; `f-1a2b3c4d` (kind and first eight digits) is not. They are
//! derived from the UUID, so they stay valid across undo, saving and turns.
use std::collections::HashMap;

use hds_core::{Change, ChangeSet, Document};
use serde_json::{Map, Value};
use uuid::Uuid;

pub const LEVEL: char = 'l';
pub const WALL: char = 'w';
pub const OPENING: char = 'o';
pub const ROOM_TAG: char = 't';
pub const COLUMN: char = 'c';
pub const ANNOTATION: char = 'a';
pub const STAIR: char = 's';
pub const ROOF: char = 'r';
pub const BALCONY: char = 'b';
pub const FURNITURE: char = 'f';
pub const FENCE: char = 'n';
pub const STRUCTURE: char = 'x';
pub const VIEW: char = 'v';

/// Names given to new elements with `"as"`, valid within one list of
/// operations as `$name`.
pub type Names = HashMap<String, Uuid>;

pub fn short(kind: char, id: Uuid) -> String {
    format!("{kind}-{}", &id.simple().to_string()[..8])
}

fn ids(doc: &Document, kind: char) -> Vec<Uuid> {
    macro_rules! keys {
        ($m:ident) => {
            doc.$m.keys().map(|k| k.0).collect()
        };
    }
    match kind {
        LEVEL => doc.levels.iter().map(|l| l.id.0).collect(),
        WALL => keys!(walls),
        OPENING => keys!(openings),
        ROOM_TAG => keys!(room_tags),
        COLUMN => keys!(columns),
        ANNOTATION => keys!(annotations),
        STAIR => keys!(stairs),
        ROOF => keys!(roofs),
        BALCONY => keys!(balconies),
        FURNITURE => keys!(furniture),
        FENCE => keys!(fences),
        STRUCTURE => keys!(structures),
        VIEW => doc.views.iter().map(|v| v.id.0).collect(),
        _ => vec![],
    }
}

/// The short id of an element, or nothing when it is not in the design.
pub fn find(doc: &Document, id: Uuid) -> Option<String> {
    [
        LEVEL, WALL, OPENING, ROOM_TAG, COLUMN, ANNOTATION, STAIR, ROOF, BALCONY, FURNITURE, FENCE,
        STRUCTURE, VIEW,
    ]
    .into_iter()
    .find(|k| ids(doc, *k).contains(&id))
    .map(|k| short(k, id))
}

/// The element `s` refers to: a short id, a `$name`, a full UUID, or (for
/// floors) the floor's name.
pub fn resolve(doc: &Document, names: &Names, floor: bool, s: &str) -> Result<Uuid, String> {
    if let Some(n) = s.strip_prefix('$') {
        return names.get(n).copied().ok_or_else(|| {
            format!("nothing was named \"{n}\" with \"as\" earlier in this list of operations")
        });
    }
    if let Ok(id) = Uuid::parse_str(s) {
        return Ok(id);
    }
    if floor {
        if let Some(l) = doc.levels.iter().find(|l| l.name.eq_ignore_ascii_case(s)) {
            return Ok(l.id.0);
        }
    }
    let mut chars = s.chars();
    let (kind, dash) = (chars.next(), chars.next());
    let digits = chars.as_str();
    if let (Some(kind), Some('-'), 8) = (kind, dash, digits.len()) {
        let mut found = ids(doc, kind)
            .into_iter()
            .filter(|id| id.simple().to_string().starts_with(digits));
        match (found.next(), found.next()) {
            (Some(id), None) => return Ok(id),
            (Some(_), Some(_)) => return Err(format!("{s} is ambiguous; use the full id")),
            _ => {}
        }
    }
    Err(format!("there is no element {s} in the design"))
}

const LIST_KEYS: &[&str] = &[
    "ids",
    "walls",
    "openings",
    "roomTags",
    "columns",
    "annotations",
    "stairs",
    "roofs",
    "balconies",
    "furniture",
    "fences",
    "structures",
];

/// Replace the references in an operation by full ids.
pub fn expand(doc: &Document, names: &Names, op: &mut Map<String, Value>) -> Result<(), String> {
    // Materials have readable ids of their own.
    let material = matches!(
        op.get("type").and_then(Value::as_str),
        Some("upsertMaterial" | "deleteMaterial")
    );
    for (key, value) in op.iter_mut() {
        let floor = matches!(key.as_str(), "level" | "target" | "copyFrom");
        match value {
            Value::String(s) if floor || key == "wall" || (key == "id" && !material) => {
                *s = resolve(doc, names, floor, s)?.to_string();
            }
            Value::Array(items) if LIST_KEYS.contains(&key.as_str()) => {
                for item in items {
                    if let Value::String(s) = item {
                        *s = resolve(doc, names, false, s)?.to_string();
                    }
                }
            }
            Value::Object(set) if key == "elements" => expand(doc, names, set)?,
            _ => {}
        }
    }
    Ok(())
}

/// What a change set did to elements.
#[derive(Debug, Default, Clone)]
pub struct Touched {
    pub created: Vec<(char, Uuid)>,
    pub changed: Vec<(char, Uuid)>,
    pub removed: Vec<(char, Uuid)>,
}

pub fn touched(cs: &ChangeSet) -> Touched {
    let mut t = Touched::default();
    let mut put = |kind: char, id: Uuid, before: bool, after: bool| match (before, after) {
        (false, true) => t.created.push((kind, id)),
        (true, false) => t.removed.push((kind, id)),
        (true, true) => t.changed.push((kind, id)),
        (false, false) => {}
    };
    macro_rules! entity {
        ($c:expr, $($variant:ident => $kind:expr),* $(,)?) => {
            match $c {
                $(Change::$variant { id, before, after } => put($kind, id.0, before.is_some(), after.is_some()),)*
                Change::Levels { before, after } => {
                    for l in after {
                        match before.iter().find(|b| b.id == l.id) {
                            None => put(LEVEL, l.id.0, false, true),
                            Some(b) if b != l => put(LEVEL, l.id.0, true, true),
                            Some(_) => {}
                        }
                    }
                    for l in before.iter().filter(|b| !after.iter().any(|l| l.id == b.id)) {
                        put(LEVEL, l.id.0, true, false);
                    }
                }
                Change::Views { before, after } => {
                    for v in after.iter().filter(|v| !before.iter().any(|b| b.id == v.id)) {
                        put(VIEW, v.id.0, false, true);
                    }
                }
                Change::Material { .. } | Change::Asset { .. } | Change::Meta { .. }
                | Change::Settings { .. } | Change::Render { .. } => {}
            }
        };
    }
    for c in &cs.changes {
        entity!(c,
            Wall => WALL, Opening => OPENING, RoomTag => ROOM_TAG, Column => COLUMN,
            Annotation => ANNOTATION, Stair => STAIR, Roof => ROOF, Balcony => BALCONY,
            Furniture => FURNITURE, Fence => FENCE, Structure => STRUCTURE,
        );
    }
    t
}
