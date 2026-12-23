/**
 * Walking through the house at eye level: where one can stand (floors,
 * stairs, balconies, the ground) and what stops one (walls and columns;
 * doors and openings let you pass). Pure logic, unit tested; the 3D view
 * feeds it the keys and moves the camera.
 */
import type { Snapshot, Vec2 } from '../types/model';
import { columnOutline, rectOutline } from './shapes';
import { distToSegment, dot, normalize, pointInPolygon, sub } from './vec';

export const EYE = 1.6;
/** Body radius, highest step one can climb, deepest edge one steps down. */
const BODY = 0.2;
const STEP_UP = 0.45;
const STEP_DOWN = 0.6;

interface Surface { poly: Vec2[]; holes: Vec2[][]; height: number; /** Allowed distance outside the outline. */ slack: number }
interface Barrier { a: Vec2; b: Vec2; half: number; base: number; top: number; gaps: { from: number; to: number; sill: number; head: number }[] }
export interface DoorSpot { id: string; at: Vec2; base: number }
export interface WalkWorld { surfaces: Surface[]; barriers: Barrier[]; doors: DoorSpot[] }
export interface Walker { p: Vec2; feet: number }

export function buildWalkWorld(snap: Snapshot): WalkWorld {
  const d = snap.document;
  const surfaces: Surface[] = [];
  const barriers: Barrier[] = [];
  const doors: DoorSpot[] = [];
  const level = new Map(d.levels.map((l) => [l.id, l]));
  for (const r of snap.rooms) {
    const l = level.get(r.level);
    if (!l) continue;
    // Stairs arriving here leave a hole in this floor.
    const wells = snap.stairs.filter((s) => s.topLevel === l.id).map((s) => s.outline);
    surfaces.push({ poly: r.boundary, holes: wells, height: l.elevation, slack: 0.2 });
  }
  for (const s of snap.stairs) {
    const base = level.get(s.level)?.elevation ?? 0;
    for (const st of s.steps) surfaces.push({ poly: st.poly, holes: [], height: base + st.top, slack: 0.02 });
  }
  for (const b of Object.values(d.balconies)) {
    surfaces.push({ poly: rectOutline(b.center, b.size, b.rotation), holes: [], height: level.get(b.level)?.elevation ?? 0, slack: 0 });
  }
  const openings = Object.values(d.openings);
  for (const w of Object.values(d.walls)) {
    const l = level.get(w.level);
    if (!l) continue;
    const gaps = [];
    for (const o of openings) {
      if (o.wall !== w.id || o.kind === 'window') continue;
      const pass = Math.max(0.05, o.width / 2 - BODY);
      gaps.push({ from: o.offset - pass, to: o.offset + pass, sill: l.elevation + o.sill, head: l.elevation + o.sill + o.height });
      const dir = normalize(sub(w.end, w.start));
      doors.push({ id: o.id, at: [w.start[0] + dir[0] * o.offset, w.start[1] + dir[1] * o.offset], base: l.elevation });
    }
    barriers.push({ a: w.start, b: w.end, half: w.thickness / 2, base: l.elevation, top: l.elevation + (w.height ?? l.height), gaps });
  }
  for (const c of Object.values(d.columns)) {
    const l = level.get(c.level);
    if (!l) continue;
    const o = columnOutline(c);
    o.forEach((a, i) => barriers.push({ a, b: o[(i + 1) % o.length], half: 0, base: l.elevation, top: l.elevation + (c.height ?? l.height), gaps: [] }));
  }
  return { surfaces, barriers, doors };
}

function on(s: Surface, p: Vec2): boolean {
  if (s.holes.some((h) => pointInPolygon(p, h))) return false;
  if (pointInPolygon(p, s.poly)) return true;
  return s.slack > 0 && s.poly.some((a, i) => distToSegment(p, a, s.poly[(i + 1) % s.poly.length]) <= s.slack);
}

/** Highest surface one can step onto at `p`; the garden is at height 0. */
export function floorAt(w: WalkWorld, p: Vec2, feet: number): number {
  let best = 0;
  for (const s of w.surfaces) if (s.height > best && s.height <= feet + STEP_UP && on(s, p)) best = s.height;
  return best;
}

