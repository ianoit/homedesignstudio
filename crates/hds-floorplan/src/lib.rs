//! Automatic room detection.
//!
//! Walls are treated as centreline segments. All crossings, T-junctions and
//! collinear overlaps are resolved into a planar graph; dangling edges are
//! pruned; bounded faces of the graph are rooms. Each room reports both its
//! centreline polygon and its net (inner face of wall) polygon.
use hds_geometry::polygon;
use hds_geometry::segment::{point_segment_distance, project_param, segment_intersection};
use hds_geometry::DVec2;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct DetectedRoom {
    /// Centreline boundary, counter-clockwise (math orientation), simplified.
    #[ts(as = "Vec<[f64; 2]>")]
    pub boundary: Vec<DVec2>,
    /// Net floor polygon bounded by the inner wall faces.
    #[ts(as = "Vec<[f64; 2]>")]
    pub inner: Vec<DVec2>,
    pub gross_area: f64,
    pub net_area: f64,
    /// Perimeter of the net polygon.
    pub perimeter: f64,
    /// Axis-aligned extents of the net polygon (length along x, width along y).
    #[ts(as = "[f64; 2]")]
    pub size: DVec2,
    /// A point inside the room (label anchor).
    #[ts(as = "[f64; 2]")]
    pub interior_point: DVec2,
    /// Sources (wall indices) bounding this room, deduplicated.
    pub sources: Vec<usize>,
    /// Free-standing wall loops inside the room (centreline outlines).
    #[serde(default)]
    #[ts(as = "Vec<Vec<[f64; 2]>>")]
    pub holes: Vec<Vec<DVec2>>,
    /// The same islands measured to the outer face of their walls.
    #[serde(default)]
    #[ts(as = "Vec<Vec<[f64; 2]>>")]
    pub inner_holes: Vec<Vec<DVec2>>,
}

struct Graph {
    nodes: Vec<DVec2>,
    /// Undirected edges (u, v, thickness, source).
    edges: Vec<(usize, usize, f64, usize)>,
}

/// Node lookup with merge distance `NODE_EPS`, hashed on a grid of cells
/// `NODE_EPS` wide (a match can only be in the 3×3 neighbouring cells).
#[derive(Default)]
struct NodeIndex {
    nodes: Vec<DVec2>,
    cells: HashMap<(i64, i64), Vec<usize>>,
}

impl NodeIndex {
    fn cell(p: DVec2) -> (i64, i64) {
        (
            (p.x / NODE_EPS).floor() as i64,
            (p.y / NODE_EPS).floor() as i64,
        )
    }
    fn get_or_insert(&mut self, p: DVec2) -> usize {
        let (cx, cy) = Self::cell(p);
        for dx in -1..=1 {
            for dy in -1..=1 {
                if let Some(list) = self.cells.get(&(cx + dx, cy + dy)) {
                    if let Some(&i) = list
                        .iter()
                        .find(|&&i| self.nodes[i].distance(p) <= NODE_EPS)
                    {
                        return i;
                    }
                }
            }
        }
        self.nodes.push(p);
        let i = self.nodes.len() - 1;
        self.cells.entry((cx, cy)).or_default().push(i);
        i
    }
}

/// Uniform grid over segment bounding boxes, so each segment is only tested
/// against segments sharing a cell (near-linear for typical plans).
struct SegmentGrid {
    size: f64,
    cells: HashMap<(i64, i64), Vec<usize>>,
}

impl SegmentGrid {
    fn new(segs: &[Segment]) -> Self {
        // Cell size from the average segment length keeps buckets small.
        let avg = segs.iter().map(|s| s.a.distance(s.b)).sum::<f64>() / segs.len().max(1) as f64;
        let mut g = SegmentGrid {
            size: avg.max(0.5),
            cells: HashMap::new(),
        };
        for (i, s) in segs.iter().enumerate() {
            for c in g.covered(s) {
                g.cells.entry(c).or_default().push(i);
            }
        }
        g
    }
    fn covered(&self, s: &Segment) -> impl Iterator<Item = (i64, i64)> {
        let lo = s.a.min(s.b) - DVec2::splat(NODE_EPS * 2.0);
        let hi = s.a.max(s.b) + DVec2::splat(NODE_EPS * 2.0);
        let (x0, y0) = (
            (lo.x / self.size).floor() as i64,
            (lo.y / self.size).floor() as i64,
        );
        let (x1, y1) = (
            (hi.x / self.size).floor() as i64,
            (hi.y / self.size).floor() as i64,
        );
        (x0..=x1).flat_map(move |x| (y0..=y1).map(move |y| (x, y)))
    }
    /// Indices of segments that may touch `segs[i]`, sorted and unique.
    fn candidates(&self, segs: &[Segment], i: usize) -> Vec<usize> {
        let mut out: Vec<usize> = self
            .covered(&segs[i])
            .filter_map(|c| self.cells.get(&c))
            .flatten()
            .copied()
            .filter(|&j| j != i)
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }
}

