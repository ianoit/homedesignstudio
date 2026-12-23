/** Typed IPC client for the Rust backend. The only place that calls `invoke`. */
import { invoke } from '@tauri-apps/api/core';
import type {
  AssetEntry, AssetPatch, Bootstrap, Command, ElevationFrame, ExportReport, ImportMeta, ImportResult, LevelId, LibraryState, MaterialCategory, MeshData, ModelOptions, PlanExportOptions,
  PlanOptions, PresentationOptions, RecentEntry, Report, ReportTable, ScenePatch, SheetOptions, Snapshot, SvgSheet, Update,
} from '../types/model';

export const isTauri = (): boolean => typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

/** Backend errors arrive as plain strings written for end users. */
function asError(e: unknown): Error {
  return e instanceof Error ? e : new Error(String(e));
}

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(cmd, args);
  } catch (e) {
    throw asError(e);
  }
}

/**
 * Decode a binary payload from `hds_geometry::mesh::encode_binary`:
 * `[u32 LE JSON length][JSON][padding to 4][binary]`. Each mesh in the JSON is
 * `{"$bin": [byteOffset, positions, normals, uvs, indices]}` and becomes
 * typed-array views into the binary section (no copying, no number parsing).
 */
export function decodeBinary<T>(buf: ArrayBuffer): T {
  const view = new DataView(buf);
  const jsonLen = view.getUint32(0, true);
  const text = new TextDecoder().decode(new Uint8Array(buf, 4, jsonLen));
  const base = Math.ceil((4 + jsonLen) / 4) * 4;
  return JSON.parse(text, (_key, value) => {
    if (value && typeof value === 'object' && Array.isArray(value.$bin)) {
      const [offset, np, nn, nu, ni] = value.$bin as number[];
      let at = base + offset;
      const f32 = (n: number) => {
        const a = new Float32Array(buf, at, n);
        at += n * 4;
        return a;
      };
      const positions = f32(np), normals = f32(nn), uvs = f32(nu);
      const indices = new Uint32Array(buf, at, ni);
      return { positions, normals, uvs, indices } satisfies MeshData;
    }
    return value;
  }) as T;
}

/** Raw byte responses (`tauri::ipc::Response`). */
async function callBytes(cmd: string, args?: Record<string, unknown>): Promise<Uint8Array> {
  const raw = await call<ArrayBuffer | number[]>(cmd, args);
  return raw instanceof ArrayBuffer ? new Uint8Array(raw) : new Uint8Array(raw);
}

/** Send raw bytes (no JSON encoding) with string headers (percent-encoded). */
async function callRaw<T>(cmd: string, data: Uint8Array, headers: Record<string, string>): Promise<T> {
  const enc: Record<string, string> = {};
  for (const [k, v] of Object.entries(headers)) enc[k] = encodeURIComponent(v);
  try {
    return await invoke<T>(cmd, data, { headers: enc });
  } catch (e) {
    throw asError(e);
  }
}

async function callBinary<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const raw = await call<ArrayBuffer | number[]>(cmd, args);
  // Tauri returns an ArrayBuffer for raw responses (number[] in old webviews).
  return decodeBinary<T>(raw instanceof ArrayBuffer ? raw : new Uint8Array(raw).buffer);
}

export const backend = {
  bootstrap: () => callBinary<Bootstrap>('bootstrap'),
  newProject: (name?: string) => callBinary<Update>('new_project', { name: name ?? null }),
  openProject: (path: string) => callBinary<Update>('open_project', { path }),
  saveProject: (path?: string) => call<Snapshot>('save_project', { path: path ?? null }),
  execute: (command: Command) => callBinary<Update | null>('execute', { command }),
  undo: () => callBinary<Update | null>('undo'),
  redo: () => callBinary<Update | null>('redo'),
  fullScene: () => callBinary<ScenePatch>('full_scene'),
  restoreRecovery: () => callBinary<Update>('restore_recovery'),
  discardRecovery: () => call<void>('discard_recovery'),
  recentProjects: () => call<RecentEntry[]>('recent_projects'),
  // Asset library (apps/desktop/src-tauri/src/lib.rs, crates/hds-assets).
  libraryList: () => call<LibraryState>('library_list'),
  libraryDetectConverters: () => call<LibraryState>('library_detect_converters'),
  libraryImport: (paths: string[], meta: ImportMeta = {}) => call<ImportResult[]>('library_import', { paths, meta }),
  libraryUpdate: (id: string, patch: AssetPatch) => call<AssetEntry>('library_update', { id, patch }),
  libraryDelete: (id: string) => call<void>('library_delete', { id }),
  libraryAddFolder: (name: string) => call<LibraryState>('library_add_folder', { name }),
  libraryRenameFolder: (from: string, to: string | null) => call<LibraryState>('library_rename_folder', { from, to }),
  libraryThumbnail: (id: string) => callBytes('library_thumbnail', { id }),
  placeAsset: (id: string, level: string, position: [number, number], rotation: number) =>
    callBinary<Update | null>('place_asset', { id, level, position, rotation }),
  assetTexture: (asset: string, file: string) => callBytes('asset_texture', { asset, file }),
  /** Add a picture file as a tiled material (`tile`: width of one repeat in metres). */
  importTexture: (path: string, category: MaterialCategory, tile: number) => callBinary<Update | null>('import_texture', { path, category, tile }),
  openExternal: (url: string) => call<void>('open_external', { url }),
  /** Write a UI error to the log file in the app data folder. */
  logClientError: (message: string) => call<void>('log_client_error', { message }),
  logFile: () => call<string | null>('log_file'),
  // Export (apps/desktop/src-tauri/src/lib.rs, crates/hds-export).
  /** Upload data (rendered pictures, textures) for the next export. */
  stageBlob: (key: string, data: Uint8Array) => callRaw<void>('stage_blob', data, { 'x-key': key }),
  clearStaged: () => call<void>('clear_staged'),
  /** Write a picture made in the UI to the chosen file. */
  writeExportFile: (path: string, data: Uint8Array) => callRaw<string>('write_export_file', data, { 'x-path': path }),
  exportPlans: (options: PlanExportOptions, path: string, date: string) => call<ExportReport>('export_plans', { options, path, date }),
  planSvg: (level: LevelId, plan: PlanOptions, sheet: SheetOptions, date: string) => call<SvgSheet>('plan_svg', { level, plan, sheet, date }),
  exportModel: (options: ModelOptions, path: string) => call<ExportReport>('export_model', { options, path }),
  reportData: () => call<Report>('report_data'),
  exportReport: (table: ReportTable | null, sheet: SheetOptions, path: string, date: string) => call<ExportReport>('export_report', { table, sheet, path, date }),
  exportElevations: (frames: ElevationFrame[], sheet: SheetOptions, path: string, date: string) => call<ExportReport>('export_elevations', { frames, sheet, path, date }),
  exportPresentation: (options: PresentationOptions, pictures: { title: string; key: string }[], frames: ElevationFrame[], path: string, date: string) =>
    call<ExportReport>('export_presentation', { options, pictures, frames, path, date }),
};
