//! Runs the operations Claude sends: the app's own commands, plus a few
//! conveniences that spare it arithmetic (doors placed by a point, furniture
//! put with its back to a wall, extra properties for a new element).
use hds_building::{Batch, Engine, Update};
use hds_core::{Command, CoreError, DVec2, Document, LevelId, Wall};
use hds_geometry::furniture as fu;
use serde_json::{json, Map, Value};
use uuid::Uuid;

use crate::refs::{self, expand, short, touched, Names, Touched};
use crate::summary;

/// Commands that need files the agent does not have.
pub const UNAVAILABLE: &[&str] = &["placeAsset", "addImageMaterial", "purgeUnusedAssets"];

/// Most operations accepted at once.
pub const MAX_OPS: usize = 400;

pub struct Outcome {
    pub done: usize,
    pub failed: usize,
    /// What happened, for Claude.
    pub report: String,
    pub update: Option<Update>,
}

/// Run `ops` in order as part of undo step `label`. Operations that fail
/// change nothing; the others are kept.
pub fn apply(engine: &mut Engine, label: &str, group: u64, ops: &[Value]) -> Outcome {
    if ops.is_empty() || ops.len() > MAX_OPS {
        return Outcome {
            done: 0,
            failed: 1,
            report: format!("Send between 1 and {MAX_OPS} operations."),
            update: None,
        };
    }
    let result = engine.batch(label, group, |b| {
        let mut names = Names::new();
        ops.iter()
            .map(|op| run_op(b, &mut names, op))
            .collect::<Vec<_>>()
    });
    let (lines, update) = match result {
        Ok(r) => r,
        Err(e) => {
            return Outcome {
                done: 0,
                failed: ops.len(),
                report: e.to_string(),
                update: None,
            }
        }
    };
    let failed = lines.iter().filter(|l| l.is_err()).count();
    let mut report = format!("{} of {} operations done.\n", ops.len() - failed, ops.len());
    let mut choices = std::collections::HashSet::new();
    for (i, (op, line)) in ops.iter().zip(&lines).enumerate() {
        let kind = op["type"].as_str().unwrap_or("?");
        match line {
            Ok(s) if s.is_empty() => {}
            Ok(s) => report.push_str(&format!("#{i} {kind}: {s}\n")),
            Err(e) => {
                // A long list of what is allowed is given only once.
                let e = match e.split_once(", expected one of ") {
                    Some((what, list)) if !choices.insert(list) => {
                        format!("{what}, see the list above")
                    }
                    _ => e.clone(),
                };
                report.push_str(&format!("#{i} {kind} FAILED, nothing changed: {e}\n"));
            }
        }
    }
    if update.is_some() {
        report.push_str(&summary::rooms_text(engine, None));
        report.push_str(&summary::problems_text(engine));
    }
    Outcome {
        done: ops.len() - failed,
        failed,
        report,
        update,
    }
}

fn run_op(b: &mut Batch, names: &mut Names, op: &Value) -> Result<String, String> {
    let mut op = op
        .as_object()
        .cloned()
        .ok_or("each operation must be an object with a \"type\"")?;
    let kind = op
        .get("type")
        .and_then(Value::as_str)
        .ok_or("the operation has no \"type\"")?
        .to_string();
    if UNAVAILABLE.contains(&kind.as_str()) {
        return Err("only the user can do this, in the app".into());
    }
    let name = match op.remove("as") {
        None => None,
        Some(Value::String(s)) => Some(s.trim_start_matches('$').to_string()),
        Some(_) => return Err("\"as\" must be a name".into()),
    };
    expand(b.document(), names, &mut op)?;
    // `patch` on a command that adds something sets more of its properties.
    let target = patch_target(&kind);
    let patch = match target {
        Some(_) => op.remove("patch"),
        None => None,
    };
    prepare(b.document(), &kind, &mut op, patch.as_ref())?;
    let cmd = parse(op)?;
    let walls_drawn = match &cmd {
        Command::AddWalls { points, closed, .. } => Some((points.clone(), *closed)),
        _ => None,
    };
    let t = b.all_or_nothing(|b| -> Result<Touched, String> {
        let t = match b.execute(cmd) {
            Ok(cs) => touched(&cs),
            Err(CoreError::NoOp) => Touched::default(),
            Err(e) => return Err(e.to_string()),
        };
        if let (Some((prefix, update)), Some(patch)) = (target, patch) {
            let of = |list: &[(char, Uuid)]| -> Vec<Uuid> {
                list.iter().filter(|x| x.0 == prefix).map(|x| x.1).collect()
            };
            let mut ids = of(&t.created);
            if ids.is_empty() {
                // Auto roof may have refitted the roof that was there.
                ids = of(&t.changed);
            }
            if let Some((points, closed)) = &walls_drawn {
                // Not the pieces of older walls this one was joined to.
                ids.retain(|id| {
                    let w = b.document().walls.get(&hds_core::WallId(*id));
                    w.is_some_and(|w| on_path((w.start + w.end) * 0.5, points, *closed))
                });
            }
            for id in ids {
                let cmd = parse(object(json!({ "type": update, "id": id, "patch": patch })))?;
                match b.execute(cmd) {
                    Ok(_) | Err(CoreError::NoOp) => {}
                    Err(e) => return Err(e.to_string()),
                }
            }
        }
        Ok(t)
    })?;
    if let Some(name) = name {
        let of_kind: Vec<Uuid> = t
            .created
            .iter()
            .filter(|c| target.is_none_or(|(p, _)| p == c.0))
            .map(|c| c.1)
            .collect();
        match of_kind[..] {
            [id] => {
                names.insert(name, id);
            }
            _ => {
                return Ok(format!(
                    "{} (\"{name}\" was not set: {} elements were created)",
                    describe(&t),
                    of_kind.len()
                ))
            }
        }
    }
    Ok(describe(&t))
}