/** How deep a body at `p` would be inside walls and columns (0 = free). */
function depth(w: WalkWorld, p: Vec2, feet: number): number {
  let worst = 0;
  for (const b of w.barriers) {
    if (feet + 0.3 > b.top || feet + EYE < b.base) continue;
    const d = b.half + BODY - distToSegment(p, b.a, b.b);
    if (d <= worst) continue;
    const u = dot(sub(p, b.a), normalize(sub(b.b, b.a)));
    if (b.gaps.some((g) => u >= g.from && u <= g.to && feet + STEP_UP >= g.sill && feet + 1.2 <= g.head)) continue;
    worst = d;
  }
  return worst;
}

function tryMove(w: WalkWorld, from: Walker, p: Vec2): Walker | null {
  const feet = floorAt(w, p, from.feet);
  if (from.feet - feet > STEP_DOWN) return null; // no walking off a balcony or into a stairwell
  const now = depth(w, from.p, from.feet);
  const next = depth(w, p, feet);
  // Starting inside something (a wall was just drawn there): only outwards.
  return next === 0 || next < now ? { p, feet } : null;
}

/** One step of at most 10 cm slices, sliding along walls. */
export function walkStep(w: WalkWorld, from: Walker, delta: Vec2): Walker {
  const n = Math.max(1, Math.ceil(Math.hypot(delta[0], delta[1]) / 0.1));
  const [dx, dy] = [delta[0] / n, delta[1] / n];
  let at = from;
  for (let i = 0; i < n; i++) {
    const [x, y] = at.p;
    const next = tryMove(w, at, [x + dx, y + dy]) ?? (dx ? tryMove(w, at, [x + dx, y]) : null) ?? (dy ? tryMove(w, at, [x, y + dy]) : null);
    if (!next) break;
    at = next;
  }
  return at;
}

/** Plan direction for a heading (0 = towards the back of the plan, up the screen; clockwise). */
export const heading = (yaw: number): Vec2 => [Math.sin(yaw), -Math.cos(yaw)];

/** Movement in the plan for the pressed keys. */
export function keyMove(keys: Set<string>, yaw: number, dist: number): Vec2 {
  const has = (...k: string[]) => k.some((x) => keys.has(x));
  const f = Number(has('KeyW', 'ArrowUp')) - Number(has('KeyS', 'ArrowDown'));
  const s = Number(has('KeyD')) - Number(has('KeyA'));
  if (!f && !s) return [0, 0];
  const [hx, hy] = heading(yaw);
  const k = dist / Math.hypot(f, s);
  return [(hx * f - hy * s) * k, (hy * f + hx * s) * k];
}

export interface WalkStart extends Walker { yaw: number }

/** Start in a room (the given one, or the largest on the floor), looking into its farthest corner. */
export function startInside(snap: Snapshot, level: string, roomKey?: string): WalkStart | null {
  const rooms = snap.rooms.filter((r) => r.level === level);
  const r = snap.rooms.find((x) => x.key === roomKey) ?? rooms.sort((a, b) => b.netArea - a.netArea)[0];
  const l = snap.document.levels.find((x) => x.id === r?.level);
  if (!r || !l) return null;
  const p = r.interiorPoint;
  const far = r.boundary.reduce((best, q) => (Math.hypot(...sub(q, p)) > Math.hypot(...sub(best, p)) ? q : best), p);
  return { p, feet: l.elevation, yaw: Math.atan2(far[0] - p[0], p[1] - far[1]) };
}

/** Start in the garden, 7 m in front of the house, looking at it. */
export function startOutside(snap: Snapshot): WalkStart {
  const pts = Object.values(snap.document.walls).flatMap((w) => [w.start, w.end]);
  if (!pts.length) return { p: [5, 10], feet: 0, yaw: 0 };
  const xs = pts.map((p) => p[0]);
  return { p: [(Math.min(...xs) + Math.max(...xs)) / 2, Math.max(...pts.map((p) => p[1])) + 7], feet: 0, yaw: 0 };
}
