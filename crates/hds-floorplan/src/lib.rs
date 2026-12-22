//! Automatic room detection.
//!
//! Walls are treated as centreline segments. All crossings, T-junctions and
//! collinear overlaps are resolved into a planar graph; dangling edges are
//! pruned; bounded faces of the graph are rooms. Each room reports both its
//! centreline polygon and its net (inner face of wall) polygon.
use hds_geometry::DVec2;
use hds_geometry::polygon;
use hds_geometry::segment::{point_segment_distance, project_param, segment_intersection};
use serde::{Deserialize, Serialize};

/// Merge distance for graph nodes (0.1 mm).
const NODE_EPS: f64 = 1e-4;
/// Faces smaller than this (m²) are treated as slivers.
const MIN_ROOM_AREA: f64 = 0.05;

#[derive(Debug, Clone, Copy)]
pub struct Segment {
    pub a: DVec2,
    pub b: DVec2,
    pub thickness: f64,
    /// Caller-defined index (e.g. into a wall list).
    pub source: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedRoom {
    /// Centreline boundary, counter-clockwise (math orientation), simplified.
    pub boundary: Vec<DVec2>,
    /// Net floor polygon bounded by the inner wall faces.
    pub inner: Vec<DVec2>,
    pub gross_area: f64,
    pub net_area: f64,
    /// Perimeter of the net polygon.
    pub perimeter: f64,
    /// Axis-aligned extents of the net polygon (length along x, width along y).
    pub size: DVec2,
    /// A point inside the room (label anchor).
    pub interior_point: DVec2,
    /// Sources (wall indices) bounding this room, deduplicated.
    pub sources: Vec<usize>,
}

struct Graph {
    nodes: Vec<DVec2>,
    /// Undirected edges (u, v, thickness, source).
    edges: Vec<(usize, usize, f64, usize)>,
}

fn node_index(nodes: &mut Vec<DVec2>, p: DVec2) -> usize {
    if let Some(i) = nodes.iter().position(|q| q.distance(p) <= NODE_EPS) {
        return i;
    }
    nodes.push(p);
    nodes.len() - 1
}

fn build_graph(segs: &[Segment]) -> Graph {
    let mut nodes = Vec::new();
    let mut edges: Vec<(usize, usize, f64, usize)> = Vec::new();
    for (i, s) in segs.iter().enumerate() {
        if s.a.distance(s.b) < NODE_EPS {
            continue;
        }
        let mut ts = vec![0.0, 1.0];
        for (j, o) in segs.iter().enumerate() {
            if i == j {
                continue;
            }
            if let Some((t, _)) = segment_intersection(s.a, s.b, o.a, o.b, NODE_EPS) {
                ts.push(t);
            }
            // Collinear overlaps / touching endpoints.
            for p in [o.a, o.b] {
                if point_segment_distance(p, s.a, s.b) <= NODE_EPS {
                    ts.push(project_param(p, s.a, s.b));
                }
            }
        }
        ts.sort_by(|x, y| x.partial_cmp(y).unwrap());
        let pts: Vec<usize> = ts.iter().map(|t| node_index(&mut nodes, s.a + (s.b - s.a) * *t)).collect();
        for w in pts.windows(2) {
            let (u, v) = (w[0].min(w[1]), w[0].max(w[1]));
            if u == v {
                continue;
            }
            match edges.iter_mut().find(|e| e.0 == u && e.1 == v) {
                Some(e) => e.2 = e.2.max(s.thickness),
                None => edges.push((u, v, s.thickness, s.source)),
            }
        }
    }
    Graph { nodes, edges }
}

fn prune_dangling(g: &mut Graph) {
    loop {
        let mut deg = vec![0usize; g.nodes.len()];
        for e in &g.edges {
            deg[e.0] += 1;
            deg[e.1] += 1;
        }
        let before = g.edges.len();
        g.edges.retain(|e| deg[e.0] > 1 && deg[e.1] > 1);
        if g.edges.len() == before {
            break;
        }
    }
}

/// Detect enclosed rooms formed by the given wall centrelines.
pub fn detect_rooms(segs: &[Segment]) -> Vec<DetectedRoom> {
    let mut g = build_graph(segs);
    prune_dangling(&mut g);
    let n = g.nodes.len();
    // Adjacency sorted by angle: (neighbour, edge index).
    let mut adj: Vec<Vec<(usize, usize)>> = vec![Vec::new(); n];
    for (k, e) in g.edges.iter().enumerate() {
        adj[e.0].push((e.1, k));
        adj[e.1].push((e.0, k));
    }
    for (u, list) in adj.iter_mut().enumerate() {
        let p = g.nodes[u];
        list.sort_by(|a, b| {
            let da = g.nodes[a.0] - p;
            let db = g.nodes[b.0] - p;
            da.y.atan2(da.x).partial_cmp(&db.y.atan2(db.x)).unwrap()
        });
    }
    let mut visited = std::collections::HashSet::new();
    let mut rooms = Vec::new();
    for e in &g.edges {
        for (s, t) in [(e.0, e.1), (e.1, e.0)] {
            if visited.contains(&(s, t)) {
                continue;
            }
            let mut face: Vec<usize> = Vec::new();
            let mut face_edges: Vec<usize> = Vec::new();
            let (mut u, mut v) = (s, t);
            let mut guard = 0;
            loop {
                visited.insert((u, v));
                face.push(u);
                let list = &adj[v];
                let idx = list.iter().position(|x| x.0 == u).unwrap();
                face_edges.push(list[idx].1);
                let next = list[(idx + list.len() - 1) % list.len()].0;
                u = v;
                v = next;
                guard += 1;
                if (u, v) == (s, t) || guard > g.edges.len() * 2 + 2 {
                    break;
                }
            }
            let poly: Vec<DVec2> = face.iter().map(|&i| g.nodes[i]).collect();
            let gross = polygon::signed_area(&poly);
            if gross < MIN_ROOM_AREA {
                continue; // outer face (negative) or sliver
            }
            let offsets: Vec<f64> = face_edges.iter().map(|&k| g.edges[k].2 * 0.5).collect();
            let inner = polygon::inset_per_edge(&poly, &offsets).unwrap_or_else(|| poly.clone());
            let inner = polygon::simplify(&inner, 1e-6);
            let boundary = polygon::simplify(&poly, 1e-6);
            let (min, max) = polygon::bbox(&inner);
            let mut sources: Vec<usize> = face_edges.iter().map(|&k| g.edges[k].3).collect();
            sources.sort_unstable();
            sources.dedup();
            rooms.push(DetectedRoom {
                net_area: polygon::area(&inner),
                perimeter: polygon::perimeter(&inner),
                size: max - min,
                interior_point: polygon::interior_point(&inner),
                gross_area: gross,
                boundary,
                inner,
                sources,
            });
        }
    }
    rooms
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(a: (f64, f64), b: (f64, f64), t: f64) -> Segment {
        Segment { a: DVec2::new(a.0, a.1), b: DVec2::new(b.0, b.1), thickness: t, source: 0 }
    }

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64, t: f64) -> Vec<Segment> {
        vec![s((x0, y0), (x1, y0), t), s((x1, y0), (x1, y1), t), s((x1, y1), (x0, y1), t), s((x0, y1), (x0, y0), t)]
    }

