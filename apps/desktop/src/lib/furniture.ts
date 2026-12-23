/**
 * Furniture helpers for the editor: catalog lookup and search, and snapping
 * items against wall faces while placing or moving them.
 */
import { FURNITURE_CATALOG } from '../types/catalog.generated';
import type { CatalogItem, FurnitureCategory, FurnitureKind, Vec2, Wall } from '../types/model';
import { add, dot, normalize, scale, sub } from './vec';
import { snapToGrid } from './snap';
import { libraryEntry } from '../stores/library';
import type { AssetEntry } from '../types/model';

/** MIME type of furniture drags from the library (payload: the furniture kind). */
export const FURNITURE_MIME = 'application/x-hds-furniture';

export const CATALOG_BY_KIND = new Map<FurnitureKind, CatalogItem>(FURNITURE_CATALOG.map((c) => [c.kind, c]));

export const FURNITURE_CATEGORIES: { id: FurnitureCategory; label: string }[] = [
  { id: 'living', label: 'Living' },
  { id: 'bedroom', label: 'Bedroom' },
  { id: 'kitchen', label: 'Kitchen & dining' },
  { id: 'bathroom', label: 'Bathroom' },
  { id: 'lighting', label: 'Lighting' },
  { id: 'decor', label: 'Comfort & decor' },
  { id: 'outdoor', label: 'Outdoor' },
  { id: 'facade', label: 'Facade decoration' },
];

export function catalogItem(kind: FurnitureKind): CatalogItem {
  const c = CATALOG_BY_KIND.get(kind);
  if (!c) throw new Error(`Unknown furniture kind ${kind}`);
  return c;
}

/** Something that can be placed: a catalog kind or `asset:<library id>`. */
export type PlaceKey = FurnitureKind | `asset:${string}`;
export const assetKey = (id: string): PlaceKey => `asset:${id}`;
export const assetIdOf = (k: PlaceKey | null | undefined): string | null => (k && k.startsWith('asset:') ? k.slice(6) : null);

/** A library asset as a catalog-like item at its library size. */
export function assetItem(e: AssetEntry): CatalogItem {
  const [nw, nd] = e.nativeSize;
  const sx = nw > 1e-9 ? e.size[0] / nw : 1;
  const sy = nd > 1e-9 ? e.size[1] / nd : 1;
  const symbol = e.symbol.length ? e.symbol.map((poly) => poly.map(([x, y]) => [x * sx, y * sy] as [number, number])) : catalogItem('imported').symbol.map((poly) => poly.map(([x, y]) => [x * e.size[0], y * e.size[1]] as [number, number]));
  return { ...catalogItem('imported'), name: e.name, size: e.size, symbol, tags: e.tags.join(' ') };
}

/** Catalog item, or the library asset behind an `asset:` key. */
export function placeableItem(key: PlaceKey): CatalogItem {
  const id = assetIdOf(key);
  if (id === null) return catalogItem(key as FurnitureKind);
  const e = libraryEntry(id);
  return e ? assetItem(e) : catalogItem('imported');
}

/** Items matching every word of `query` (name, category, tags) in `category`. */
export function searchCatalog(query: string, category: FurnitureCategory | 'all' = 'all'): CatalogItem[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  return FURNITURE_CATALOG.filter((c) => {
    if (!c.listed) return false;
    if (category !== 'all' && c.category !== category) return false;
    const hay = `${c.name} ${c.category} ${c.tags}`.toLowerCase();
    return words.every((w) => hay.includes(w));
  });
}

/** Rotate a local plan point (clockwise on screen) and move it. */
export function placePoint(p: Vec2, center: Vec2, deg: number): Vec2 {
  const a = (deg * Math.PI) / 180;
  const c = Math.cos(a), s = Math.sin(a);
  return [center[0] + p[0] * c - p[1] * s, center[1] + p[0] * s + p[1] * c];
}

const norm360 = (d: number) => ((d % 360) + 360) % 360;
const angleDiff = (a: number, b: number) => {
  const d = Math.abs(norm360(a) - norm360(b));
  return Math.min(d, 360 - d);
};

export interface WallSnap {
  position: Vec2;
  rotation: number;
  wall: string;
}

/**
 * Push an item against the nearest wall face within `tolerance` of its back
 * (or side) edge, turning it to line up with the wall.
 *
 * - `backToWall`: new items turn their back to the wall (a sofa, a bed).
 * - `keep`: moved items keep their orientation relative to the wall and
 *   snap whichever edge is facing it.
 */
export function snapToWall(
  position: Vec2,
  rotation: number,
  size: [number, number],
  walls: Wall[],
  opts: { tolerance: number; orient: 'backToWall' | 'keep' },
): WallSnap | null {
  let best: (WallSnap & { gap: number }) | null = null;
  for (const w of walls) {
    const L = Math.hypot(w.end[0] - w.start[0], w.end[1] - w.start[1]);
    if (L < 1e-6) continue;
    const d = normalize(sub(w.end, w.start));
    const along = dot(sub(position, w.start), d);
    if (along < 0 || along > L) continue;
    for (const side of [1, -1]) {
      const n: Vec2 = [-d[1] * side, d[0] * side];
      const face = add(w.start, scale(n, w.thickness / 2));
      const offset = dot(sub(position, face), n);
      if (offset < -0.05) continue; // behind this face (inside or beyond the wall)
      // Facing the wall with the back: local +y (front) = n.
      const back = norm360((Math.atan2(-n[0], n[1]) * 180) / Math.PI);
      let rot = back;
      if (opts.orient === 'keep') {
        rot = [back, back + 90, back + 180, back + 270].map(norm360).reduce((a, b) => (angleDiff(b, rotation) < angleDiff(a, rotation) ? b : a));
      }
      const sideways = Math.round(angleDiff(rot, back) / 90) % 2 === 1;
      const half = (sideways ? size[0] : size[1]) / 2;
      const gap = Math.abs(offset - half);
      if (gap > opts.tolerance) continue;
      if (!best || gap < best.gap) {
        best = { position: add(position, scale(n, half - offset)), rotation: rot, wall: w.id, gap };
      }
    }
  }
  return best && { position: best.position, rotation: best.rotation, wall: best.wall };
}

/** Where a new catalog item goes. */
export interface Pose { kind: PlaceKey; position: Vec2; rotation: number }

/**
 * Pose of a catalog item dropped at `raw`: against the nearest wall face when
 * one is close (back to the wall), otherwise on the grid. `free` (Alt) skips
 * both. `minTolerance` widens the wall catch zone at low zoom.
 */
export function placementPose(kind: PlaceKey, raw: Vec2, walls: Wall[], opts: { free?: boolean; gridSize?: number | null; minTolerance?: number } = {}): Pose {
  const c = placeableItem(kind);
  if (!opts.free && c.mount !== 'ceiling') {
    const tolerance = Math.max(c.mount === 'wall' ? 0.6 : 0.3, opts.minTolerance ?? 0);
    const s = snapToWall(raw, 0, [c.size[0], c.size[1]], walls, { tolerance, orient: 'backToWall' });
    if (s) return { kind, position: s.position, rotation: s.rotation };
  }
  const position = !opts.free && opts.gridSize ? snapToGrid(raw, opts.gridSize) : raw;
  return { kind, position, rotation: 0 };
}
