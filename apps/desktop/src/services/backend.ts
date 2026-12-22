/** Typed IPC client for the Rust backend. The only place that calls `invoke`. */
import { invoke } from '@tauri-apps/api/core';
import type { Bootstrap, Command, MeshData, RecentEntry, ScenePatch, Snapshot, Update } from '../types/model';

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
};
