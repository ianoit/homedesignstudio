/** Elevation directions and drawing rules shared by the elevation editor and exports. */
import type { Vec2 } from '../types/model';

export type ElevSide = 'front' | 'back' | 'left' | 'right';
export const ELEV_SIDES: ElevSide[] = ['front', 'back', 'left', 'right'];

/** 3D direction from the building towards the viewer (plan y = 3D z). */
export const DIR3: Record<ElevSide, [number, number, number]> = { front: [0, 0, 1], back: [0, 0, -1], left: [-1, 0, 0], right: [1, 0, 0] };
/** 3D direction of the elevation's horizontal axis (left → right on screen). */
export const RIGHT3: Record<ElevSide, [number, number, number]> = { front: [1, 0, 0], back: [-1, 0, 0], left: [0, 0, 1], right: [0, 0, -1] };

/** Horizontal elevation coordinate of a plan point. */
export function horiz(view: ElevSide, p: Vec2): number {
  const r = RIGHT3[view];
  return r[0] * p[0] + r[2] * p[1];
}

/** Element kinds that are inside the building and never seen in an elevation. */
export const HIDDEN_KINDS = new Set(['ceiling']);
/** Kinds drawn without outlines (their internal seams would read as false lines). */
export const NO_EDGES = new Set(['glass', 'wall', 'floor']);