fn describe(t: &Touched) -> String {
    let list = |v: &[(char, Uuid)]| {
        v.iter()
            .map(|(k, id)| short(*k, *id))
            .collect::<Vec<_>>()
            .join(" ")
    };
    let mut parts = Vec::new();
    if !t.created.is_empty() {
        parts.push(format!("created {}", list(&t.created)));
    }
    if !t.removed.is_empty() {
        parts.push(format!("removed {}", list(&t.removed)));
    }
    if parts.is_empty() && t.changed.is_empty() {
        parts.push("done (no element changed)".into());
    }
    parts.join("; ")
}

/// Element kind and update command for the commands that add something.
fn patch_target(kind: &str) -> Option<(char, &'static str)> {
    Some(match kind {
        "addWalls" => (refs::WALL, "updateWall"),
        "addOpening" => (refs::OPENING, "updateOpening"),
        "addLevel" => (refs::LEVEL, "updateLevel"),
        "addColumn" => (refs::COLUMN, "updateColumn"),
        "addStair" => (refs::STAIR, "updateStair"),
        "addRoof" | "addRoofOutline" | "autoRoof" => (refs::ROOF, "updateRoof"),
        "addBalcony" => (refs::BALCONY, "updateBalcony"),
        "addFurniture" => (refs::FURNITURE, "updateFurniture"),
        "addFence" => (refs::FENCE, "updateFence"),
        "addStructure" => (refs::STRUCTURE, "updateStructure"),
        _ => return None,
    })
}

fn object(v: Value) -> Map<String, Value> {
    match v {
        Value::Object(m) => m,
        _ => Map::new(),
    }
}

/// Parse strictly: a misspelt field must not be ignored silently.
fn parse(op: Map<String, Value>) -> Result<Command, String> {
    let cmd: Command =
        serde_json::from_value(Value::Object(op.clone())).map_err(|e| e.to_string())?;
    let known = object(serde_json::to_value(&cmd).map_err(|e| e.to_string())?);
    let extra: Vec<&str> = op
        .keys()
        .filter(|k| !known.contains_key(*k))
        .map(String::as_str)
        .collect();
    if extra.is_empty() {
        return Ok(cmd);
    }
    let fields: Vec<&str> = known
        .keys()
        .map(String::as_str)
        .filter(|k| *k != "type")
        .collect();
    Err(format!(
        "unknown field {}; this operation has: {}",
        extra.join(", "),
        fields.join(", ")
    ))
}

/// Fill in defaults and the conveniences.
fn prepare(
    doc: &Document,
    kind: &str,
    op: &mut Map<String, Value>,
    patch: Option<&Value>,
) -> Result<(), String> {
    match kind {
        "addWalls" => {
            op.entry("closed").or_insert(json!(false));
        }
        "addStructure" | "addRoof" | "addBalcony" => {
            op.entry("rotation").or_insert(json!(0));
        }
        "addOpening" => {
            if let Some(at) = op.remove("at") {
                let at = point(&at)?;
                let level = level_of(op.remove("level").as_ref())?;
                let (w, along, _) = nearest_wall(doc, level, at, 0.6, |_| true)
                    .ok_or("there is no wall within 60 cm of \"at\"")?;
                op.insert("wall".into(), json!(w.id));
                op.insert("offset".into(), json!(along));
            }
        }
        "setRoomTag" => {
            // One label per room: naming a named room renames it.
            if op.get("id").is_none_or(Value::is_null) {
                if let (Ok(level), Some(Ok(at))) =
                    (level_of(op.get("level")), op.get("anchor").map(point))
                {
                    let tag = hds_building::rooms::rooms_for_level(doc, level)
                        .into_iter()
                        .filter(|r| hds_geometry::polygon::contains_point(&r.geometry.boundary, at))
                        .min_by(|a, b| a.geometry.gross_area.total_cmp(&b.geometry.gross_area))
                        .and_then(|r| r.tag);
                    if let Some(tag) = tag {
                        op.insert("id".into(), json!(tag));
                    }
                }
            }
        }
        "addFurniture" => {
            let wall = op.remove("backToWall");
            if let Some(side) = side(wall.as_ref())? {
                let item: fu::FurnitureKind =
                    serde_json::from_value(op.get("kind").cloned().unwrap_or_default())
                        .map_err(|e| e.to_string())?;
                let depth = depth(patch).unwrap_or(fu::spec(item).size[1]);
                let level = level_of(op.get("level"))?;
                let at = point(op.get("position").ok_or("\"position\" is missing")?)?;
                let (p, r) = against_wall(doc, level, at, depth, side)?;
                op.insert("position".into(), json!([p.x, p.y]));
                op.insert("rotation".into(), json!(r));
            }
            op.entry("rotation").or_insert(json!(0));
        }
        "updateFurniture" => {
            let wall = op.remove("backToWall");
            if let Some(side) = side(wall.as_ref())? {
                let id = op.get("id").and_then(Value::as_str).unwrap_or_default();
                let f = Uuid::parse_str(id)
                    .ok()
                    .and_then(|id| doc.furniture.get(&hds_core::FurnitureId(id)))
                    .ok_or("there is no such furniture")?;
                let patch = op.entry("patch").or_insert(json!({}));
                let at = match patch.get("position") {
                    Some(p) => point(p)?,
                    None => f.position,
                };
                let depth = depth(Some(patch)).unwrap_or(f.size.y);
                let (p, r) = against_wall(doc, f.level, at, depth, side)?;
                patch["position"] = json!([p.x, p.y]);
                patch["rotation"] = json!(r);
            }
        }
        _ => {}
    }
    Ok(())
}