    #[test]
    fn single_room() {
        let rooms = detect_rooms(&rect(0.0, 0.0, 5.0, 4.0, 0.2));
        assert_eq!(rooms.len(), 1);
        let r = &rooms[0];
        assert!((r.gross_area - 20.0).abs() < 1e-9);
        assert!((r.net_area - 4.8 * 3.8).abs() < 1e-9);
        assert!((r.perimeter - 2.0 * (4.8 + 3.8)).abs() < 1e-9);
        assert_eq!(r.boundary.len(), 4);
    }

    #[test]
    fn partition_by_t_junction_wall() {
        // A 6x4 box split by an interior wall from top to bottom (T-junctions).
        let mut segs = rect(0.0, 0.0, 6.0, 4.0, 0.0);
        segs.push(s((2.0, 0.0), (2.0, 4.0), 0.0));
        let mut areas: Vec<f64> = detect_rooms(&segs).iter().map(|r| r.gross_area).collect();
        areas.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert_eq!(areas.len(), 2);
        assert!((areas[0] - 8.0).abs() < 1e-9 && (areas[1] - 16.0).abs() < 1e-9);
    }

    #[test]
    fn crossing_walls_make_four_rooms() {
        let mut segs = rect(0.0, 0.0, 4.0, 4.0, 0.0);
        segs.push(s((2.0, -1.0), (2.0, 5.0), 0.0)); // overshoots both sides
        segs.push(s((0.0, 2.0), (4.0, 2.0), 0.0));
        let rooms = detect_rooms(&segs);
        assert_eq!(rooms.len(), 4);
        assert!(rooms.iter().all(|r| (r.gross_area - 4.0).abs() < 1e-9));
    }

    #[test]
    fn open_shape_has_no_room() {
        let segs = vec![s((0.0, 0.0), (4.0, 0.0), 0.1), s((4.0, 0.0), (4.0, 4.0), 0.1), s((4.0, 4.0), (0.0, 4.0), 0.1)];
        assert!(detect_rooms(&segs).is_empty());
    }

    #[test]
    fn l_shaped_room() {
        let pts = [(0.0, 0.0), (6.0, 0.0), (6.0, 3.0), (3.0, 3.0), (3.0, 6.0), (0.0, 6.0)];
        let segs: Vec<Segment> = (0..6).map(|i| s(pts[i], pts[(i + 1) % 6], 0.0)).collect();
        let rooms = detect_rooms(&segs);
        assert_eq!(rooms.len(), 1);
        assert!((rooms[0].gross_area - 27.0).abs() < 1e-9);
    }

    #[test]
    fn wall_split_by_collinear_pieces() {
        // Bottom edge made of two collinear walls.
        let segs = vec![
            s((0.0, 0.0), (2.0, 0.0), 0.1), s((2.0, 0.0), (4.0, 0.0), 0.1),
            s((4.0, 0.0), (4.0, 3.0), 0.1), s((4.0, 3.0), (0.0, 3.0), 0.1), s((0.0, 3.0), (0.0, 0.0), 0.1),
        ];
        let rooms = detect_rooms(&segs);
        assert_eq!(rooms.len(), 1);
        assert_eq!(rooms[0].boundary.len(), 4);
        assert!((rooms[0].net_area - 3.9 * 2.9).abs() < 1e-9);
    }
}
