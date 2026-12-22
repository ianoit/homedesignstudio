/** Pure snapping logic for the 2D plan editor (unit tested). */
import type { Vec2, Wall } from '../types/model';
import { add, dist, distToSegment, lerp, projectT, scale, sub } from './vec';

export type SnapKind = 'endpoint' | 'midpoint' | 'wall' | 'angle' | 'grid' | 'none';

export interface SnapOptions {
  grid: boolean;
  endpoints: boolean;
  angle: boolean;
  gridSize: number;
  /** Screen pixels per metre (tolerances are in pixels). */
  pxPerM: number;
  /** Angle increment in degrees for angle snapping. */
  angleStep?: number;
}

export interface SnapResult {
  point: Vec2;
  kind: SnapKind;
  /** Wall the point lies on, if any. */
  wallId?: string;
}

const ENDPOINT_PX = 12;
const WALL_PX = 8;

export function snapToGrid(p: Vec2, g: number): Vec2 {
  const clean = (v: number) => Number((Math.round(v / g) * g).toFixed(9));
  return [clean(p[0]), clean(p[1])];
}

/**
 * Snap `raw` given existing walls and an optional anchor `from` (the previous
 * point of the wall being drawn). Priority: endpoint > midpoint > on-wall >
 * angle (+grid length) > grid.
 */
export function snapPoint(raw: Vec2, walls: Wall[], opts: SnapOptions, from?: Vec2): SnapResult {
  const tolE = ENDPOINT_PX / opts.pxPerM;
  const tolW = WALL_PX / opts.pxPerM;
  if (opts.endpoints) {
    let best: SnapResult | null = null;
    let bestD = tolE;
    for (const w of walls) {
      for (const p of [w.start, w.end]) {
        const d = dist(raw, p);
        if (d < bestD) {
          bestD = d;
          best = { point: p, kind: 'endpoint', wallId: w.id };
        }
      }
    }
    if (best) return best;
    for (const w of walls) {
      const m = lerp(w.start, w.end, 0.5);
      if (dist(raw, m) < tolE * 0.75) return { point: m, kind: 'midpoint', wallId: w.id };
    }
  }
  let candidate: Vec2 = raw;
  let kind: SnapKind = 'none';
  if (from && opts.angle) {
    const step = ((opts.angleStep ?? 15) * Math.PI) / 180;
    const d = sub(raw, from);
    const a = Math.round(Math.atan2(d[1], d[0]) / step) * step;
    let l = Math.hypot(d[0], d[1]);
    if (opts.grid) l = Math.round(l / opts.gridSize) * opts.gridSize;
    candidate = add(from, scale([Math.cos(a), Math.sin(a)], l));
    // Clean up floating error for axis-aligned results.
    candidate = [Math.round(candidate[0] * 1e6) / 1e6, Math.round(candidate[1] * 1e6) / 1e6];
    kind = 'angle';
  } else if (opts.grid) {
    candidate = snapToGrid(raw, opts.gridSize);
    kind = 'grid';
  }
  if (opts.endpoints) {
    // Project onto a nearby wall (T-junctions), keeping the angle-snapped
    // direction when possible.
    for (const w of walls) {
      if (distToSegment(raw, w.start, w.end) < tolW) {
        const t = projectT(candidate, w.start, w.end);
        const onWall = lerp(w.start, w.end, t);
        if (distToSegment(candidate, w.start, w.end) < tolW) return { point: onWall, kind: 'wall', wallId: w.id };
        return { point: lerp(w.start, w.end, projectT(raw, w.start, w.end)), kind: 'wall', wallId: w.id };
      }
    }
  }
  return { point: candidate, kind };
}

/** Nearest wall to `p` within `tolM` metres (beyond its half thickness). */
export function nearestWall(p: Vec2, walls: Wall[], tolM: number): { wall: Wall; t: number; d: number } | null {
  let best: { wall: Wall; t: number; d: number } | null = null;
  for (const w of walls) {
    const d = distToSegment(p, w.start, w.end) - w.thickness / 2;
    if (d < tolM && (!best || d < best.d)) best = { wall: w, t: projectT(p, w.start, w.end), d };
  }
  return best;
}