fn point(v: &Value) -> Result<DVec2, String> {
    serde_json::from_value::<[f64; 2]>(v.clone())
        .map(DVec2::from_array)
        .map_err(|_| format!("{v} is not a point [x, y]"))
}

fn level_of(v: Option<&Value>) -> Result<LevelId, String> {
    v.and_then(|v| serde_json::from_value(v.clone()).ok())
        .ok_or_else(|| "\"level\" is missing".into())
}

/// Depth set by a `size` patch.
fn depth(patch: Option<&Value>) -> Option<f64> {
    patch?.get("size")?.get(1)?.as_f64()
}

/// `backToWall`: any wall (`Some(None)`) or the one on that side.
fn side(v: Option<&Value>) -> Result<Option<Option<DVec2>>, String> {
    Ok(match v {
        None | Some(Value::Null | Value::Bool(false)) => None,
        Some(Value::Bool(true)) => Some(None),
        Some(v) => Some(Some(match v.as_str() {
            Some("up") => DVec2::new(0.0, -1.0),
            Some("down") => DVec2::new(0.0, 1.0),
            Some("left") => DVec2::new(-1.0, 0.0),
            Some("right") => DVec2::new(1.0, 0.0),
            _ => {
                return Err(
                    "\"backToWall\" is true, \"up\", \"down\", \"left\" or \"right\"".into(),
                )
            }
        })),
    })
}

/// The closest wall, the distance along it, and the unit vector from the
/// wall towards `p`.
fn nearest_wall(
    doc: &Document,
    level: LevelId,
    p: DVec2,
    reach: f64,
    accept: impl Fn(DVec2) -> bool,
) -> Option<(&Wall, f64, DVec2)> {
    doc.walls_on(level)
        .filter(|w| w.length() > 1e-6)
        .filter_map(|w| {
            let d = w.dir();
            let along = (p - w.start).dot(d);
            if along < -0.01 || along > w.length() + 0.01 {
                return None;
            }
            let normal = DVec2::new(-d.y, d.x);
            let side = (p - w.start).dot(normal);
            let away = if side < 0.0 { -normal } else { normal };
            (side.abs() <= reach && accept(away)).then_some((w, along, away, side.abs()))
        })
        .min_by(|a, b| a.3.total_cmp(&b.3))
        .map(|(w, along, away, _)| (w, along, away))
}

/// Centre and rotation of an item standing with its back flat on the wall.
fn against_wall(
    doc: &Document,
    level: LevelId,
    at: DVec2,
    depth: f64,
    side: Option<DVec2>,
) -> Result<(DVec2, f64), String> {
    let (w, along, away) = nearest_wall(doc, level, at, 30.0, |away| {
        side.is_none_or(|s| (-away).dot(s) > 0.7)
    })
    .ok_or("there is no wall on that side of \"position\"")?;
    let p = w.start + w.dir() * along + away * (w.thickness / 2.0 + depth / 2.0);
    // At rotation 0 the back points to -y; rotation is clockwise on screen.
    let back = -away;
    let deg = back.x.atan2(-back.y).to_degrees().rem_euclid(360.0);
    let round = |v: f64| (v * 1e4).round() / 1e4;
    Ok((DVec2::new(round(p.x), round(p.y)), round(deg)))
}

/// Whether `p` lies on the polyline.
fn on_path(p: DVec2, points: &[DVec2], closed: bool) -> bool {
    let n = points.len();
    let segments = if closed { n } else { n.saturating_sub(1) };
    (0..segments).any(|i| {
        let (a, b) = (points[i], points[(i + 1) % n]);
        let len2 = a.distance_squared(b);
        let t = if len2 > 0.0 {
            ((p - a).dot(b - a) / len2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        p.distance(a + (b - a) * t) < 0.01
    })
}
