/**
 * Protocol types. Everything shared with Rust is generated from the Rust
 * definitions into `generated.ts` (see crates/hds-building/tests/bindings.rs);
 * this file adds UI constants and the app-shell `Bootstrap` type.
 */
export type * from './generated';
import type { FenceStyle, Mesh, RecentEntry, RecoveryInfo, RoomKind, RoofShape, FacadeStyle, Update } from './generated';

export type Vec2 = [number, number];
export type Id = string;
/** Mesh buffers as typed-array views into the binary IPC payload. */
export type MeshData = Mesh;

/** Returned by the `bootstrap` command (apps/desktop/src-tauri/src/lib.rs). */
export interface Bootstrap { update: Update; recovery: RecoveryInfo | null; recent: RecentEntry[]; appVersion: string; startupError: string | null }

export const ROOM_KINDS: { kind: RoomKind; label: string }[] = [
  { kind: 'generic', label: 'Room' },
  { kind: 'livingRoom', label: 'Living room' },
  { kind: 'bedroom', label: 'Bedroom' },
  { kind: 'bathroom', label: 'Bathroom' },
  { kind: 'kitchen', label: 'Kitchen' },
  { kind: 'diningRoom', label: 'Dining room' },
  { kind: 'garage', label: 'Garage' },
  { kind: 'laundry', label: 'Laundry room' },
  { kind: 'office', label: 'Office' },
  { kind: 'storage', label: 'Storage room' },
  { kind: 'balcony', label: 'Balcony' },
];

export const FENCE_STYLES: { style: FenceStyle; label: string }[] = [
  { style: 'picket', label: 'Picket' },
  { style: 'slats', label: 'Horizontal slats' },
  { style: 'panel', label: 'Solid panels' },
  { style: 'rail', label: 'Ranch rails' },
  { style: 'masonry', label: 'Garden wall' },
];

export const ROOF_SHAPES: { shape: RoofShape; label: string }[] = [
  { shape: 'gable', label: 'Gable' },
  { shape: 'hip', label: 'Hip' },
  { shape: 'flat', label: 'Flat' },
  { shape: 'shed', label: 'Shed (lean-to)' },
  { shape: 'pyramid', label: 'Pyramid' },
  { shape: 'mansard', label: 'Mansard' },
];

/** Mirrors crates/hds-core/src/styles.rs (labels and summaries for the UI). */
export const FACADE_STYLES: { style: FacadeStyle; label: string; summary: string }[] = [
  { style: 'modernMinimalist', label: 'Modern minimalist', summary: 'White plaster, black frames, flat roof' },
  { style: 'tropicalModern', label: 'Tropical modern', summary: 'White plaster, deep 1 m overhang, 30° slate hip roof' },
  { style: 'scandinavian', label: 'Scandinavian', summary: 'White walls, oak doors, steep 40° metal gable' },
  { style: 'industrial', label: 'Industrial', summary: 'Red brick, black steel, 10° metal shed roof' },
  { style: 'contemporary', label: 'Contemporary', summary: 'Textured plaster, aluminium frames, low shed roof' },
  { style: 'classic', label: 'Classic', summary: 'Cream plaster, white frames, 30° clay hip roof' },
  { style: 'mediterranean', label: 'Mediterranean', summary: 'White plaster, walnut frames, 22° terracotta hip' },
  { style: 'traditionalIndonesian', label: 'Traditional Indonesian', summary: 'Wood cladding, 40° clay gable, 1 m overhang' },
  { style: 'japaneseMinimalist', label: 'Japanese minimalist', summary: 'White plaster, oak frames, 25° slate gable' },
];
