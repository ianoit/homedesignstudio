/**
 * Protocol types. Everything shared with Rust is generated from the Rust
 * definitions into `generated.ts` (see crates/hds-building/tests/bindings.rs);
 * this file adds UI constants and the app-shell `Bootstrap` type.
 */
export type * from './generated';
import type { AssetEntry, ConverterInfo, End, ModelChoice, FenceStyle, ImportOutcome, License, Mesh, RecentEntry, RecoveryInfo, RoomKind, RoofShape, FacadeStyle, Units, Update } from './generated';

export type Vec2 = [number, number];
export type Id = string;
/** Mesh buffers as typed-array views into the binary IPC payload. */
export type MeshData = Mesh;

/** Returned by the `bootstrap` command (apps/desktop/src-tauri/src/lib.rs). */
export interface Bootstrap { update: Update; recovery: RecoveryInfo | null; recent: RecentEntry[]; appVersion: string; startupError: string | null }

/** Returned by the asset library commands (apps/desktop/src-tauri/src/lib.rs). */
export interface LibraryState { entries: AssetEntry[]; folders: string[]; categories: string[]; converters: ConverterInfo[]; extensions: string[] }
export interface ImportResult { path: string; outcome: ImportOutcome | null; error: string | null }

/** Returned by the export commands (apps/desktop/src-tauri/src/lib.rs). */
export interface ExportReport { files: string[]; warnings: string[] }
/** One plan sheet as SVG with its paper size in millimetres. */
export interface SvgSheet { svg: string; width: number; height: number; warnings: string[] }

/** Returned by the agent commands (apps/desktop/src-tauri/src/agent.rs). `source` null: not connected. */
export interface AgentStatus { source: 'key' | 'environment' | 'claudeCode' | null; environment: boolean; claudeCode: boolean; model: string; models: ModelChoice[] }
export interface AgentOutcome { end: End | null; error: string | null; unsent: boolean }
export const CLAUDE_CODE_SETUP_URL = 'https://code.claude.com/docs/en/setup';
export const CLAUDE_KEYS_URL = 'https://platform.claude.com/settings/keys';

export const LICENSES: { license: License; label: string; note: string }[] = [
  { license: 'unknown', label: 'Unknown', note: 'Check the licence where you downloaded the model before using it in client work.' },
  { license: 'warehouse3d', label: '3D Warehouse General Model License', note: 'You may use the model in your designs and renders. You may not resell or redistribute the model on its own.' },
  { license: 'ownWork', label: 'Own work', note: 'You made this model.' },
  { license: 'cc0', label: 'CC0 (public domain)', note: 'No restrictions (e.g. Poly Haven).' },
  { license: 'ccBy', label: 'CC BY', note: 'Credit the author when you share work that uses it.' },
  { license: 'ccBySa', label: 'CC BY-SA', note: 'Credit the author; adaptations must use the same licence.' },
  { license: 'royaltyFree', label: 'Royalty-free', note: 'Bought or licensed for use in designs; check the seller’s terms.' },
  { license: 'other', label: 'Other', note: 'See the licence notes.' },
];

export const UNIT_CHOICES: { units: Units; label: string }[] = [
  { units: 'metres', label: 'Metres' },
  { units: 'centimetres', label: 'Centimetres' },
  { units: 'millimetres', label: 'Millimetres' },
  { units: 'inches', label: 'Inches' },
  { units: 'feet', label: 'Feet' },
];

export const WAREHOUSE_URL = 'https://3dwarehouse.sketchup.com/';
export const WAREHOUSE_HELP_URL = 'https://help.sketchup.com/en/3d-warehouse/downloading-model-file-formats';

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
