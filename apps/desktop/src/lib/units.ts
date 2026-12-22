import type { LengthUnit } from '../types/model';

const FACTOR: Record<LengthUnit, number> = { millimeters: 1000, centimeters: 100, meters: 1 };
const SUFFIX: Record<LengthUnit, string> = { millimeters: 'mm', centimeters: 'cm', meters: 'm' };
const DECIMALS: Record<LengthUnit, number> = { millimeters: 0, centimeters: 1, meters: 2 };

/** Metres -> display value in `unit`. */
export const toUnit = (m: number, unit: LengthUnit) => m * FACTOR[unit];
/** Display value in `unit` -> metres. */
export const fromUnit = (v: number, unit: LengthUnit) => v / FACTOR[unit];
export const unitSuffix = (unit: LengthUnit) => SUFFIX[unit];

export function formatLength(m: number, unit: LengthUnit): string {
  const v = toUnit(m, unit);
  return `${Number(v.toFixed(DECIMALS[unit]))} ${SUFFIX[unit]}`;
}

export function formatArea(m2: number): string {
  return `${m2.toFixed(2)} m²`;
}

/**
 * Parse a user-entered length. Accepts an explicit suffix ("350 cm", "3.5m",
 * "3500mm"); otherwise the value is read in `unit`. Returns metres or null.
 */
export function parseLength(text: string, unit: LengthUnit): number | null {
  const m = text.trim().replace(',', '.').match(/^(-?\d*\.?\d+)\s*(mm|cm|m)?$/i);
  if (!m) return null;
  const v = parseFloat(m[1]);
  if (!Number.isFinite(v)) return null;
  const suffix = m[2]?.toLowerCase();
  const u: LengthUnit = suffix === 'mm' ? 'millimeters' : suffix === 'cm' ? 'centimeters' : suffix === 'm' ? 'meters' : unit;
  return fromUnit(v, u);
}