fn build_graph(segs: &[Segment]) -> Graph {
    let mut index = NodeIndex::default();
    let mut edges: Vec<(usize, usize, f64, usize)> = Vec::new();
    let mut edge_ids: HashMap<(usize, usize), usize> = HashMap::new();
    let grid = SegmentGrid::new(segs);
    for (i, s) in segs.iter().enumerate() {
        if s.a.distance(s.b) < NODE_EPS {
            continue;
        }
        let mut ts = vec![0.0, 1.0];
        for j in grid.candidates(segs, i) {
            let o = &segs[j];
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
        let pts: Vec<usize> = ts
            .iter()
            .map(|t| index.get_or_insert(s.a + (s.b - s.a) * *t))
            .collect();
        for w in pts.windows(2) {
            let (u, v) = (w[0].min(w[1]), w[0].max(w[1]));
            if u == v {
                continue;
            }
            match edge_ids.get(&(u, v)) {
                Some(&k) => edges[k].2 = edges[k].2.max(s.thickness),
                None => {
                    edge_ids.insert((u, v), edges.len());
                    edges.push((u, v, s.thickness, s.source));
                }
            }
        }
    }
    Graph {
        nodes: index.nodes,
        edges,
    }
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

struct Face {
    comp: usize,
    area: f64,
    poly: Vec<DVec2>,
    edges: Vec<usize>,
}

/// Planar faces of the wall graph plus, for each positive face, the indices
/// of the negative faces (outer outlines of other components) inside it.
struct Analysis {
    g: Graph,
    faces: Vec<Face>,
    islands: Vec<Vec<usize>>,
}

fn analyse(segs: &[Segment]) -> Analysis {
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
    // Connected components, so islands can be matched to their host room.
    let mut parent: Vec<usize> = (0..n).collect();
    fn find(p: &mut [usize], x: usize) -> usize {
        let mut r = x;
        while p[r] != r {
            r = p[r];
        }
        let mut c = x;
        while p[c] != r {
            let nx = p[c];
            p[c] = r;
            c = nx;
        }
        r
    }
    for e in &g.edges {
        let (a, b) = (find(&mut parent, e.0), find(&mut parent, e.1));
        parent[a] = b;
    }
    let mut faces: Vec<Face> = Vec::new();
    let mut visited = std::collections::HashSet::new();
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
            let area = polygon::signed_area(&poly);
            if area.abs() < MIN_ROOM_AREA {
                continue;
            }
            faces.push(Face {
                comp: find(&mut parent, s),
                area,
                poly,
                edges: face_edges,
            });
        }
    }
    // Each negative face is the outer outline of a component. If it sits
    // inside a room of another component, it is an island of that room.
    let mut islands: Vec<Vec<usize>> = vec![Vec::new(); faces.len()];
    for (k, f) in faces.iter().enumerate().filter(|(_, f)| f.area < 0.0) {
        let probe = f.poly[0];
        let host = faces
            .iter()
            .enumerate()
            .filter(|(_, h)| {
                h.area > 0.0 && h.comp != f.comp && polygon::contains_point(&h.poly, probe)
            })
            .min_by(|a, b| a.1.area.partial_cmp(&b.1.area).unwrap())
            .map(|(i, _)| i);
        if let Some(h) = host {
            islands[h].push(k);
        }
    }
    Analysis { g, faces, islands }
}

/// Outer outlines of the building(s), measured to the outer face of the
/// walls, counter-clockwise and simplified. Wall loops standing inside a room
/// of another loop (islands) are not buildings and are skipped. Largest first.
pub fn outer_outlines(segs: &[Segment]) -> Vec<Vec<DVec2>> {
    let Analysis { g, faces, islands } = analyse(segs);
    let island: std::collections::HashSet<usize> = islands.iter().flatten().copied().collect();
    let mut out: Vec<Vec<DVec2>> = faces
        .iter()
        .enumerate()
        .filter(|(k, f)| f.area < 0.0 && !island.contains(k))
        .map(|(_, f)| {
            let grow: Vec<f64> = f.edges.iter().map(|&e| g.edges[e].2 * 0.5).collect();
            let mut p = polygon::offset_per_edge(&f.poly, &grow).unwrap_or_else(|| f.poly.clone());
            if polygon::signed_area(&p) < 0.0 {
                p.reverse();
            }
            polygon::simplify(&p, 1e-6)
        })
        .collect();
    out.sort_by(|a, b| polygon::area(b).partial_cmp(&polygon::area(a)).unwrap());
    out
}

