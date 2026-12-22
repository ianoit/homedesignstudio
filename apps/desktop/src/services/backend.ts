/** Typed IPC client for the Rust backend. The only place that calls `invoke`. */
import { invoke } from '@tauri-apps/api/core';
import type { Bootstrap, Command, RecentEntry, ScenePatch, Snapshot, Update } from '../types/model';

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

export const backend = {
  bootstrap: () => call<Bootstrap>('bootstrap'),
  newProject: (name?: string) => call<Update>('new_project', { name: name ?? null }),
  openProject: (path: string) => call<Update>('open_project', { path }),
  saveProject: (path?: string) => call<Snapshot>('save_project', { path: path ?? null }),
  execute: (command: Command) => call<Update | null>('execute', { command }),
  undo: () => call<Update | null>('undo'),
  redo: () => call<Update | null>('redo'),
  fullScene: () => call<ScenePatch>('full_scene'),
  restoreRecovery: () => call<Update>('restore_recovery'),
  discardRecovery: () => call<void>('discard_recovery'),
  recentProjects: () => call<RecentEntry[]>('recent_projects'),
};
