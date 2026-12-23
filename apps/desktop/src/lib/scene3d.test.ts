import { describe, expect, it } from 'vitest';
import * as THREE from 'three';
import fixture from '../test/fixture-snapshot.json';
import type { LightInfo, Snapshot } from '../types/model';
import { gizmoResult, itemBase, pickLamps, screenToPlan, selectionForElement } from './scene3d';

const snap = fixture as unknown as Snapshot;
const doc = snap.document;
const sofa = Object.values(doc.furniture).find((f) => f.kind === 'sofa')!;
const lamp = Object.values(doc.furniture).find((f) => f.kind === 'floorLamp')!;
const pergola = Object.values(doc.structures)[0];
const walls = Object.values(doc.walls);

describe('selectionForElement', () => {
  const rooms = new Set(snap.rooms.map((r) => r.key));
  it('maps every kind of scene element to what the plan would select', () => {
    expect(selectionForElement({ kind: 'lampGlow', entity: lamp.id }, doc, rooms)).toEqual({ type: 'furniture', id: lamp.id });
    expect(selectionForElement({ kind: 'furniture', entity: sofa.id }, doc, rooms)).toEqual({ type: 'furniture', id: sofa.id });
    expect(selectionForElement({ kind: 'structure', entity: pergola.id }, doc, rooms)).toEqual({ type: 'structure', id: pergola.id });
    expect(selectionForElement({ kind: 'fence', entity: 'f' }, doc, rooms)).toEqual({ type: 'fence', id: 'f' });
    expect(selectionForElement({ kind: 'glass', entity: 'o' }, doc, rooms)).toEqual({ type: 'opening', id: 'o' });
    expect(selectionForElement({ kind: 'railing', entity: 's' }, doc, rooms)).toEqual({ type: 'stair', id: 's' });
    const key = snap.rooms[0].key;
    expect(selectionForElement({ kind: 'floor', entity: key }, doc, rooms)).toEqual({ type: 'room', key });
    expect(selectionForElement({ kind: 'slab', entity: 'nothing' }, doc, rooms)).toBeNull();
  });
});

describe('screenToPlan', () => {
  it('finds the plan point under the cursor on the floor plane', () => {
    const cam = new THREE.PerspectiveCamera(45, 1, 0.1, 100);
    cam.position.set(5, 10, 4);
    cam.lookAt(5, 0, 4);
    cam.updateMatrixWorld();
    const rect = { left: 0, top: 0, width: 800, height: 800 };
    const [x, y] = screenToPlan(cam, rect, 400, 400, 0)!;
    expect(x).toBeCloseTo(5);
    expect(y).toBeCloseTo(4);
    // Right of centre on screen is +x; below centre is +y (plan down).
    const [x2, y2] = screenToPlan(cam, rect, 600, 600, 0)!;
    expect(x2).toBeGreaterThan(5);
    expect(y2).toBeGreaterThan(4);
    // Looking at the horizon above the plane: no hit.
    const flat = new THREE.PerspectiveCamera(45, 1, 0.1, 100);
    flat.position.set(0, 1, 0);
    flat.lookAt(10, 1, 0);
    flat.updateMatrixWorld();
    expect(screenToPlan(flat, rect, 400, 100, 0)).toBeNull();
  });
});

describe('pickLamps', () => {
  const lamp = (id: string, x: number): LightInfo => ({ id, level: 'l', position: [x, 1, 0], color: '#fff', intensity: 10, range: 5, kind: 'point', beam: 0 });
  it('orders lamps nearest first (those get the shadows) and keeps the nearest n', () => {
    const ls = [lamp('a', 0), lamp('b', 10), lamp('c', 20), lamp('d', 30)];
    expect(pickLamps(ls, [31, 1, 0], 8).map((l) => l.id)).toEqual(['d', 'c', 'b', 'a']);
    expect(pickLamps(ls, [21, 1, 0], 2).map((l) => l.id)).toEqual(['c', 'd']);
    expect(pickLamps(ls, [15, 1, 0], 2).map((l) => l.id)).toEqual(['b', 'c']);
  });
});

describe('gizmoResult', () => {
  it('turns three.js rotations into clockwise plan rotations', () => {
    // A quarter turn counter-clockwise seen from above = −90° in the plan.
    const r = gizmoResult({ kind: 'structure', s: pergola }, { x: 3, z: -3, rotY: Math.PI / 2 }, walls, false);
    expect(r.rotation).toBeCloseTo(270);
    expect(r.position).toEqual([3, -3]);
  });

  it('pushes furniture against a nearby wall unless placed freely', () => {
    const moved = { x: 4, z: 0.6, rotY: 0 };
    const snapped = gizmoResult({ kind: 'furniture', f: sofa }, moved, walls, false);
    expect(snapped.rotation).toBe(0);
    expect(snapped.position[0]).toBeCloseTo(4);
    expect(snapped.position[1]).toBeCloseTo(0.075 + 0.45);
    expect(gizmoResult({ kind: 'furniture', f: sofa }, moved, walls, true).position).toEqual([4, 0.6]);
  });

  it('places the gizmo at the bottom of the item', () => {
    expect(itemBase(doc, { kind: 'furniture', f: sofa })).toBeCloseTo(doc.levels[0].elevation);
    expect(itemBase(doc, { kind: 'structure', s: pergola })).toBeCloseTo(doc.levels[0].elevation);
  });
});
