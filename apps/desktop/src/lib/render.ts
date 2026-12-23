/**
 * Render quality presets and light levels for the 3D view. Pure data and
 * maths so they can be unit tested; Viewport3D applies them.
 */
import * as THREE from 'three';
import type { RenderPreset, RenderSettings, SunInfo } from '../types/model';

export interface PresetConfig {
  label: string;
  hint: string;
  /** Device-pixel-ratio range for the canvas. */
  dpr: [number, number];
  shadows: boolean;
  shadowType: THREE.ShadowMapType;
  /** Sun shadow map size (pixels). */
  sunShadow: number;
  /** Sky lighting and reflections (environment map from the sky). */
  environment: boolean;
  /** Screen-space ambient occlusion: sample count, or 0 for none. */
  aoSamples: number;
  /** Lamps (nearest first) that cast shadows at night. */
  lampShadows: number;
  /** Multisampling of the post-processing target. */
  msaa: number;
}

export const PRESETS: Record<RenderPreset, PresetConfig> = {
  draft: {
    label: 'Draft', hint: 'Fastest: no shadows or sky light. For slow computers and big models.',
    dpr: [1, 1], shadows: false, shadowType: THREE.PCFShadowMap, sunShadow: 1024, environment: false, aoSamples: 0, lampShadows: 0, msaa: 0,
  },
  standard: {
    label: 'Standard', hint: 'Sun shadows and light from the sky. Good for everyday editing.',
    dpr: [1, 2], shadows: true, shadowType: THREE.PCFShadowMap, sunShadow: 2048, environment: true, aoSamples: 0, lampShadows: 4, msaa: 4,
  },
  high: {
    label: 'High', hint: 'Soft shadows and ambient occlusion (contact shading in corners).',
    dpr: [1, 2], shadows: true, shadowType: THREE.PCFSoftShadowMap, sunShadow: 4096, environment: true, aoSamples: 12, lampShadows: 6, msaa: 4,
  },
  presentation: {
    label: 'Presentation', hint: 'Finest shadows and occlusion. Slower; meant for pictures.',
    dpr: [1.5, 2], shadows: true, shadowType: THREE.PCFSoftShadowMap, sunShadow: 4096, environment: true, aoSamples: 24, lampShadows: 8, msaa: 4,
  },
};

export const PRESET_ORDER: RenderPreset[] = ['draft', 'standard', 'high', 'presentation'];

/** Sunlight intensity: full in daylight, a faint blue moonlight at night. */
export function sunLight(sun: SunInfo): { intensity: number; color: string; shadows: boolean } {
  if (sun.daylight <= 0.02) return { intensity: 0.1, color: '#9fb3d9', shadows: false };
  // Lower sun: less light (longer path through the air).
  const height = Math.max(0, Math.sin((sun.elevation * Math.PI) / 180));
  return { intensity: 2.3 * sun.daylight * (0.45 + 0.55 * Math.sqrt(height)), color: sun.color, shadows: true };
}

/** Lamps are dimmed in daylight (they would look washed out) and full at night. */
export function lampFactor(sun: SunInfo): number {
  return 1 - 0.65 * sun.daylight;
}

/** Whether lamps should cast shadows (only once it is dark enough to see them). */
export const lampShadowsOn = (sun: SunInfo) => sun.daylight < 0.25;

/** Ambient sky/ground light when no environment map is used (Draft) or at night. */
export function hemisphere(sun: SunInfo, environment: boolean): [string, string, number] {
  const day = sun.daylight;
  if (day <= 0.02) return ['#33415c', '#1a1712', 0.2];
  const base = environment ? 0.3 : 0.9;
  return ['#eef4ff', '#8a7f70', 0.12 + base * day];
}

/** Background colour behind the model when there is no sky (Draft, night). */
export function backgroundColor(sun: SunInfo): string {
  const c = new THREE.Color('#141b26').lerp(new THREE.Color('#dfe7ec'), sun.daylight);
  return `#${c.getHexString()}`;
}

/** Sun position for the sky shader and the shadow camera. */
export function sunVector(sun: SunInfo, distance = 1): THREE.Vector3 {
  return new THREE.Vector3(...sun.direction).multiplyScalar(distance);
}

/** Clock time as "07:30". */
export function formatTime(hours: number): string {
  const m = Math.round(hours * 60) % (24 * 60);
  return `${String(Math.floor(m / 60)).padStart(2, '0')}:${String(m % 60).padStart(2, '0')}`;
}

/** Common places for the site setting (latitude, longitude, UTC offset). */
export const PLACES: { name: string; latitude: number; longitude: number; utcOffset: number }[] = [
  { name: 'Jakarta', latitude: -6.2, longitude: 106.85, utcOffset: 7 },
  { name: 'Bandung', latitude: -6.91, longitude: 107.61, utcOffset: 7 },
  { name: 'Surabaya', latitude: -7.25, longitude: 112.75, utcOffset: 7 },
  { name: 'Medan', latitude: 3.59, longitude: 98.67, utcOffset: 7 },
  { name: 'Yogyakarta', latitude: -7.8, longitude: 110.36, utcOffset: 7 },
  { name: 'Denpasar', latitude: -8.65, longitude: 115.22, utcOffset: 8 },
  { name: 'Makassar', latitude: -5.15, longitude: 119.43, utcOffset: 8 },
  { name: 'Jayapura', latitude: -2.53, longitude: 140.72, utcOffset: 9 },
  { name: 'Singapore', latitude: 1.35, longitude: 103.82, utcOffset: 8 },
  { name: 'Kuala Lumpur', latitude: 3.14, longitude: 101.69, utcOffset: 8 },
  { name: 'Bangkok', latitude: 13.76, longitude: 100.5, utcOffset: 7 },
  { name: 'Manila', latitude: 14.6, longitude: 120.98, utcOffset: 8 },
  { name: 'Tokyo', latitude: 35.68, longitude: 139.69, utcOffset: 9 },
  { name: 'Sydney', latitude: -33.87, longitude: 151.21, utcOffset: 10 },
  { name: 'Dubai', latitude: 25.2, longitude: 55.27, utcOffset: 4 },
  { name: 'London', latitude: 51.51, longitude: -0.13, utcOffset: 0 },
  { name: 'Berlin', latitude: 52.52, longitude: 13.4, utcOffset: 1 },
  { name: 'New York', latitude: 40.71, longitude: -74.01, utcOffset: -5 },
  { name: 'Los Angeles', latitude: 34.05, longitude: -118.24, utcOffset: -8 },
  { name: 'São Paulo', latitude: -23.55, longitude: -46.63, utcOffset: -3 },
];

/** The listed place matching the site, if any. */
export function placeOf(r: RenderSettings): string | null {
  return PLACES.find((p) => Math.abs(p.latitude - r.latitude) < 0.01 && Math.abs(p.longitude - r.longitude) < 0.01 && p.utcOffset === r.utcOffset)?.name ?? null;
}

export const MONTHS = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'];
export const daysInMonth = (m: number) => (m === 2 ? 28 : [4, 6, 9, 11].includes(m) ? 30 : 31);
