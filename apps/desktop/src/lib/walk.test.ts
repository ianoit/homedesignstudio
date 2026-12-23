import { describe, expect, it } from 'vitest';
import type { Snapshot, Vec2 } from '../types/model';
import { FIXTURE } from '../test/dom';
import { buildWalkWorld, floorAt, keyMove, startInside, startOutside, walkStep, type WalkWorld, type Walker } from './walk';

const wall = (a: Vec2, b: Vec2, gaps: WalkWorld['barriers'][0]['gaps'] = []) => ({ a, b, half: 0.1, base: 0, top: 3, gaps });
const square = (x0: number, y0: number, x1: number, y1: number): Vec2[] => [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
const world = (p: Partial<WalkWorld>): WalkWorld => ({ surfaces: [], barriers: [], doors: [], ...p });

describe('walking', () => {
  it('stops in front of a wall and slides along it', () => {
    const w = world({ barriers: [wall([0, 0], [10, 0])] });
    const head = walkStep(w, { p: [5, 2], feet: 0 }, [0, -4]);
    expect(head.p[1]).toBeGreaterThanOrEqual(0.3 - 1e-9);
    expect(head.p[1]).toBeLessThan(0.45);
    const slide = walkStep(w, { p: [5, 1], feet: 0 }, [2, -2]);
    expect(slide.p[0]).toBeCloseTo(7, 6);
    expect(slide.p[1]).toBeGreaterThanOrEqual(0.3 - 1e-9);
  });

  it('passes through a door but not beside it', () => {
    const w = world({ barriers: [wall([0, 0], [10, 0], [{ from: 4.8, to: 5.2, sill: 0, head: 2.1 }])] });
    expect(walkStep(w, { p: [5, 1], feet: 0 }, [0, -2]).p[1]).toBeCloseTo(-1, 6);
    expect(walkStep(w, { p: [7, 1], feet: 0 }, [0, -2]).p[1]).toBeGreaterThan(0);
  });

  it('climbs steps, and does not step off a balcony', () => {
    const steps = Array.from({ length: 6 }, (_, i) => ({ poly: square(0, -i * 0.3 - 0.3, 1, -i * 0.3), holes: [], height: (i + 1) * 0.18, slack: 0.02 }));
    const top = { poly: square(-2, -5, 3, -1.8), holes: [], height: 1.08, slack: 0 };
    const w = world({ surfaces: [...steps, top] });
    const up = walkStep(w, { p: [0.5, 0.5], feet: 0 }, [0, -3]);
    expect(up.feet).toBeCloseTo(1.08, 6);
    const edge = walkStep(w, up, [0, -10]);
    expect(edge.feet).toBeCloseTo(1.08, 6);
    expect(edge.p[1]).toBeGreaterThanOrEqual(-5);
  });

  it('cannot jump onto a floor above', () => {
    const w = world({ surfaces: [{ poly: square(0, 0, 5, 5), holes: [], height: 3, slack: 0 }] });
    expect(floorAt(w, [2, 2], 0)).toBe(0);
    expect(floorAt(w, [2, 2], 3)).toBe(3);
  });

  it('turns keys into movement relative to the view', () => {
    expect(keyMove(new Set(['KeyW']), 0, 1)).toEqual([0, -1]);
    const right = keyMove(new Set(['KeyD']), 0, 1);
    expect(right[0]).toBeCloseTo(1);
    const diag = keyMove(new Set(['KeyW', 'KeyD']), 0, 1);
    expect(Math.hypot(...diag)).toBeCloseTo(1);
    expect(keyMove(new Set(['KeyW', 'KeyS']), 0, 1)).toEqual([0, 0]);
  });

  it('a visitor in the real house stays inside its walls and gets out through a door', () => {
    const snap = FIXTURE as Snapshot;
    const w = buildWalkWorld(snap);
    const level = snap.document.levels[0];
    const start = startInside(snap, level.id)!;
    expect(start.feet).toBe(level.elevation);
    // Looking into the room: at least 2 m of free view ahead.
    const ahead = walkStep(w, start, [Math.sin(start.yaw) * 2, -Math.cos(start.yaw) * 2]);
    expect(Math.hypot(ahead.p[0] - start.p[0], ahead.p[1] - start.p[1])).toBeGreaterThan(1);
    // The outer walls span 0..10 by 0..8. Try all directions; blocked unless a door is there.
    let at: Walker = start;
    for (const d of [[20, 0], [0, 20], [-20, 0], [0, -20]] as Vec2[]) {
      const end = walkStep(w, start, d);
      const out = end.p[0] < 0 || end.p[0] > 10 || end.p[1] < 0 || end.p[1] > 8;
      if (out) expect(w.doors.some((door) => Math.min(Math.abs(end.p[0] - door.at[0]), Math.abs(end.p[1] - door.at[1])) < 1)).toBe(true);
      at = end;
    }
    expect(Number.isFinite(at.feet)).toBe(true);
    expect(startOutside(snap).p[1]).toBeGreaterThan(8);
  });
});
