import { describe, expect, it } from 'vitest';
import { rectOutline } from './shapes';

// Roof plan lines are computed in Rust (hds-geometry roof.rs) and tested there.
describe('rectOutline', () => {
  it('matches the Rust rect_outline convention (clockwise on screen)', () => {
    const r = rectOutline([0, 0], [2, 1], 90);
    expect(r[0][0]).toBeCloseTo(0.5);
    expect(r[0][1]).toBeCloseTo(-1);
  });
});
