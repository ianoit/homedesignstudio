import { describe, expect, it } from 'vitest';
import type { SunInfo } from '../types/model';
import { PRESETS, PRESET_ORDER, formatTime, hemisphere, lampFactor, lampShadowsOn, placeOf, sunLight } from './render';

const sun = (elevation: number, daylight: number): SunInfo => ({ azimuth: 90, elevation, direction: [1, 0.5, 0], daylight, color: '#ffeedd', planDirection: [1, 0] });

describe('render presets and light levels', () => {
  it('presets grow in cost and only High/Presentation use ambient occlusion', () => {
    expect(PRESET_ORDER).toEqual(['draft', 'standard', 'high', 'presentation']);
    expect(PRESETS.draft.shadows).toBe(false);
    expect(PRESETS.draft.environment).toBe(false);
    expect(PRESETS.standard.aoSamples).toBe(0);
    expect(PRESETS.high.aoSamples).toBeGreaterThan(0);
    expect(PRESETS.presentation.aoSamples).toBeGreaterThan(PRESETS.high.aoSamples);
  });

  it('the sun dims towards the horizon and becomes moonlight at night', () => {
    const noon = sunLight(sun(80, 1));
    const evening = sunLight(sun(5, 0.9));
    const night = sunLight(sun(-20, 0));
    expect(noon.intensity).toBeGreaterThan(evening.intensity);
    expect(noon.shadows && evening.shadows).toBe(true);
    expect(night).toEqual({ intensity: 0.1, color: '#9fb3d9', shadows: false });
  });

  it('lamps are full at night, dimmed by day, and cast shadows only after dusk', () => {
    expect(lampFactor(sun(-20, 0))).toBe(1);
    expect(lampFactor(sun(60, 1))).toBeCloseTo(0.35);
    expect(lampShadowsOn(sun(-20, 0))).toBe(true);
    expect(lampShadowsOn(sun(60, 1))).toBe(false);
    // Sky light replaces most of the flat ambient light.
    expect(hemisphere(sun(60, 1), true)[2]).toBeLessThan(hemisphere(sun(60, 1), false)[2]);
  });

  it('formats times and recognises listed places', () => {
    expect(formatTime(7.5)).toBe('07:30');
    expect(formatTime(23.99)).toBe('23:59');
    expect(formatTime(24)).toBe('00:00');
    expect(placeOf({ preset: 'standard', month: 3, day: 21, time: 14, latitude: -6.2, longitude: 106.85, utcOffset: 7, north: 0, exposure: 1 })).toBe('Jakarta');
    expect(placeOf({ preset: 'standard', month: 3, day: 21, time: 14, latitude: 10, longitude: 10, utcOffset: 1, north: 0, exposure: 1 })).toBeNull();
  });
});
