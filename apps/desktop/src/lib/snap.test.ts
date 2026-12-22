import { describe, expect, it } from 'vitest';
import { snapPoint, snapToGrid } from './snap';
import { parseLength, formatLength } from './units';
import type { Wall } from '../types/model';

const wall = (id: string, a: [number, number], b: [number, number]): Wall => ({
  id, level: 'L', start: a, end: b, thickness: 0.15, height: null, kind: 'exterior', structural: true, material: 'paint-white', exteriorMaterial: null, color: null,
});
const opts = { grid: true, endpoints: true, angle: true, gridSize: 0.1, pxPerM: 100 };

describe('snapping', () => {
  it('snaps to grid', () => {
    expect(snapToGrid([1.234, 2.271], 0.1)).toEqual([1.2, 2.3]);
  });
  it('prefers endpoints within tolerance', () => {
    const r = snapPoint([4.05, 0.03], [wall('a', [0, 0], [4, 0])], opts);
    expect(r.kind).toBe('endpoint');
    expect(r.point).toEqual([4, 0]);
  });
  it('angle snaps relative to previous point and rounds length to grid', () => {
    const r = snapPoint([3.02, 0.2], [], opts, [0, 0]);
    expect(r.kind).toBe('angle');
    expect(r.point[1]).toBeCloseTo(0, 6);
    expect(r.point[0]).toBeCloseTo(3.0, 6);
  });
  it('projects onto a wall for T-junctions', () => {
    const r = snapPoint([1.43, 0.04], [wall('a', [0, 0], [4, 0])], { ...opts, angle: false });
    expect(r.kind).toBe('wall');
    expect(r.point[1]).toBeCloseTo(0, 9);
  });
});

describe('units', () => {
  it('parses lengths with and without suffixes', () => {
    expect(parseLength('350 cm', 'meters')).toBeCloseTo(3.5);
    expect(parseLength('3500mm', 'meters')).toBeCloseTo(3.5);
    expect(parseLength('3,5', 'meters')).toBeCloseTo(3.5);
    expect(parseLength('120', 'centimeters')).toBeCloseTo(1.2);
    expect(parseLength('abc', 'meters')).toBeNull();
  });
  it('formats', () => {
    expect(formatLength(3.456, 'meters')).toBe('3.46 m');
    expect(formatLength(3.456, 'centimeters')).toBe('345.6 cm');
  });
});
