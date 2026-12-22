/**
 * Asset library store: imported models kept in the app data folder
 * (crates/hds-assets/src/library.rs). Mirrors the backend; every change goes
 * through a backend command.
 */
import { create } from 'zustand';
import { backend } from '../services/backend';
import { useProject } from './project';
import type { AssetEntry, AssetPatch, ConverterInfo, ImportMeta } from '../types/model';

interface LibraryStore {
  loaded: boolean;
  entries: AssetEntry[];
  folders: string[];
  categories: string[];
  converters: ConverterInfo[];
  extensions: string[];
  /** Files being imported right now. */
  importing: string[];
  /** Object URLs of thumbnails by asset id. */
  thumbs: Record<string, string>;
  load: () => Promise<void>;
  detectConverters: () => Promise<void>;
  /** Import files; returns the ids of new or already-present entries. */
  importFiles: (paths: string[], meta?: ImportMeta) => Promise<string[]>;
  update: (id: string, patch: AssetPatch) => Promise<boolean>;
  remove: (id: string) => Promise<boolean>;
  addFolder: (name: string) => Promise<void>;
  renameFolder: (from: string, to: string | null) => Promise<void>;
  thumbnail: (id: string) => void;
}

const fileName = (p: string) => p.split(/[\\/]/).pop() ?? p;
const pending = new Set<string>();

export const useLibrary = create<LibraryStore>((set, get) => {
  const fail = (e: unknown) => useProject.getState().notify((e as Error).message);
  const apply = (s: { entries: AssetEntry[]; folders: string[]; categories: string[]; converters: ConverterInfo[]; extensions: string[] }) =>
    set({ loaded: true, entries: s.entries, folders: s.folders, categories: s.categories, converters: s.converters, extensions: s.extensions });
  return {
    loaded: false,
    entries: [],
    folders: [],
    categories: [],
    converters: [],
    extensions: [],
    importing: [],
    thumbs: {},
    load: async () => {
      try {
        apply(await backend.libraryList());
      } catch (e) {
        fail(e);
      }
    },
    detectConverters: async () => {
      try {
        apply(await backend.libraryDetectConverters());
      } catch (e) {
        fail(e);
      }
    },
    importFiles: async (paths, meta = {}) => {
      if (!paths.length) return [];
      set((s) => ({ importing: [...s.importing, ...paths] }));
      const ids: string[] = [];
      try {
        const results = await backend.libraryImport(paths, meta);
        const { notify } = useProject.getState();
        for (const r of results) {
          if (r.outcome) {
            ids.push(r.outcome.entry.id);
            if (r.outcome.duplicate) notify(`“${fileName(r.path)}” is already in the library as “${r.outcome.entry.name}”.`, 'info');
            else if (r.outcome.entry.import.warnings.length) notify(`${r.outcome.entry.name}: ${r.outcome.entry.import.warnings.join(' ')}`, 'info');
          } else if (r.error) {
            notify(`${fileName(r.path)}: ${r.error}`);
          }
        }
        apply(await backend.libraryList());
      } catch (e) {
        fail(e);
      } finally {
        set((s) => ({ importing: s.importing.filter((p) => !paths.includes(p)) }));
      }
      return ids;
    },
    update: async (id, patch) => {
      try {
        const e = await backend.libraryUpdate(id, patch);
        set((s) => ({ entries: s.entries.map((x) => (x.id === id ? e : x)), folders: e.folder && !s.folders.includes(e.folder) ? [...s.folders, e.folder].sort() : s.folders }));
        return true;
      } catch (e) {
        fail(e);
        return false;
      }
    },
    remove: async (id) => {
      try {
        await backend.libraryDelete(id);
        const url = get().thumbs[id];
        if (url) URL.revokeObjectURL(url);
        set((s) => {
          const thumbs = { ...s.thumbs };
          delete thumbs[id];
          return { entries: s.entries.filter((x) => x.id !== id), thumbs };
        });
        return true;
      } catch (e) {
        fail(e);
        return false;
      }
    },
    addFolder: async (name) => {
      try {
        apply(await backend.libraryAddFolder(name));
      } catch (e) {
        fail(e);
      }
    },
    renameFolder: async (from, to) => {
      try {
        apply(await backend.libraryRenameFolder(from, to));
      } catch (e) {
        fail(e);
      }
    },
    thumbnail: (id) => {
      if (get().thumbs[id] || pending.has(id)) return;
      pending.add(id);
      backend
        .libraryThumbnail(id)
        .then((bytes) => {
          const url = URL.createObjectURL(new Blob([bytes as BlobPart], { type: 'image/png' }));
          set((s) => ({ thumbs: { ...s.thumbs, [id]: url } }));
        })
        .catch(() => undefined)
        .finally(() => pending.delete(id));
    },
  };
});

/** Library entry by id (outside React). */
export const libraryEntry = (id: string): AssetEntry | undefined => useLibrary.getState().entries.find((e) => e.id === id);

export type LibraryFilter = { kind: 'all' } | { kind: 'favorites' } | { kind: 'recent' } | { kind: 'folder'; folder: string };

/** Search and filter library entries (name, category, tags, author, file). */
export function filterLibrary(entries: AssetEntry[], query: string, filter: LibraryFilter, category: string): AssetEntry[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  let out = entries.filter((e) => {
    if (category !== 'all' && e.category !== category) return false;
    if (filter.kind === 'favorites' && !e.favorite) return false;
    if (filter.kind === 'recent' && e.lastUsedUnix == null) return false;
    if (filter.kind === 'folder' && e.folder !== filter.folder) return false;
    const hay = `${e.name} ${e.category} ${e.tags.join(' ')} ${e.author ?? ''} ${e.fileName} ${e.import.format}`.toLowerCase();
    return words.every((w) => hay.includes(w));
  });
  if (filter.kind === 'recent') out = [...out].sort((a, b) => (b.lastUsedUnix ?? 0) - (a.lastUsedUnix ?? 0)).slice(0, 24);
  else out = [...out].sort((a, b) => Number(b.favorite) - Number(a.favorite) || a.name.localeCompare(b.name));
  return out;
}
