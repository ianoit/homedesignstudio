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

/** Counts states received as a whole; a resync that started before one is dropped. */
let generation = 0;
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
    // Changes by the user and by the Claude agent arrive on different ways;
    // one that comes after a newer one cannot be applied on top of it.
    if (!u.scene.full && isOlder(u.snapshot, get().snapshot)) return void resync();
    if (u.scene.full) generation++;
    if (u.scene.full) retryFailedAssetTextures();
    applyScene(scene, u.scene);
    set((s) => ({ snapshot: u.snapshot, sceneVersion: s.sceneVersion + 1 }));
  },
  setSnapshot: (snapshot) => {
    if (isOlder(snapshot, get().snapshot)) return void resync();
    set({ snapshot });
  },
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

const isOlder = (a: Snapshot, b: Snapshot | null) => !!b && a.revision < b.revision;

/** Fetch the whole state from the engine. */
async function resync() {
  const started = generation;
  try {
    const u = await backend.refresh();
    if (generation !== started) return;
    if (isOlder(u.snapshot, useProject.getState().snapshot)) return void resync();
    useProject.getState().applyUpdate(u);
  } catch (e) {
    useProject.getState().notify((e as Error).message);
  }
}

/** Convenience selectors. */
export const useDoc = () => useProject((s) => s.snapshot?.document ?? null);
