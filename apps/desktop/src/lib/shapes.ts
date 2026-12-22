import type { Column, Vec2 } from '../types/model';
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
