/**
 * Imported-model library: import files (GLB/glTF, COLLADA, OBJ, STL, ZIP/KMZ
 * downloads, and FBX & co. through a local converter), browse with search,
 * categories, favourites, recently used and folders, and place models by
 * dragging or clicking. SketchUp models come from 3D Warehouse through the
 * user's browser: the app opens the site, the user downloads the "Collada
 * File" (allowed by the site and its licence), then imports the ZIP here.
 */
import { useEffect, useMemo, useState } from 'react';
import { open } from '@tauri-apps/plugin-dialog';
import { useEditor } from '../../stores/editor';
import { filterLibrary, useLibrary, type LibraryFilter } from '../../stores/library';
import { useProject } from '../../stores/project';
import { backend } from '../../services/backend';
import { assetKey, FURNITURE_MIME } from '../../lib/furniture';
import { formatLength } from '../../lib/units';
import { WAREHOUSE_HELP_URL, WAREHOUSE_URL, type AssetEntry } from '../../types/model';

export function AssetThumb({ entry, size = 72 }: { entry: AssetEntry; size?: number }) {
  const url = useLibrary((s) => s.thumbs[entry.id]);
  const load = useLibrary((s) => s.thumbnail);
  useEffect(() => load(entry.id), [entry.id, load]);
  return url ? (
    <img src={url} width={size} height={size} alt="" draggable={false} className="asset-thumb" />
  ) : (
    <span className="asset-thumb" style={{ width: size, height: size }} aria-hidden />
  );
}

/** Ask for model files and import them; selects the last one imported. */
export async function importWithDialog() {
  const lib = useLibrary.getState();
  if (!lib.loaded) await lib.load();
  const exts = useLibrary.getState().extensions;
  const picked = await open({ multiple: true, title: 'Import 3D models', filters: [{ name: '3D models and downloads', extensions: exts }] });
  const paths = picked === null ? [] : Array.isArray(picked) ? picked : [picked];
  const ids = await useLibrary.getState().importFiles(paths);
  if (ids.length) showAsset(ids[ids.length - 1]);
}

/** Show an asset's details and arm placing it. */
export function showAsset(id: string) {
  const ed = useEditor.getState();
  ed.set({ sidebarTab: 'furniture', furnitureSource: 'library' });
  ed.setTool('furniture');
  ed.set({ furnitureKind: assetKey(id) });
  ed.select({ type: 'libraryAsset', id });
}

export function openExternal(url: string) {
  backend.openExternal(url).catch((e) => useProject.getState().notify((e as Error).message));
}

