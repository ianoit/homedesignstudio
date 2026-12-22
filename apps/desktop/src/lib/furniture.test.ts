import { describe, expect, it } from 'vitest';
import type { Wall } from '../types/model';
import { CATALOG_BY_KIND, placePoint, searchCatalog, snapToWall } from './furniture';

const wall = (id: string, start: [number, number], end: [number, number]): Wall => ({
  id, level: 'l', start, end, thickness: 0.15, height: null, kind: 'exterior', structural: true, material: 'paint-white', exteriorMaterial: null, color: null,
});
// A 6 × 5 m room: top wall drawn left→right, bottom wall right→left.
const top = wall('top', [0, 0], [6, 0]);
const bottom = wall('bottom', [6, 5], [0, 5]);
const left = wall('left', [0, 5], [0, 0]);
const walls = [top, bottom, left];

describe('catalog', () => {
  it('has realistic defaults for every item', () => {
    expect(CATALOG_BY_KIND.get('doubleBed')!.size).toEqual([1.7, 2.15, 1.0]);
    for (const c of CATALOG_BY_KIND.values()) {
      expect(c.size.every((v) => v > 0)).toBe(true);
      expect(c.symbol.length).toBeGreaterThan(0);
    }
  });

  it('searches names, tags and categories, filtered by category', () => {
    expect(searchCatalog('bed').map((c) => c.kind)).toEqual(expect.arrayContaining(['singleBed', 'doubleBed']));
    expect(searchCatalog('fridge').map((c) => c.kind)).toEqual(['refrigerator']);
    expect(searchCatalog('light', 'outdoor').map((c) => c.kind)).toEqual(['gardenLight']);
    expect(searchCatalog('', 'bathroom').every((c) => c.category === 'bathroom')).toBe(true);
    expect(searchCatalog('zzz')).toEqual([]);
  });
});

describe('placePoint', () => {
  it('rotates clockwise on screen', () => {
    const [x, y] = placePoint([1, 0], [10, 10], 90);
    expect(x).toBeCloseTo(10);
    expect(y).toBeCloseTo(11);
  });
});

describe('snapToWall', () => {
  const sofa: [number, number] = [2.1, 0.9];
  it('pushes a new item against the wall with its back to it', () => {
    const s = snapToWall([3, 0.6], 0, sofa, walls, { tolerance: 0.3, orient: 'backToWall' })!;
    expect(s.wall).toBe('top');
    expect(s.rotation).toBe(0);
    expect(s.position[0]).toBeCloseTo(3);
    expect(s.position[1]).toBeCloseTo(0.075 + 0.45);
    // Against the bottom wall the item turns round to face into the room.
    const b = snapToWall([3, 4.4], 0, sofa, walls, { tolerance: 0.3, orient: 'backToWall' })!;
    expect(b.wall).toBe('bottom');
    expect(b.rotation).toBe(180);
    expect(b.position[1]).toBeCloseTo(4.925 - 0.45);
  });

  it('keeps the orientation of moved items and uses the edge facing the wall', () => {
    const s = snapToWall([3, 1.2], 80, sofa, walls, { tolerance: 0.3, orient: 'keep' })!;
    expect(s.rotation).toBe(90);
    // Turned sideways: half the width (1.05 m) from the wall face.
    expect(s.position[1]).toBeCloseTo(0.075 + 1.05);
  });

  it('snaps to the side wall when that one is closer', () => {
    const s = snapToWall([0.6, 2.5], 0, sofa, walls, { tolerance: 0.3, orient: 'backToWall' })!;
    expect(s.wall).toBe('left');
    expect(s.rotation).toBe(270);
    expect(s.position[0]).toBeCloseTo(0.075 + 0.45);
  });

  it('does nothing far from walls or beyond their ends', () => {
    expect(snapToWall([3, 2.5], 0, sofa, walls, { tolerance: 0.3, orient: 'backToWall' })).toBeNull();
    expect(snapToWall([7, 0.6], 0, sofa, [top], { tolerance: 0.3, orient: 'backToWall' })).toBeNull();
  });
});
