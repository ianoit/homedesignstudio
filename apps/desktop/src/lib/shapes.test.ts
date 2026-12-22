import { describe, expect, it } from 'vitest';
import type { Roof } from '../types/model';
import { rectOutline, roofPlan } from './shapes';

const roof = (p: Partial<Roof>): Roof => ({
  id: 'r', level: 'l', center: [5, 3], size: [10, 6], rotation: 0, shape: 'hip', pitch: 30,
  overhang: 0.5, thickness: 0.12, material: 'roof-clay', baseOffset: 0, ...p,
});

describe('roof plan', () => {
  it('eave includes the overhang', () => {
    const { eave } = roofPlan(roof({}));
    expect(eave[0]).toEqual([-0.5, -0.5]);
    expect(eave[2]).toEqual([10.5, 6.5]);
  });

  it('hip ridge is shortened by the half width on each end', () => {
    const { lines } = roofPlan(roof({}));
    const [a, b] = lines[0];
    // a = 5.5, b = 3.5 -> ridge from x = 5 - 2 to 5 + 2 along y = 3.
    expect(a[0]).toBeCloseTo(3);
    expect(b[0]).toBeCloseTo(7);
    expect(a[1]).toBeCloseTo(3);
    expect(lines).toHaveLength(5);
  });

  it('hip on a deep rectangle runs the ridge along y', () => {
    const { lines } = roofPlan(roof({ size: [6, 10] }));
    const [a, b] = lines[0];
    expect(a[0]).toBeCloseTo(5);
    expect(b[0]).toBeCloseTo(5);
    expect(Math.abs(b[1] - a[1])).toBeCloseTo(4);
  });

  it('rotation turns the gable ridge', () => {
    const { lines } = roofPlan(roof({ shape: 'gable', rotation: 90, center: [0, 0] }));
    const [a, b] = lines[0];
    expect(a[0]).toBeCloseTo(0);
    expect(b[0]).toBeCloseTo(0);
    expect(Math.abs(b[1] - a[1])).toBeCloseTo(11);
  });

  it('flat roofs have no ridge lines', () => {
    expect(roofPlan(roof({ shape: 'flat' })).lines).toHaveLength(0);
  });
});

describe('rectOutline', () => {
  it('matches the Rust rect_outline convention (clockwise on screen)', () => {
    const r = rectOutline([0, 0], [2, 1], 90);
    expect(r[0][0]).toBeCloseTo(0.5);
    expect(r[0][1]).toBeCloseTo(-1);
  });
});
