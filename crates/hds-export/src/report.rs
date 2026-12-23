//! Room schedule, basic quantities, material list and project summary.
//!
//! These are estimates for planning and budgeting a concept, computed from
//! the model: wall areas use centreline lengths (corners count twice in
//! volumes), finishes use each face's own length, and roof areas are the
//! true sloped surfaces of the generated roofs.
use std::collections::BTreeMap;

use hds_building::scene::{roof_spec, side_faces_room};
use hds_building::{ElementKind, Snapshot};
use hds_core::{LengthUnit, MaterialCategory, OpeningKind, RoomKind, WallKind};
use hds_geometry::wall::{compute_footprints, WallSeg};
use serde::{Deserialize, Serialize};

use crate::plan::{format_area, format_length};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct LevelRow {
    pub name: String,
    pub elevation: f64,
    pub height: f64,
    pub rooms: u32,
    pub net_area: f64,
    /// Area inside the wall centrelines of the floor's rooms.
    pub gross_area: f64,
    pub exterior_walls: f64,
    pub interior_walls: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct RoomRow {
    pub level: String,
    pub name: String,
    pub kind: RoomKind,
    pub net_area: f64,
    pub gross_area: f64,
    pub perimeter: f64,
    /// Extents of the room along x and y.
    pub length: f64,
    pub width: f64,
    pub height: f64,
    /// Floor finish name.
    pub floor: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct QuantityRow {
    pub group: String,
    pub item: String,
    pub quantity: f64,
    /// "m", "m²", "m³" or "pcs".
    pub unit: String,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct MaterialRow {
    pub material: String,
    pub category: MaterialCategory,
    /// Where the material is used ("Wall finish, inside", "Floor", …).
    pub used_for: String,
    pub area: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct Totals {
    pub levels: u32,
    pub rooms: u32,
    pub net_area: f64,
    pub gross_area: f64,
    pub doors: u32,
    pub windows: u32,
    pub furniture: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub project: String,
    pub description: String,
    pub unit: LengthUnit,
    pub levels: Vec<LevelRow>,
    pub rooms: Vec<RoomRow>,
    pub quantities: Vec<QuantityRow>,
    pub materials: Vec<MaterialRow>,
    pub totals: Totals,
}

fn tri_area_up(m: &hds_geometry::mesh::Mesh) -> f64 {
    let p = |i: u32| {
        let i = i as usize * 3;
        glam::DVec3::new(
            m.positions[i] as f64,
            m.positions[i + 1] as f64,
            m.positions[i + 2] as f64,
        )
    };
    m.indices
        .chunks(3)
        .map(|t| {
            let (a, b, c) = (p(t[0]), p(t[1]), p(t[2]));
            let n = (b - a).cross(c - a);
            // Only surfaces facing up (the covering, not soffits and edges).
            if n.y > 0.3 * n.length() {
                n.length() * 0.5
            } else {
                0.0
            }
        })
        .sum()
}

pub fn report(snap: &Snapshot) -> Report {
    let doc = &snap.document;
    let unit = doc.settings.display_unit;
    let mat_name = |id: &str| {
        doc.materials
            .get(id)
            .map(|m| m.name.clone())
            .unwrap_or_else(|| id.to_string())
    };
    let mut materials: BTreeMap<(String, String), f64> = BTreeMap::new();
    let mut add_mat = |id: &str, used: &str, area: f64| {
        if area > 1e-9 {
            *materials
                .entry((id.to_string(), used.to_string()))
                .or_default() += area;
        }
    };
    let mut q: Vec<QuantityRow> = Vec::new();
    let row = |group: &str, item: String, quantity: f64, unit: &str, note: String| QuantityRow {
        group: group.into(),
        item,
        quantity,
        unit: unit.into(),
        note,
    };

    let mut levels = Vec::new();
    let mut rooms_out = Vec::new();
    let mut openings: BTreeMap<(u8, String), u32> = BTreeMap::new();
    let mut wall_len = [0.0f64; 2];
    let mut wall_area = [0.0f64; 2];
    let mut wall_vol = [0.0f64; 2];
    for level in &doc.levels {
        let rooms: Vec<_> = snap.rooms.iter().filter(|r| r.level == level.id).collect();
        let walls: Vec<_> = doc.walls_on(level.id).collect();
        let segs: Vec<WallSeg> = walls
            .iter()
            .map(|w| WallSeg {
                start: w.start,
                end: w.end,
                thickness: w.thickness,
            })
            .collect();
        let fps = compute_footprints(&segs, hds_core::commands::NODE_MERGE_DISTANCE);
        let owned_rooms: Vec<hds_building::Room> = rooms.iter().map(|r| (*r).clone()).collect();
        let mut ext = 0.0;
        let mut int = 0.0;
        for ((w, seg), fp) in walls.iter().zip(&segs).zip(&fps) {
            let h = w.effective_height(level);
            let k = if w.kind == WallKind::Exterior { 0 } else { 1 };
            let open: f64 = doc
                .openings_on_wall(w.id)
                .map(|o| o.width * (o.height.min(h - o.sill).max(0.0)))
                .sum();
            let len = w.length();
            if k == 0 {
                ext += len;
            } else {
                int += len;
            }
            wall_len[k] += len;
            wall_area[k] += (len * h - open).max(0.0);
            wall_vol[k] += (len * h - open).max(0.0) * w.thickness;
            for o in doc.openings_on_wall(w.id) {
                let kind = match o.kind {
                    OpeningKind::Door => 0,
                    OpeningKind::Window => 1,
                    OpeningKind::GarageDoor => 2,
                    OpeningKind::Opening => 3,
                };
                let label = format!(
                    "{} × {}",
                    format_length(o.width, unit),
                    format_length(o.height, unit)
                );
                *openings.entry((kind, label)).or_default() += 1;
            }
            // Finish areas per face.
            let [left_in, right_in] = side_faces_room(seg, &owned_rooms);
            let exterior = w
                .exterior_material
                .clone()
                .unwrap_or_else(|| doc.settings.default_exterior_material.clone());
            for (inside, a, b) in [
                (left_in, fp.start_left, fp.end_left),
                (right_in, fp.start_right, fp.end_right),
            ] {
                let area = (a.distance(b) * h - open).max(0.0);
                if inside {
                    add_mat(&w.material, "Wall finish, inside", area);
                } else {
                    add_mat(&exterior, "Wall finish, outside", area);
                }
            }
        }
        let mut net = 0.0;
        let mut gross = 0.0;
        for r in &rooms {
            net += r.geometry.net_area;
            gross += r.geometry.gross_area;
            add_mat(&r.floor_material, "Floor", r.geometry.net_area);
            rooms_out.push(RoomRow {
                level: level.name.clone(),
                name: r.name.clone(),
                kind: r.kind,
                net_area: r.geometry.net_area,
                gross_area: r.geometry.gross_area,
                perimeter: r.geometry.perimeter,
                length: r.geometry.size.x,
                width: r.geometry.size.y,
                height: level.height,
                floor: mat_name(&r.floor_material),
            });
        }
        if net > 0.0 {
            q.push(row(
                "Floors and ceilings",
                format!("Floor finishes, {}", level.name),
                net,
                "m²",
                "Net room area".into(),
            ));
            q.push(row(
                "Floors and ceilings",
                format!("Ceilings, {}", level.name),
                net,
                "m²",
                "Net room area".into(),
            ));
        }
        levels.push(LevelRow {
            name: level.name.clone(),
            elevation: level.elevation,
            height: level.height,
            rooms: rooms.len() as u32,
            net_area: net,
            gross_area: gross,
            exterior_walls: ext,
            interior_walls: int,
        });
        // Roofs: sloped surface areas by covering.
        for r in doc.roofs.values().filter(|r| r.level == level.id) {
            for el in roof_spec(doc, level, r).build() {
                if el.kind == ElementKind::Roof {
                    add_mat(&el.material, "Roof covering", tri_area_up(&el.mesh));
                }
            }
        }
    }
    for (k, name) in [(0, "Exterior walls"), (1, "Interior walls")] {
        if wall_len[k] > 0.0 {
            q.push(row(
                "Walls",
                format!("{name}, length"),
                wall_len[k],
                "m",
                "Along the centrelines".into(),
            ));
            q.push(row(
                "Walls",
                format!("{name}, area"),
                wall_area[k],
                "m²",
                "One side, openings deducted".into(),
            ));
            q.push(row(
                "Walls",
                format!("{name}, volume"),
                wall_vol[k],
                "m³",
                "Area × thickness".into(),
            ));
        }
    }
    for ((kind, size), n) in &openings {
        let name = ["Door", "Window", "Garage door", "Opening"][*kind as usize];
        q.push(row(
            "Doors and windows",
            format!("{name} {size}"),
            *n as f64,
            "pcs",
            String::new(),
        ));
    }
    let mut columns: BTreeMap<String, (u32, f64)> = BTreeMap::new();
    for c in doc.columns.values() {
        let Some(level) = doc.level(c.level) else {
            continue;
        };
        let h = c.height.unwrap_or(level.height);
        let a = hds_geometry::polygon::area(&hds_building::scene::column_outline(c));
        let e = columns.entry(mat_name(&c.material)).or_default();
        e.0 += 1;
        e.1 += a * h;
    }
    for (m, (n, v)) in columns {
        q.push(row(
            "Structure",
            format!("Columns ({m})"),
            n as f64,
            "pcs",
            format!("{v:.2} m³"),
        ));
    }
    for s in &snap.stairs {
        let name = doc
            .level(s.level)
            .map(|l| l.name.clone())
            .unwrap_or_default();
        q.push(row(
            "Structure",
            format!("Stair from {name}"),
            1.0,
            "pcs",
            format!(
                "{} risers × {}",
                s.risers,
                format_length(s.riser_height, unit)
            ),
        ));
    }
    for b in doc.balconies.values() {
        let kind = if b.kind == hds_core::BalconyKind::Terrace {
            "Terrace"
        } else {
            "Balcony"
        };
        q.push(row(
            "Structure",
            kind.into(),
            b.size.x * b.size.y,
            "m²",
            format_length(b.size.x, unit) + " × " + &format_length(b.size.y, unit),
        ));
        add_mat(&b.material, kind, b.size.x * b.size.y);
    }
    let mut fences: BTreeMap<String, f64> = BTreeMap::new();
    for f in doc.fences.values() {
        let len: f64 = f.points.windows(2).map(|w| w[0].distance(w[1])).sum();
        *fences
            .entry(format!(
                "{:?} fence, {} high",
                f.style,
                format_length(f.height, unit)
            ))
            .or_default() += len;
    }
    for (name, len) in fences {
        q.push(row("Site", name, len, "m", String::new()));
    }
    for st in doc.structures.values() {
        let kind = format!("{:?}", st.kind);
        q.push(row(
            "Site",
            kind,
            st.size.x * st.size.y,
            "m²",
            format_length(st.size.x, unit) + " × " + &format_length(st.size.y, unit),
        ));
    }
    let mut furniture: BTreeMap<String, u32> = BTreeMap::new();
    for f in doc.furniture.values() {
        *furniture.entry(f.name.clone()).or_default() += 1;
    }
    for (name, n) in &furniture {
        q.push(row(
            "Furniture and fittings",
            name.clone(),
            *n as f64,
            "pcs",
            String::new(),
        ));
    }
    let material_rows: Vec<MaterialRow> = materials
        .into_iter()
        .map(|((id, used), area)| MaterialRow {
            material: mat_name(&id),
            category: doc
                .materials
                .get(&id)
                .map(|m| m.category)
                .unwrap_or(MaterialCategory::Paint),
            used_for: used,
            area,
        })
        .collect();
    let count = |k: OpeningKind| doc.openings.values().filter(|o| o.kind == k).count() as u32;
    let totals = Totals {
        levels: doc.levels.len() as u32,
        rooms: rooms_out.len() as u32,
        net_area: levels.iter().map(|l| l.net_area).sum(),
        gross_area: levels.iter().map(|l| l.gross_area).sum(),
        doors: count(OpeningKind::Door) + count(OpeningKind::GarageDoor),
        windows: count(OpeningKind::Window),
        furniture: doc.furniture.len() as u32,
    };
    Report {
        project: doc.meta.name.clone(),
        description: doc.meta.description.clone(),
        unit,
        levels,
        rooms: rooms_out,
        quantities: q,
        materials: material_rows,
        totals,
    }
}

fn csv_field(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn csv(header: &[&str], rows: Vec<Vec<String>>) -> String {
    // A byte-order mark makes spreadsheet programs read UTF-8 (m², names).
    let mut out = String::from("\u{feff}");
    out.push_str(&header.join(","));
    out.push_str("\r\n");
    for r in rows {
        out.push_str(&r.iter().map(|f| csv_field(f)).collect::<Vec<_>>().join(","));
        out.push_str("\r\n");
    }
    out
}

fn num(v: f64) -> String {
    format!("{v:.2}")
}

/// Which table to write as CSV.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum ReportTable {
    Rooms,
    Quantities,
    Materials,
    Levels,
}

pub fn report_csv(r: &Report, table: ReportTable) -> String {
    match table {
        ReportTable::Rooms => csv(
            &[
                "Floor",
                "Room",
                "Net area (m²)",
                "Gross area (m²)",
                "Perimeter (m)",
                "Length (m)",
                "Width (m)",
                "Height (m)",
                "Floor finish",
            ],
            r.rooms
                .iter()
                .map(|x| {
                    vec![
                        x.level.clone(),
                        x.name.clone(),
                        num(x.net_area),
                        num(x.gross_area),
                        num(x.perimeter),
                        num(x.length),
                        num(x.width),
                        num(x.height),
                        x.floor.clone(),
                    ]
                })
                .collect(),
        ),
        ReportTable::Quantities => csv(
            &["Group", "Item", "Quantity", "Unit", "Note"],
            r.quantities
                .iter()
                .map(|x| {
                    vec![
                        x.group.clone(),
                        x.item.clone(),
                        if x.unit == "pcs" {
                            format!("{}", x.quantity as i64)
                        } else {
                            num(x.quantity)
                        },
                        x.unit.clone(),
                        x.note.clone(),
                    ]
                })
                .collect(),
        ),
        ReportTable::Materials => csv(
            &["Material", "Category", "Used for", "Area (m²)"],
            r.materials
                .iter()
                .map(|x| {
                    vec![
                        x.material.clone(),
                        format!("{:?}", x.category),
                        x.used_for.clone(),
                        num(x.area),
                    ]
                })
                .collect(),
        ),
        ReportTable::Levels => csv(
            &[
                "Floor",
                "Elevation (m)",
                "Height (m)",
                "Rooms",
                "Net area (m²)",
                "Gross area (m²)",
                "Exterior walls (m)",
                "Interior walls (m)",
            ],
            r.levels
                .iter()
                .map(|x| {
                    vec![
                        x.name.clone(),
                        num(x.elevation),
                        num(x.height),
                        x.rooms.to_string(),
                        num(x.net_area),
                        num(x.gross_area),
                        num(x.exterior_walls),
                        num(x.interior_walls),
                    ]
                })
                .collect(),
        ),
    }
}

/// Short facts for summary pages.
pub fn summary_lines(r: &Report) -> Vec<(String, String)> {
    vec![
        ("Floors".into(), r.totals.levels.to_string()),
        ("Rooms".into(), r.totals.rooms.to_string()),
        ("Net floor area".into(), format_area(r.totals.net_area)),
        (
            "Gross floor area (to wall centrelines)".into(),
            format_area(r.totals.gross_area),
        ),
        ("Doors".into(), r.totals.doors.to_string()),
        ("Windows".into(), r.totals.windows.to_string()),
        (
            "Furniture and fittings".into(),
            r.totals.furniture.to_string(),
        ),
    ]
}
