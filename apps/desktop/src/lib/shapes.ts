import type { Column, Roof, Vec2 } from '../types/model';
import { add, normalize, scale, sub } from './vec';

/** Plan outline of a column; mirrors `column_outline` in hds-building. */
export function columnOutline(c: Column): Vec2[] {
  const a = (c.rotation * Math.PI) / 180;
  const [sin, cos] = [Math.sin(a), Math.cos(a)];
  const rot = ([x, y]: Vec2): Vec2 => [c.position[0] + x * cos - y * sin, c.position[1] + x * sin + y * cos];
  const [hx, hy] = [c.size[0] / 2, c.size[1] / 2];
  if (c.shape === 'rectangular') return ([[-hx, -hy], [hx, -hy], [hx, hy], [-hx, hy]] as Vec2[]).map(rot);
  return Array.from({ length: 24 }, (_, i) => {
    const t = (i / 24) * Math.PI * 2;
    return rot([hx * Math.cos(t), hy * Math.sin(t)]);
  });
}

/** The drawn dimension line: endpoints moved `offset` metres to the left of start→end. */
export function dimensionLine(start: Vec2, end: Vec2, offset: number): [Vec2, Vec2] {
  const d = normalize(sub(end, start));
  const n: Vec2 = [-d[1], d[0]];
  return [add(start, scale(n, offset)), add(end, scale(n, offset))];
}

/** Rectangle from centre/size/rotation (degrees, clockwise on screen); mirrors `rect_outline`. */
export function rectOutline(center: Vec2, size: Vec2, rotation: number): Vec2[] {
  const a = (rotation * Math.PI) / 180;
  const [sin, cos] = [Math.sin(a), Math.cos(a)];
  const [hx, hy] = [size[0] / 2, size[1] / 2];
  return ([[-hx, -hy], [hx, -hy], [hx, hy], [-hx, hy]] as Vec2[]).map(([x, y]) => [center[0] + x * cos - y * sin, center[1] + x * sin + y * cos]);
}

/**
 * Plan drawing of a roof: the eave outline (including overhang) and the
 * ridge / hip / break lines. Mirrors the face layout of hds-geometry roof.rs.
 */
export function roofPlan(r: Roof): { eave: Vec2[]; lines: [Vec2, Vec2][] } {
  const a = r.size[0] / 2 + r.overhang;
  const b = r.size[1] / 2 + r.overhang;
  const ang = (r.rotation * Math.PI) / 180;
  const [sin, cos] = [Math.sin(ang), Math.cos(ang)];
  const T = ([x, y]: Vec2): Vec2 => [r.center[0] + x * cos - y * sin, r.center[1] + x * sin + y * cos];
  const hip = (ha: number, hb: number): [Vec2, Vec2][] => {
    const wide = ha < hb;
    const [A, B] = wide ? [hb, ha] : [ha, hb];
    const s = A - B;
    const p = (x: number, y: number): Vec2 => (wide ? [y, x] : [x, y]);
    return [
      [p(-s, 0), p(s, 0)],
      [p(-A, -B), p(-s, 0)], [p(-A, B), p(-s, 0)],
      [p(A, -B), p(s, 0)], [p(A, B), p(s, 0)],
    ];
  };
  let lines: [Vec2, Vec2][] = [];
  switch (r.shape) {
    case 'gable': lines = [[[-a, 0], [a, 0]]]; break;
    case 'hip': lines = hip(a, b); break;
    case 'pyramid': lines = [[[-a, -b], [0, 0]], [[a, -b], [0, 0]], [[a, b], [0, 0]], [[-a, b], [0, 0]]]; break;
    case 'shed': lines = [[[0, -b * 0.6], [0, b * 0.6]], [[-0.2, b * 0.6 - 0.3], [0, b * 0.6]], [[0.2, b * 0.6 - 0.3], [0, b * 0.6]]]; break;
    case 'mansard': {
      const d = r.overhang + 0.18 * Math.min(r.size[0], r.size[1]);
      const [ia, ib] = [a - d, b - d];
      lines = [
        [[-a, -b], [-ia, -ib]], [[a, -b], [ia, -ib]], [[a, b], [ia, ib]], [[-a, b], [-ia, ib]],
        [[-ia, -ib], [ia, -ib]], [[ia, -ib], [ia, ib]], [[ia, ib], [-ia, ib]], [[-ia, ib], [-ia, -ib]],
        ...hip(ia, ib),
      ];
      break;
    }
    case 'flat': lines = []; break;
  }
  const eave = ([[-a, -b], [a, -b], [a, b], [-a, b]] as Vec2[]).map(T);
  return { eave, lines: lines.map(([p, q]) => [T(p), T(q)]) };
}