/// Detect enclosed rooms formed by the given wall centrelines.
pub fn detect_rooms(segs: &[Segment]) -> Vec<DetectedRoom> {
    let Analysis { g, faces, islands } = analyse(segs);
    let mut rooms = Vec::new();
    for (k, f) in faces.iter().enumerate().filter(|(_, f)| f.area > 0.0) {
        let offsets: Vec<f64> = f.edges.iter().map(|&e| g.edges[e].2 * 0.5).collect();
        let inner = polygon::inset_per_edge(&f.poly, &offsets).unwrap_or_else(|| f.poly.clone());
        let inner = polygon::simplify(&inner, 1e-6);
        let boundary = polygon::simplify(&f.poly, 1e-6);
        let mut holes = Vec::new();
        let mut inner_holes = Vec::new();
        for &i in &islands[k] {
            let isl = &faces[i];
            let grow: Vec<f64> = isl.edges.iter().map(|&e| g.edges[e].2 * 0.5).collect();
            let grown =
                polygon::offset_per_edge(&isl.poly, &grow).unwrap_or_else(|| isl.poly.clone());
            holes.push(polygon::simplify(&isl.poly, 1e-6));
            inner_holes.push(polygon::simplify(&grown, 1e-6));
        }
        let hole_gross: f64 = holes.iter().map(|h| polygon::area(h)).sum();
        let hole_net: f64 = inner_holes.iter().map(|h| polygon::area(h)).sum();
        let hole_perim: f64 = inner_holes.iter().map(|h| polygon::perimeter(h)).sum();
        let (min, max) = polygon::bbox(&inner);
        let mut sources: Vec<usize> = f
            .edges
            .iter()
            .chain(islands[k].iter().flat_map(|&i| faces[i].edges.iter()))
            .map(|&e| g.edges[e].3)
            .collect();
        sources.sort_unstable();
        sources.dedup();
        // Label point: inside the floor and outside every island.
        let mut label = polygon::interior_point(&inner);
        if inner_holes
            .iter()
            .any(|h| polygon::contains_point(h, label))
        {
            let pieces = polygon::subtract_polygons(&inner, &inner_holes);
            if let Some(big) = pieces
                .iter()
                .max_by(|a, b| polygon::area(a).partial_cmp(&polygon::area(b)).unwrap())
            {
                label = polygon::centroid(big);
            }
        }
        rooms.push(DetectedRoom {
            net_area: polygon::area(&inner) - hole_net,
            perimeter: polygon::perimeter(&inner) + hole_perim,
            size: max - min,
            interior_point: label,
            gross_area: f.area - hole_gross,
            boundary,
            inner,
            sources,
            holes,
            inner_holes,
        });
    }
    rooms
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(a: (f64, f64), b: (f64, f64), t: f64) -> Segment {
        Segment {
            a: DVec2::new(a.0, a.1),
            b: DVec2::new(b.0, b.1),
            thickness: t,
            source: 0,
        }
    }

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64, t: f64) -> Vec<Segment> {
        vec![
            s((x0, y0), (x1, y0), t),
            s((x1, y0), (x1, y1), t),
            s((x1, y1), (x0, y1), t),
            s((x0, y1), (x0, y0), t),
        ]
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
        let segs = vec![
            s((0.0, 0.0), (4.0, 0.0), 0.1),
            s((4.0, 0.0), (4.0, 4.0), 0.1),
            s((4.0, 4.0), (0.0, 4.0), 0.1),
        ];
        assert!(detect_rooms(&segs).is_empty());
    }

    #[test]
    fn l_shaped_room() {
        let pts = [
            (0.0, 0.0),
            (6.0, 0.0),
            (6.0, 3.0),
            (3.0, 3.0),
            (3.0, 6.0),
            (0.0, 6.0),
        ];
        let segs: Vec<Segment> = (0..6).map(|i| s(pts[i], pts[(i + 1) % 6], 0.0)).collect();
        let rooms = detect_rooms(&segs);
        assert_eq!(rooms.len(), 1);
        assert!((rooms[0].gross_area - 27.0).abs() < 1e-9);
    }

    #[test]
    fn island_inside_room_is_subtracted() {
        // 8x8 room with a free-standing 2x2 closet (walls 0.2 thick).
        let mut segs = rect(0.0, 0.0, 8.0, 8.0, 0.2);
        segs.extend(rect(3.0, 3.0, 5.0, 5.0, 0.2));
        let mut rooms = detect_rooms(&segs);
        rooms.sort_by(|a, b| a.gross_area.partial_cmp(&b.gross_area).unwrap());
        assert_eq!(rooms.len(), 2);
        let (closet, big) = (&rooms[0], &rooms[1]);
        assert!((closet.gross_area - 4.0).abs() < 1e-9);
        assert_eq!(big.holes.len(), 1);
        assert!((big.gross_area - 60.0).abs() < 1e-9);
        assert!(
            (big.net_area - (7.8 * 7.8 - 2.2 * 2.2)).abs() < 1e-9,
            "{}",
            big.net_area
        );
        assert!(!polygon::contains_point(
            &big.inner_holes[0],
            big.interior_point
        ));
    }

    #[test]
    fn wall_split_by_collinear_pieces() {
        // Bottom edge made of two collinear walls.
        let segs = vec![
            s((0.0, 0.0), (2.0, 0.0), 0.1),
            s((2.0, 0.0), (4.0, 0.0), 0.1),
            s((4.0, 0.0), (4.0, 3.0), 0.1),
            s((4.0, 3.0), (0.0, 3.0), 0.1),
            s((0.0, 3.0), (0.0, 0.0), 0.1),
        ];
        let rooms = detect_rooms(&segs);
        assert_eq!(rooms.len(), 1);
        assert_eq!(rooms[0].boundary.len(), 4);
        assert!((rooms[0].net_area - 3.9 * 2.9).abs() < 1e-9);
    }

    #[test]
    fn large_grid_of_rooms_is_fast_and_exact() {
        // 30 x 30 rooms of 3 x 3 m drawn as long walls crossing each other,
        // which forces all crossings to be found (1 800 crossing wall pairs).
        let n = 30;
        let mut segs = Vec::new();
        for i in 0..=n {
            let c = i as f64 * 3.0;
            segs.push(s((0.0, c), (n as f64 * 3.0, c), 0.1));
            segs.push(s((c, 0.0), (c, n as f64 * 3.0), 0.1));
        }
        let t = std::time::Instant::now();
        let rooms = detect_rooms(&segs);
        let elapsed = t.elapsed();
        assert_eq!(rooms.len(), n * n);
        assert!(rooms.iter().all(|r| (r.gross_area - 9.0).abs() < 1e-6));
        // Generous bound for unoptimised test builds; the quadratic version
        // needed several seconds here.
        assert!(elapsed.as_secs_f64() < 3.0, "{elapsed:?}");
    }

    #[test]
    fn many_short_walls_are_indexed() {
        // 2 000 collinear pieces forming one long room outline.
        let mut segs = Vec::new();
        for i in 0..1000 {
            let x = i as f64 * 0.1;
            segs.push(s((x, 0.0), (x + 0.1, 0.0), 0.1));
            segs.push(s((x + 0.1, 5.0), (x, 5.0), 0.1));
        }
        segs.push(s((100.0, 0.0), (100.0, 5.0), 0.1));
        segs.push(s((0.0, 5.0), (0.0, 0.0), 0.1));
        let rooms = detect_rooms(&segs);
        assert_eq!(rooms.len(), 1);
        assert!((rooms[0].gross_area - 500.0).abs() < 1e-6);
    }

    #[test]
    fn outer_outline_of_l_shaped_house_is_at_outer_wall_faces() {
        // L-shape: 10 x 4 plus 4 x 6 wing, with an inner partition.
        let pts = [
            (0.0, 0.0),
            (10.0, 0.0),
            (10.0, 4.0),
            (4.0, 4.0),
            (4.0, 10.0),
            (0.0, 10.0),
        ];
        let mut segs: Vec<Segment> = (0..6).map(|i| s(pts[i], pts[(i + 1) % 6], 0.2)).collect();
        segs.push(s((0.0, 4.0), (4.0, 4.0), 0.1));
        let out = outer_outlines(&segs);
        assert_eq!(out.len(), 1);
        let o = &out[0];
        assert_eq!(o.len(), 6);
        assert!(polygon::signed_area(o) > 0.0);
        // Area of the L grown by 0.1 on every side.
        let expected = 10.2 * 4.2 + 4.2 * 6.0;
        assert!(
            (polygon::area(o) - expected).abs() < 1e-9,
            "{}",
            polygon::area(o)
        );
    }

    #[test]
    fn island_loops_are_not_outlines() {
        let mut segs = rect(0.0, 0.0, 10.0, 10.0, 0.2);
        segs.extend(rect(4.0, 4.0, 5.0, 5.0, 0.1));
        assert_eq!(outer_outlines(&segs).len(), 1);
        // A separate garage is its own outline.
        segs.extend(rect(12.0, 0.0, 15.0, 3.0, 0.2));
        let out = outer_outlines(&segs);
        assert_eq!(out.len(), 2);
        assert!(polygon::area(&out[0]) > polygon::area(&out[1]));
    }
}
