/**
 * Project store: a read-only mirror of the Rust engine state.
 * The frontend never edits the document locally; it sends commands and
 * applies the returned snapshot + scene patch.
 */
import { create } from 'zustand';
import { backend } from '../services/backend';
import { retryFailedAssetTextures } from '../lib/assetTextures';
import type { Command, SceneElement, ScenePatch, Snapshot, Update } from '../types/model';

export interface SceneEntry { element: SceneElement; rev: number }

interface Toast { id: number; message: string; tone: 'error' | 'info' }

interface ProjectState {
  snapshot: Snapshot | null;
  /** Scene elements by key. Mutated in place; `sceneVersion` signals changes. */
  scene: Map<string, SceneEntry>;
  sceneVersion: number;
  toasts: Toast[];
  applyUpdate: (u: Update) => void;
  setSnapshot: (s: Snapshot) => void;
  run: (c: Command) => Promise<boolean>;
  undo: () => Promise<void>;
  redo: () => Promise<void>;
  notify: (message: string, tone?: Toast['tone']) => void;
  dismiss: (id: number) => void;
}

let rev = 0;
let toastId = 0;

function applyScene(scene: Map<string, SceneEntry>, patch: ScenePatch) {
  if (patch.full) scene.clear();
  for (const k of patch.removed) scene.delete(k);
  for (const e of patch.upserts) scene.set(e.key, { element: e, rev: ++rev });
}

export const useProject = create<ProjectState>((set, get) => ({
  snapshot: null,
  scene: new Map(),
  sceneVersion: 0,
  toasts: [],
  applyUpdate: (u) => {
    const scene = get().scene;
    if (u.scene.full) retryFailedAssetTextures();
    applyScene(scene, u.scene);
    set((s) => ({ snapshot: u.snapshot, sceneVersion: s.sceneVersion + 1 }));
  },
  setSnapshot: (snapshot) => set({ snapshot }),
  run: async (c) => {
    try {
      const u = await backend.execute(c);
      if (u) get().applyUpdate(u);
      return true;
    } catch (e) {
      get().notify((e as Error).message);
      return false;
    }
  },
  undo: async () => {
    try {
      const u = await backend.undo();
      if (u) get().applyUpdate(u);
    } catch (e) {
      get().notify((e as Error).message);
    }
  },
  redo: async () => {
    try {
      const u = await backend.redo();
      if (u) get().applyUpdate(u);
    } catch (e) {
      get().notify((e as Error).message);
    }
  },
  notify: (message, tone = 'error') => {
    const id = ++toastId;
    set((s) => ({ toasts: [...s.toasts, { id, message, tone }] }));
    setTimeout(() => get().dismiss(id), 5000);
  },
  dismiss: (id) => set((s) => ({ toasts: s.toasts.filter((t) => t.id !== id) })),
}));

/** Convenience selectors. */
export const useDoc = () => useProject((s) => s.snapshot?.document ?? null);
