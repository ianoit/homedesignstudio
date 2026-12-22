//! Room derivation per level.
use hds_core::{Document, LevelId, RoomKind, RoomTagId, WallId};
use hds_floorplan::{detect_rooms, DetectedRoom, Segment};
use hds_geometry::{polygon, DVec2};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct Room {
    /// Stable key for selection: tag id when tagged, otherwise geometric.
    pub key: String,
    pub level: LevelId,
    pub tag: Option<RoomTagId>,
    pub name: String,
    pub kind: RoomKind,
    pub floor_material: String,
    pub walls: Vec<WallId>,
    #[serde(flatten)]
    pub geometry: DetectedRoom,
}

pub fn rooms_for_level(doc: &Document, level: LevelId) -> Vec<Room> {
    let walls: Vec<_> = doc.walls_on(level).collect();
    let segs: Vec<Segment> = walls
        .iter()
        .enumerate()
        .map(|(i, w)| Segment {
            a: w.start,
            b: w.end,
            thickness: w.thickness,
            source: i,
        })
        .collect();
    let mut detected = detect_rooms(&segs);
    // Deterministic order: by interior point (top-left first).
    detected.sort_by(|a, b| {
        (a.interior_point.y, a.interior_point.x)
            .partial_cmp(&(b.interior_point.y, b.interior_point.x))
            .unwrap()
    });
    let tags: Vec<_> = doc
        .room_tags
        .values()
        .filter(|t| t.level == level)
        .collect();
    // Each tag belongs to the smallest room containing its anchor (islands
    // are excluded from their host room).
    let inside = |g: &DetectedRoom, p: DVec2| {
        polygon::contains_point(&g.boundary, p)
            && !g.holes.iter().any(|h| polygon::contains_point(h, p))
    };
    let owner: Vec<Option<usize>> = tags
        .iter()
        .map(|t| {
            detected
                .iter()
                .enumerate()
                .filter(|(_, g)| inside(g, t.anchor))
                .min_by(|a, b| a.1.gross_area.partial_cmp(&b.1.gross_area).unwrap())
                .map(|(i, _)| i)
        })
        .collect();
    let mut generic_count = 0;
    detected
        .into_iter()
        .enumerate()
        .map(|(i, g)| {
            let tag = tags
                .iter()
                .zip(&owner)
                .find(|(_, o)| **o == Some(i))
                .map(|(t, _)| *t);
            let kind = tag.map_or(RoomKind::Generic, |t| t.kind);
            let name = match tag {
                Some(t) => t.name.clone(),
                None => {
                    generic_count += 1;
                    format!("Room {generic_count}")
                }
            };
            let floor_material = tag
                .and_then(|t| t.floor_material.clone())
                .unwrap_or_else(|| kind.default_floor_material().to_string());
            let key = match tag {
                Some(t) => format!("tag:{}", t.id),
                None => geometric_key(level, g.interior_point),
            };
            Room {
                key,
                level,
                tag: tag.map(|t| t.id),
                name,
                kind,
                floor_material,
                walls: g.sources.iter().map(|&i| walls[i].id).collect(),
                geometry: g,
            }
        })
        .collect()
}

fn geometric_key(level: LevelId, p: DVec2) -> String {
    format!("geo:{level}:{:.2}:{:.2}", p.x, p.y)
}
