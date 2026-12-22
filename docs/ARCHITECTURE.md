# Home Design Studio — Architecture

## Stack decisions
| Concern | Choice | Why |
|---|---|---|
| Desktop shell | **Tauri 2** (not Electron) | ~10 MB installers, Rust backend in-process, native dialogs. Electron is not used. |
| Model, geometry, files | **Rust** workspace (`crates/`) | Deterministic, testable, fast; one source of truth. |
| UI | React 19 + TypeScript + Zustand + Tailwind 4 | |
| 3D | Three.js via React Three Fiber + drei | |
| Project file | `.hds` = ZIP(`manifest.json`, `document.json`, `assets/`) | Versioned and self-contained, with migrations in `hds-project`. |

## Crates
- `hds-geometry`: polygons, ear-clipping, mesh builder, mitred wall joins, wall extrusion with openings.
- `hds-core`: `Document` model, typed `Command`s, transactions (`Editor` → `ChangeSet`), undo/redo.
- `hds-floorplan`: planar graph from wall centrelines → room detection (net/gross area, perimeter).
- `hds-building`: rooms + tags, scene specs, per-element content hashing, `Engine` session.
- `hds-project`: `.hds` save/load (atomic, `.bak`), autosave/recovery, recent projects.
- `apps/desktop/src-tauri`: IPC commands, autosave thread.

## 2D↔3D synchronisation
```
UI tool ──Command JSON──▶ Engine.execute ──▶ ChangeSet (before/after per entity)
                                     │
                      affected levels ▼
            rooms recomputed ─▶ element specs ─▶ hash diff ─▶ rebuild only changed meshes (rayon)
                                     │
UI ◀── Update { snapshot, scenePatch{upserts, removed} } ──┘
```
The 2D editor and the 3D view both render the same snapshot, and neither edits the model locally. Undo/redo replays change sets through the same path.

## Coordinates
Plan uses metres with +y pointing down the screen. 3D is Y-up: plan (x, y) at height h maps to (x, h, y).

## Known risks / remaining debt
- IPC sends meshes as JSON float arrays. Fine for houses; switch to binary (Tauri raw responses) for very large scenes.
- TS protocol types in `src/types/model.ts` are mirrored by hand; consider generating them (e.g. `ts-rs`).
- Room detection intersects all wall pairs (O(n²)); fine for houses, not for very large plans.
- Roofs are rectangles (centre/size/rotation). L- or T-shaped houses need one roof per wing; roofs do not intersect each other (no valleys) and are not trimmed against taller walls.
- Roofs belong to a floor and are not moved automatically when a floor is added on top; use "Other floor → Move" on the roof.
- The elevation view sorts walls and mesh triangles by depth (painter's algorithm). Odd overlaps (e.g. a wall exactly behind a railing post) can be drawn in the wrong order; there is no hidden-line removal.
- macOS opens files from Finder through `RunEvent::Opened`, which is not handled yet; command-line paths work on all platforms.

## Geometry notes
- Floors, slabs and ceilings are `room − cuts`, where cuts are islands (free-standing wall loops) and stairwells. Subtraction triangulates both polygons and clips convex pieces (`polygon::subtract_polygons`), so cuts may be concave, may touch walls and may overhang the room.
- Roofs (`hds-geometry::roof`) are built in a local frame where h = 0 is the wall top at the outer wall face. The underside of every plane passes through that line (the roof rests on the walls); the covering is extruded upwards by a uniform vertical drop `t / cos(pitch)` so hips, ridges and mansard breaks meet without steps. The mesh is then rotated/translated to the floor's wall top. Gable/shed infill walls fill exactly the triangle under the roof underside.
- Balcony railings run along every slab edge whose ¼, ½ and ¾ points are not within half a wall thickness (+6 cm) of a wall on the same floor; posts ≤ 1.2 m apart plus top and mid rails.
- Facade styles (`hds-core::styles`) are data only: applying one sets project settings (outside finish, frames, doors) and optionally each roof's shape/pitch/overhang/covering in a single undoable command, adding any missing built-in materials to older projects.
- Each wall is one spec group producing three meshes (core, left face, right face); groups are hashed for incremental updates.
