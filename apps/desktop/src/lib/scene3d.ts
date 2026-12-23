/**
 * Pure logic of the 3D viewport (no WebGL): what a click selects, where a
 * drop lands, which lamps get a light, and what a gizmo drag commits.
 * Kept here so it can be unit tested in Node.
 */
import * as THREE from 'three';
import type { Selection } from '../stores/editor';
import type { Document, ElementKind, Furniture, LightInfo, Structure, Vec2, Wall } from '../types/model';
import { catalogItem, snapToWall } from './furniture';

/** The selection a click on a scene element makes (`null`: nothing to select). */
export function selectionForElement(el: { kind: ElementKind; entity: string }, doc: Document, roomKeys: Set<string>): Selection {
  switch (el.kind) {
    case 'furniture':
    case 'lampGlow':
      return { type: 'furniture', id: el.entity };
    case 'fence':
      return { type: 'fence', id: el.entity };
    case 'structure':
      return { type: 'structure', id: el.entity };
    case 'wall':
      return { type: 'wall', id: el.entity };
    case 'roof':
      return { type: 'roof', id: el.entity };
    case 'balcony':
      return { type: 'balcony', id: el.entity };
    case 'railing':
      // Railings belong to a balcony or a stair.
      return doc.balconies[el.entity] ? { type: 'balcony', id: el.entity } : { type: 'stair', id: el.entity };
    case 'stair':
      return { type: 'stair', id: el.entity };
    case 'column':
      return { type: 'column', id: el.entity };
    case 'frame':
    case 'glass':
    case 'doorLeaf':
      return { type: 'opening', id: el.entity };
    default:
      return roomKeys.has(el.entity) ? { type: 'room', key: el.entity } : null;
  }
}

/** Plan point under a screen point, on the horizontal plane at `height`. */
export function screenToPlan(camera: THREE.Camera, rect: { left: number; top: number; width: number; height: number }, x: number, y: number, height: number): Vec2 | null {
  if (!rect.width || !rect.height) return null;
  const ray = new THREE.Raycaster();
  ray.setFromCamera(new THREE.Vector2(((x - rect.left) / rect.width) * 2 - 1, -((y - rect.top) / rect.height) * 2 + 1), camera);
  const hit = ray.ray.intersectPlane(new THREE.Plane(new THREE.Vector3(0, 1, 0), -height), new THREE.Vector3());
  return hit ? [hit.x, hit.z] : null;
}

/**
 * The lamps that get one of the `n` point lights, nearest to `focus` (the
 * orbit target) first, so the room being looked at is lit correctly however
 * many lamps the house has, and the first few (which cast shadows) are the
 * ones that matter. Ties keep a stable order.
 */
export function pickLamps(lights: LightInfo[], focus: [number, number, number], n: number): LightInfo[] {
  const d = (l: LightInfo) => Math.hypot(l.position[0] - focus[0], l.position[1] - focus[1], l.position[2] - focus[2]);
  return lights
    .map((l, i) => ({ l, i, d: d(l) }))
    .sort((a, b) => a.d - b.d || a.i - b.i)
    .slice(0, n)
    .map((x) => x.l);
}

/**
 * What a gizmo drag commits. The gizmo group sits at the item's centre, so
 * its new position is the new centre and its turn about the vertical axis
 * (counter-clockwise from above, three.js) is a clockwise plan turn.
 * Furniture is then pushed against a nearby wall unless `free`.
 */
export function gizmoResult(
  item: { kind: 'furniture'; f: Furniture } | { kind: 'structure'; s: Structure },
  moved: { x: number; z: number; rotY: number },
  walls: Wall[],
  free: boolean,
): { position: Vec2; rotation: number } {
  const old = item.kind === 'furniture' ? item.f.rotation : item.s.rotation;
  let rotation = ((((old - (moved.rotY * 180) / Math.PI) % 360) + 360) % 360);
  rotation = Math.round(rotation * 1e6) / 1e6 % 360;
  let position: Vec2 = [moved.x, moved.z];
  if (item.kind === 'furniture' && !free && catalogItem(item.f.kind).mount !== 'ceiling') {
    const c = catalogItem(item.f.kind);
    const s = snapToWall(position, rotation, [item.f.size[0], item.f.size[1]], walls, { tolerance: c.mount === 'wall' ? 0.4 : 0.2, orient: 'keep' });
    if (s) ({ position, rotation } = s);
  }
  return { position, rotation };
}

/** Height of the gizmo: the bottom of a furniture item, the floor for structures. */
export function itemBase(doc: Document, item: { kind: 'furniture'; f: Furniture } | { kind: 'structure'; s: Structure }): number {
  const lvl = doc.levels.find((l) => l.id === (item.kind === 'furniture' ? item.f.level : item.s.level));
  const elev = lvl?.elevation ?? 0;
  if (item.kind === 'structure') return elev;
  const f = item.f;
  return catalogItem(f.kind).mount === 'ceiling' ? elev + (lvl?.height ?? 2.7) - f.elevation - f.size[2] : elev + f.elevation;
}

/** Plane of a section cut: keeps the lower-coordinate side, or the other when flipped. */
export function sectionPlane(s: { axis: 'x' | 'y' | 'z'; at: number; flip: boolean }): THREE.Plane {
  const n = new THREE.Vector3(Number(s.axis === 'x'), Number(s.axis === 'y'), Number(s.axis === 'z')).multiplyScalar(s.flip ? 1 : -1);
  return new THREE.Plane(n, s.flip ? -s.at : s.at);
}
