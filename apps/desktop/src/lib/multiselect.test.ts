import { describe, expect, it } from 'vitest';
import * as THREE from 'three';
import { FIXTURE } from '../test/dom';
import { allSelected, elementSet, elementsInBox, toggled, type ElementSel } from './multiselect';
import { sectionPlane } from './scene3d';

const el = (type: ElementSel['type'], id: string) => ({ type, id }) as ElementSel;

describe('multiple selection', () => {
  it('Shift-click adds, removes and promotes the next element', () => {
    let s = toggled({ selection: null, extra: [] }, el('wall', 'a'));
    s = toggled(s, el('furniture', 'b'));
    expect(allSelected(s)).toHaveLength(2);
    s = toggled(s, el('wall', 'a'));
    expect(s).toEqual({ selection: el('furniture', 'b'), extra: [] });
    // A room cannot be part of a group.
    expect(toggled({ selection: { type: 'room', key: 'r' }, extra: [] }, el('wall', 'a'))).toEqual({ selection: el('wall', 'a'), extra: [] });
  });

  it('groups ids by collection and leaves openings to their wall', () => {
    expect(elementSet([el('wall', 'a'), el('wall', 'b'), el('opening', 'o'), el('stair', 's')])).toEqual({ walls: ['a', 'b'], stairs: ['s'] });
  });

  it('a box takes only what is completely inside, on that floor', () => {
    const d = FIXTURE.document;
    const level = d.levels[0].id;
    const all = elementsInBox(FIXTURE, level, [60, 60], [-60, -60]);
    expect(all.filter((x) => x.type === 'wall')).toHaveLength(Object.values(d.walls).filter((w) => w.level === level).length);
    const f = Object.values(d.furniture).find((x) => x.level === level)!;
    expect(elementsInBox(FIXTURE, level, [f.position[0] - 0.05, f.position[1] - 0.05], [f.position[0] + 0.05, f.position[1] + 0.05])).toEqual([]);
  });
});

describe('section plane', () => {
  it('keeps the lower side, or the other when flipped', () => {
    for (const axis of ['x', 'y', 'z'] as const) {
      const p = (v: number) => new THREE.Vector3(...(['x', 'y', 'z'].map((a) => (a === axis ? v : 0)) as [number, number, number]));
      expect(sectionPlane({ axis, at: 2, flip: false }).distanceToPoint(p(1))).toBeCloseTo(1);
      expect(sectionPlane({ axis, at: 2, flip: false }).distanceToPoint(p(3))).toBeCloseTo(-1);
      expect(sectionPlane({ axis, at: 2, flip: true }).distanceToPoint(p(3))).toBeCloseTo(1);
    }
  });
});