export function AssetLibrary() {
  const { loaded, entries, folders, categories, importing, converters, load, addFolder } = useLibrary();
  const { tool, furnitureKind, set } = useEditor();
  const unit = useProject((s) => s.snapshot?.document.settings.displayUnit ?? 'meters');
  const [q, setQ] = useState('');
  const [filter, setFilter] = useState<LibraryFilter>({ kind: 'all' });
  const [cat, setCat] = useState('all');
  const [help, setHelp] = useState(false);
  const [folderName, setFolderName] = useState<string | null>(null);
  useEffect(() => {
    if (!loaded) void load();
  }, [loaded, load]);
  const list = useMemo(() => filterLibrary(entries, q, filter, cat), [entries, q, filter, cat]);
  const usedCats = useMemo(() => [...new Set([...categories, ...entries.map((e) => e.category)])].filter((c) => entries.some((e) => e.category === c)), [categories, entries]);
  const filterValue = filter.kind === 'folder' ? `folder:${filter.folder}` : filter.kind;
  const converter = converters.find((c) => c.path);

  const createFolder = () => {
    const name = folderName?.trim();
    setFolderName(null);
    if (name) {
      void addFolder(name);
      setFilter({ kind: 'folder', folder: name });
    }
  };

  return (
    <div className="flex min-h-0 flex-1 flex-col" data-testid="asset-library">
      <div className="flex flex-col gap-2 px-2">
        <div className="flex flex-col gap-1.5">
          <button className="btn btn-primary w-full" onClick={() => void importWithDialog()} disabled={importing.length > 0} data-testid="asset-import">
            {importing.length ? 'Importing…' : 'Import model…'}
          </button>
          <button className="btn w-full" onClick={() => openExternal(WAREHOUSE_URL)} title="Open SketchUp 3D Warehouse in your browser" data-testid="open-warehouse">Open SketchUp 3D Warehouse</button>
          <p className="m-0 text-[11px] text-[var(--muted)]" data-testid="warehouse-note">Opens Trimble’s website in your browser.</p>
        </div>
        <button className="link self-start text-[11px]" onClick={() => setHelp(!help)} data-testid="warehouse-help-toggle">
          {help ? 'Hide' : 'How to get SketchUp models'}
        </button>
        {help && (
          <div className="help !m-0" data-testid="warehouse-help">
            <ol className="ml-4 list-decimal space-y-1">
              <li>Click <b>3D Warehouse</b> and find a model in your browser.</li>
              <li>Choose <b>Download › Collada File (.dae)</b> (needs a free Trimble sign-in). SketchUp files (.skp) can’t be read directly; if you have SketchUp, open the model and use <b>File › Export › 3D Model</b> (COLLADA, OBJ or FBX).</li>
              <li>Drop the downloaded ZIP on this window, or click <b>Import model…</b>.</li>
              <li>Set the licence (usually “3D Warehouse General Model License”) and paste the model’s page address in its details.</li>
            </ol>
            <p className="mt-1">The app never downloads from websites itself. <button className="link" onClick={() => openExternal(WAREHOUSE_HELP_URL)}>3D Warehouse download formats</button></p>
            <p className="mt-1">
              {converter
                ? `FBX, 3DS, PLY, USD and .blend files are converted with ${converter.name}.`
                : 'To import FBX, 3DS, PLY, USD or .blend files, install Blender (free) and reopen this panel.'}
            </p>
          </div>
        )}
        <div className="field"><input placeholder="Search models" value={q} onChange={(e) => setQ(e.target.value)} data-testid="asset-search" /></div>
        <div className="flex flex-col gap-1.5">
          <select
            className="select w-full"
            value={filterValue}
            onChange={(e) => {
              const v = e.target.value;
              if (v === '+folder') setFolderName('');
              else setFilter(v.startsWith('folder:') ? { kind: 'folder', folder: v.slice(7) } : ({ kind: v } as LibraryFilter));
            }}
            data-testid="asset-filter"
          >
            <option value="all">All models</option>
            <option value="favorites">★ Favourites</option>
            <option value="recent">Recently used</option>
            {folders.map((f) => <option key={f} value={`folder:${f}`}>📁 {f}</option>)}
            <option value="+folder">New folder…</option>
          </select>
          <select className="select w-full" value={cat} onChange={(e) => setCat(e.target.value)} data-testid="asset-category">
            <option value="all">All categories</option>
            {usedCats.map((c) => <option key={c} value={c}>{c}</option>)}
          </select>
        </div>
        {folderName !== null && (
          <div className="field">
            <input autoFocus placeholder="New folder name, then Enter" value={folderName} onChange={(e) => setFolderName(e.target.value)} data-testid="asset-new-folder"
              onKeyDown={(e) => { if (e.key === 'Enter') createFolder(); if (e.key === 'Escape') setFolderName(null); }} onBlur={createFolder} />
          </div>
        )}
      </div>
      <div className="mt-2 grid min-h-0 flex-1 grid-cols-2 content-start gap-1.5 overflow-y-auto px-2 pb-2">
        {list.map((e) => {
          const on = tool === 'furniture' && furnitureKind === assetKey(e.id);
          return (
            <button
              key={e.id}
              className={`tool relative !gap-1 !py-2 ${on ? 'tool-on' : ''}`}
              draggable
              onDragStart={(ev) => {
                ev.dataTransfer.setData(FURNITURE_MIME, assetKey(e.id));
                ev.dataTransfer.effectAllowed = 'copy';
                set({ dragFurniture: assetKey(e.id) });
              }}
              onDragEnd={() => set({ dragFurniture: null })}
              onClick={() => showAsset(e.id)}
              title={`${e.name}: ${formatLength(e.size[0], unit)} × ${formatLength(e.size[1], unit)} × ${formatLength(e.size[2], unit)}. Drag onto the plan or 3D view, or click and then click in the plan.`}
              data-testid={`asset-${e.id}`}
            >
              {e.favorite && <span className="absolute right-1 top-0.5 text-[11px] text-[#c99a2e]" aria-label="Favourite">★</span>}
              <AssetThumb entry={e} />
              <span className="w-full truncate text-center">{e.name}</span>
            </button>
          );
        })}
        {loaded && entries.length === 0 && (
          <p className="help col-span-2" data-testid="asset-empty">
            No models yet. Import GLB, glTF, COLLADA (.dae), OBJ, STL or a ZIP download, or get SketchUp models from 3D Warehouse.
          </p>
        )}
        {entries.length > 0 && list.length === 0 && <p className="help col-span-2">No models match.</p>}
      </div>
      <p className="help !mt-0">Models are kept in your library on this computer and copied into a project when placed. Drop files on the window to import.</p>
    </div>
  );
}
