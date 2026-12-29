//! The design as compact text for Claude, and problems worth fixing.
use std::collections::BTreeMap;
use std::fmt::Write;

use hds_building::furnishing::{convex_overlap, furniture_clashes};
use hds_building::scene::rect_outline;
use hds_building::{Engine, Room};
use hds_core::{AnnotationKind, DVec2, Document, LevelId, Mount, Opening, OpeningKind};
use hds_geometry::{furniture as fu, polygon};

use crate::refs::{self, short};

/// Clear floor in front of a door (metres).
const DOOR_CLEARANCE: f64 = 0.6;
const MAX_PROBLEMS: usize = 40;

/// At most two decimals, without trailing zeros.
fn n(v: f64) -> String {
    let s = format!("{:.2}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" {
        "0".into()
    } else {
        s.into()
    }
}
fn p(v: DVec2) -> String {
    format!("({}, {})", n(v.x), n(v.y))
}
/// The name an enum value has in the protocol.
fn tag<T: serde::Serialize>(v: &T) -> String {
    match serde_json::to_value(v) {
        Ok(serde_json::Value::String(s)) => s,
        _ => String::new(),
    }
}

fn wall_id(o: &Opening) -> String {
    short(refs::WALL, o.wall.0)
}

/// Everything in the design, or on one floor.
pub fn design(engine: &Engine, only: Option<LevelId>) -> String {
    let doc = engine.document();
    let mut s = String::new();
    let st = &doc.settings;
    let _ = writeln!(
        s,
        "Project \"{}\". Default finishes: inside walls {}, floors {}, outside walls {}, window frames {}, doors {}.{}",
        doc.meta.name,
        st.default_wall_material,
        st.default_floor_material,
        st.default_exterior_material,
        st.window_frame_material,
        st.door_material,
        st.facade_style
            .map(|f| format!(" Facade style {}.", tag(&f)))
            .unwrap_or_default(),
    );
    let r = &doc.render;
    let _ = writeln!(
        s,
        "Site: latitude {}, longitude {}, north {}° clockwise from plan up; sun on {}/{} (day/month) at {} h.",
        n(r.latitude),
        n(r.longitude),
        n(r.north),
        r.day,
        r.month,
        n(r.time)
    );
    let own: Vec<String> = {
        let builtin: Vec<String> = hds_core::materials::builtin_materials()
            .into_iter()
            .map(|m| m.id)
            .collect();
        doc.materials
            .values()
            .filter(|m| {
                !builtin.contains(&m.id) && m.category != hds_core::MaterialCategory::Imported
            })
            .map(|m| format!("{} ({}, {})", m.id, m.name, m.color))
            .collect()
    };
    if !own.is_empty() {
        let _ = writeln!(s, "Project materials: {}.", own.join(", "));
    }
    for l in &doc.levels {
        if only.is_some_and(|id| id != l.id) {
            continue;
        }
        level(&mut s, engine, l);
    }
    if only.is_none() && !doc.views.is_empty() {
        let v: Vec<String> = doc
            .views
            .iter()
            .map(|v| format!("{} \"{}\"", short(refs::VIEW, v.id.0), v.name))
            .collect();
        let _ = writeln!(s, "Saved views: {}", v.join(", "));
    }
    s.push_str(&problems_text(engine));
    s
}

/// What the user is looking at: "this wall", "here" and "this floor" in a
/// message mean these.
pub fn context(doc: &Document, level: Option<LevelId>, selected: &[uuid::Uuid]) -> String {
    let mut s = String::new();
    if let Some(l) = doc.levels.iter().find(|l| Some(l.id) == level) {
        let _ = writeln!(
            s,
            "The user is on floor {} \"{}\".",
            short(refs::LEVEL, l.id.0),
            l.name
        );
    }
    let ids: Vec<String> = selected
        .iter()
        .filter_map(|id| refs::find(doc, *id))
        .collect();
    if !ids.is_empty() {
        let _ = writeln!(s, "The user has selected: {}.", ids.join(", "));
    }
    s
}

fn level(s: &mut String, engine: &Engine, l: &hds_core::Level) {
    let doc = engine.document();
    let _ = writeln!(
        s,
        "\n## Floor {} \"{}\": floor level {} m, wall height {} m",
        short(refs::LEVEL, l.id.0),
        l.name,
        n(l.elevation),
        n(l.height)
    );
    let mut section = |title: &str, lines: Vec<String>| {
        if !lines.is_empty() {
            let _ = writeln!(s, "{title}:");
            for x in lines {
                let _ = writeln!(s, "- {x}");
            }
        }
    };
    let color = |c: &Option<String>| {
        c.as_ref()
            .map(|c| format!(", colour {c}"))
            .unwrap_or_default()
    };
    section(
        "Walls",
        doc.walls_on(l.id)
            .map(|w| {
                format!(
                    "{} {} {} to {}, {} m long, {} thick, inside {}{}{}{}",
                    short(refs::WALL, w.id.0),
                    tag(&w.kind),
                    p(w.start),
                    p(w.end),
                    n(w.length()),
                    n(w.thickness),
                    w.material,
                    w.exterior_material
                        .as_ref()
                        .map(|m| format!(", outside {m}"))
                        .unwrap_or_default(),
                    color(&w.color),
                    w.height
                        .map(|h| format!(", {} high", n(h)))
                        .unwrap_or_default(),
                )
            })
            .collect(),
    );
    section(
        "Doors and windows",
        doc.openings
            .values()
            .filter(|o| doc.level_of_opening(o) == Some(l.id))
            .filter_map(|o| {
                let w = doc.walls.get(&o.wall)?;
                Some(format!(
                    "{} {} on {} at {}, {} × {} m, sill {}",
                    short(refs::OPENING, o.id.0),
                    tag(&o.kind),
                    wall_id(o),
                    p(w.start + w.dir() * o.offset),
                    n(o.width),
                    n(o.height),
                    n(o.sill)
                ))
            })
            .collect(),
    );
    section(
        "Rooms",
        engine
            .rooms()
            .filter(|r| r.level == l.id)
            .map(room)
            .collect(),
    );
    section(
        "Furniture (position = centre, size = width × depth × height)",
        doc.furniture
            .values()
            .filter(|f| f.level == l.id)
            .map(|f| {
                format!(
                    "{} {} \"{}\" at {}, turned {}°, {} × {} × {}, {} / {}{}{}{}",
                    short(refs::FURNITURE, f.id.0),
                    tag(&f.kind),
                    f.name,
                    p(f.position),
                    n(f.rotation),
                    n(f.size.x),
                    n(f.size.y),
                    n(f.size.z),
                    f.material,
                    f.accent_material,
                    color(&f.color),
                    if f.elevation > 0.0 {
                        format!(", elevation {}", n(f.elevation))
                    } else {
                        String::new()
                    },
                    match &f.light {
                        Some(x) if !x.on => ", light off",
                        _ => "",
                    }
                )
            })
            .collect(),
    );
    section(
        "Stairs",
        hds_building::stairs::all_stairs(doc)
            .iter()
            .filter(|i| i.level == l.id)
            .filter_map(|i| {
                let x = doc.stairs.get(&i.id)?;
                let (a, b) = polygon::bbox(&i.outline);
                Some(format!(
                    "{} {} from {}, direction {}°, {} wide, {} risers of {} m, covers {} to {}, arrives at {}",
                    short(refs::STAIR, x.id.0),
                    tag(&x.shape),
                    p(x.position),
                    n(x.direction),
                    n(x.width),
                    i.risers,
                    n(i.riser_height),
                    p(a),
                    p(b),
                    i.path.last().map(|e| p(*e)).unwrap_or_default(),
                ))
            })
            .collect(),
    );
    section(
        "Roofs",
        doc.roofs
            .values()
            .filter(|r| r.level == l.id)
            .map(|r| {
                format!(
                    "{} {} centre {}, {} × {} m, turned {}°, pitch {}°, overhang {}, {}{}{}",
                    short(refs::ROOF, r.id.0),
                    tag(&r.shape),
                    p(r.center),
                    n(r.size.x),
                    n(r.size.y),
                    n(r.rotation),
                    n(r.pitch),
                    n(r.overhang),
                    r.material,
                    color(&r.color),
                    if r.follow_walls {
                        ", follows the walls"
                    } else {
                        ""
                    }
                )
            })
            .collect(),
    );
    section(
        "Balconies and terraces",
        doc.balconies
            .values()
            .filter(|b| b.level == l.id)
            .map(|b| {
                format!(
                    "{} {} centre {}, {} × {} m, turned {}°, {}",
                    short(refs::BALCONY, b.id.0),
                    tag(&b.kind),
                    p(b.center),
                    n(b.size.x),
                    n(b.size.y),
                    n(b.rotation),
                    b.material
                )
            })
            .collect(),
    );
    section(
        "Canopies and pergolas",
        doc.structures
            .values()
            .filter(|x| x.level == l.id)
            .map(|x| {
                format!(
                    "{} {} centre {}, {} × {} m, turned {}°, {} high, {}",
                    short(refs::STRUCTURE, x.id.0),
                    tag(&x.kind),
                    p(x.center),
                    n(x.size.x),
                    n(x.size.y),
                    n(x.rotation),
                    n(x.height),
                    x.material
                )
            })
            .collect(),
    );
    section(
        "Fences",
        doc.fences
            .values()
            .filter(|f| f.level == l.id)
            .map(|f| {
                let pts: Vec<String> = f.points.iter().map(|q| p(*q)).collect();
                format!(
                    "{} {} {} high, {}: {}",
                    short(refs::FENCE, f.id.0),
                    tag(&f.style),
                    n(f.height),
                    f.material,
                    pts.join(" ")
                )
            })
            .collect(),
    );
    section(
        "Columns",
        doc.columns
            .values()
            .filter(|c| c.level == l.id)
            .map(|c| {
                format!(
                    "{} {} at {}, {} × {} m, {}",
                    short(refs::COLUMN, c.id.0),
                    tag(&c.shape),
                    p(c.position),
                    n(c.size.x),
                    n(c.size.y),
                    c.material
                )
            })
            .collect(),
    );
    section(
        "Texts and dimensions",
        doc.annotations
            .values()
            .filter(|a| a.level == l.id)
            .map(|a| {
                let id = short(refs::ANNOTATION, a.id.0);
                match &a.kind {
                    AnnotationKind::Text { position, text, .. } => {
                        format!("{id} text \"{text}\" at {}", p(*position))
                    }
                    AnnotationKind::Dimension { start, end, .. } => {
                        format!("{id} dimension {} to {}", p(*start), p(*end))
                    }
                }
            })
            .collect(),
    );
}

fn room(r: &Room) -> String {
    let g = &r.geometry;
    let (a, b) = polygon::bbox(&g.inner);
    let shape = if g.inner.len() > 4 {
        let pts: Vec<String> = g.inner.iter().map(|q| p(*q)).collect();
        format!(", outline {}", pts.join(" "))
    } else {
        String::new()
    };
    format!(
        "{} {}, {} m², free floor x {} to {}, y {} to {}{shape}, floor {}",
        match r.tag {
            Some(t) => format!("\"{}\" {}", r.name, short(refs::ROOM_TAG, t.0)),
            None => "not named yet".into(),
        },
        tag(&r.kind),
        n(g.net_area),
        n(a.x),
        n(b.x),
        n(a.y),
        n(b.y),
        r.floor_material
    )
}

/// The rooms on every floor (after changes: did the walls close as meant?).
pub fn rooms_text(engine: &Engine, only: Option<LevelId>) -> String {
    let mut s = String::new();
    for l in &engine.document().levels {
        if only.is_some_and(|id| id != l.id) {
            continue;
        }
        let rooms: Vec<String> = engine
            .rooms()
            .filter(|r| r.level == l.id)
            .map(room)
            .collect();
        let _ = writeln!(
            s,
            "Rooms on \"{}\": {}",
            l.name,
            if rooms.is_empty() {
                "none".into()
            } else {
                rooms.join("; ")
            }
        );
    }
    s
}

pub fn problems_text(engine: &Engine) -> String {
    let mut found = problems(engine);
    if found.is_empty() {
        return "Problems: none found.\n".into();
    }
    let more = found.len().saturating_sub(MAX_PROBLEMS);
    found.truncate(MAX_PROBLEMS);
    let mut s = String::from("Problems:\n");
    for x in found {
        let _ = writeln!(s, "- {x}");
    }
    if more > 0 {
        let _ = writeln!(s, "- and {more} more");
    }
    s
}

/// Things a person would notice when using the house.
pub fn problems(engine: &Engine) -> Vec<String> {
    let doc = engine.document();
    let mut out = Vec::new();
    let item = |id: &str| -> String {
        doc.furniture
            .values()
            .find(|f| f.id.to_string() == id)
            .map(|f| format!("{} \"{}\"", short(refs::FURNITURE, f.id.0), f.name))
            .unwrap_or_else(|| format!("a {id}"))
    };
    let clashes: BTreeMap<String, Vec<String>> = furniture_clashes(doc, engine.assets());
    for (id, with) in &clashes {
        // Two items report each other; say it once.
        let with: Vec<String> = with
            .iter()
            .filter(|w| !clashes.contains_key(*w) || id < *w)
            .map(|w| item(w))
            .collect();
        if !with.is_empty() {
            out.push(format!("{} runs into {}", item(id), with.join(", ")));
        }
    }
    for i in hds_building::stairs::all_stairs(doc) {
        for w in &i.warnings {
            out.push(format!("stair {}: {w}", short(refs::STAIR, i.id.0)));
        }
    }
    for r in engine.rooms() {
        if !doc.openings.values().any(|o| leads_into(doc, o, r)) {
            out.push(format!(
                "\"{}\" around {} has no door",
                r.name,
                p(r.geometry.interior_point)
            ));
        }
    }
    for o in doc.openings.values() {
        if !matches!(o.kind, OpeningKind::Door | OpeningKind::Opening) {
            continue;
        }
        let Some(w) = doc.walls.get(&o.wall) else {
            continue;
        };
        let at = w.start + w.dir() * o.offset;
        let normal = DVec2::new(-w.dir().y, w.dir().x);
        let deg = w.dir().to_angle().to_degrees();
        for side in [normal, -normal] {
            let clear = rect_outline(
                at + side * (w.thickness / 2.0 + DOOR_CLEARANCE / 2.0),
                DVec2::new(o.width, DOOR_CLEARANCE),
                deg,
            );
            for f in doc.furniture.values().filter(|f| f.level == w.level) {
                let spec = fu::spec(f.kind);
                if spec.collides
                    && spec.mount != Mount::Ceiling
                    && f.elevation < 1.8
                    && convex_overlap(
                        &rect_outline(f.position, DVec2::new(f.size.x, f.size.y), f.rotation),
                        &clear,
                        0.05,
                    )
                {
                    out.push(format!(
                        "{} \"{}\" stands in the way of {} {} at {}",
                        short(refs::FURNITURE, f.id.0),
                        f.name,
                        tag(&o.kind),
                        short(refs::OPENING, o.id.0),
                        p(at)
                    ));
                }
            }
        }
    }
    for (i, l) in doc.levels.iter().enumerate() {
        let built = doc.walls_on(l.id).next().is_some();
        let below = i.checked_sub(1).map(|j| doc.levels[j].id);
        if built && below.is_some_and(|b| !doc.stairs.values().any(|s| s.level == b)) {
            out.push(format!("no stair leads up to \"{}\"", l.name));
        }
        let auto = doc
            .roofs
            .values()
            .filter(|r| r.level == l.id && r.follow_walls)
            .count();
        if auto > 1 {
            out.push(format!(
                "\"{}\" has {auto} automatic roofs on top of each other",
                l.name
            ));
        }
        if built && i + 1 == doc.levels.len() && !doc.roofs.values().any(|r| r.level == l.id) {
            out.push(format!("the top floor \"{}\" has no roof", l.name));
        }
    }
    out
}

/// Whether one can walk through the opening into the room.
fn leads_into(doc: &Document, o: &Opening, r: &Room) -> bool {
    if o.kind == OpeningKind::Window {
        return false;
    }
    let Some(w) = doc.walls.get(&o.wall).filter(|w| w.level == r.level) else {
        return false;
    };
    let at = w.start + w.dir() * o.offset;
    let step = DVec2::new(-w.dir().y, w.dir().x) * (w.thickness / 2.0 + 0.1);
    [at + step, at - step]
        .iter()
        .any(|q| polygon::contains_point(&r.geometry.inner, *q))
}
