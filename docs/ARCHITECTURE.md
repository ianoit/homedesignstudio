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

## Geometry notes
- Floors, slabs and ceilings are `room − cuts`, where cuts are islands (free-standing wall loops) and stairwells. Subtraction triangulates both polygons and clips convex pieces (`polygon::subtract_polygons`), so cuts may be concave, may touch walls and may overhang the room.
- Each wall is one spec group producing three meshes (core, left face, right face); groups are hashed for incremental updates.
