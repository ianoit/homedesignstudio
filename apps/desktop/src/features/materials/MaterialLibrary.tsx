/** Searchable material library with category filter and swatches. */
import { useMemo, useState } from 'react';
import { useProject } from '../../stores/project';
import { useEditor } from '../../stores/editor';
import { parsePattern, swatch } from '../../lib/textures';
import { texturePreview, useAssetTextures } from '../../lib/assetTextures';
import { importTexture } from '../project/actions';
import type { Material, MaterialCategory } from '../../types/model';

const CATEGORY_LABELS: Record<string, string> = {
  paint: 'Paint', concrete: 'Concrete', brick: 'Brick', stone: 'Stone', ceramic: 'Ceramic', wood: 'Wood', glass: 'Glass',
  metal: 'Metal', marble: 'Marble', granite: 'Granite', roofTile: 'Roof tiles', fabric: 'Fabric', grass: 'Grass', soil: 'Soil', water: 'Water',
};

/** Categories a user's own material can have (they decide where it is offered). */
export const MATERIAL_CATEGORIES = Object.entries(CATEGORY_LABELS).map(([value, label]) => ({ value: value as MaterialCategory, label }));

/** Preview of a material: its pattern, its picture, or its colour. */
export function MaterialSwatch({ m, className }: { m: Material; className?: string }) {
  useAssetTextures((s) => s.version); // pictures load after the first render
  const src = (m.texture?.startsWith('image:') && texturePreview(m.texture, m.color)) || swatch(parsePattern(m.texture), m.color);
  return <img src={src} alt="" className={className} style={{ opacity: m.opacity < 1 ? 0.6 : 1 }} />;
}

export function MaterialLibrary() {
  const materials = useProject((s) => s.snapshot?.document.materials);
  const { selection, select } = useEditor();
  const [q, setQ] = useState('');
  const [cat, setCat] = useState('all');
  const list = useMemo(() => {
    // Materials of imported models belong to their models.
    const all = Object.values(materials ?? {}).filter((m) => m.category !== 'imported');
    return all
      .filter((m) => cat === 'all' || m.category === cat)
      .filter((m) => m.name.toLowerCase().includes(q.trim().toLowerCase()))
      .sort((a, b) => a.category.localeCompare(b.category) || a.name.localeCompare(b.name));
  }, [materials, q, cat]);
  const cats = useMemo(() => [...new Set(Object.values(materials ?? {}).map((m) => m.category))].filter((c) => c !== 'imported').sort(), [materials]);
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex flex-col gap-2 px-2">
        <button className="btn w-full" onClick={() => void importTexture()} title="Use a photo or picture (PNG, JPEG) as a wall, floor or roof finish" data-testid="import-texture">Import texture…</button>
        <div className="field"><input placeholder="Search materials" value={q} onChange={(e) => setQ(e.target.value)} /></div>
        <select className="select" value={cat} onChange={(e) => setCat(e.target.value)}>
          <option value="all">All categories</option>
          {cats.map((c) => <option key={c} value={c}>{CATEGORY_LABELS[c] ?? c}</option>)}
        </select>
      </div>
      <div className="mt-2 min-h-0 flex-1 overflow-y-auto px-2 pb-2">
        {list.map((m) => {
          const on = selection?.type === 'material' && selection.id === m.id;
          return (
            <button key={m.id} className={`mat-row ${on ? 'mat-row-on' : ''}`} onClick={() => select({ type: 'material', id: m.id })} title="Edit material">
              <MaterialSwatch m={m} />
              <span className="min-w-0">
                <span className="block truncate">{m.name}</span>
                <span className="block text-[11px] text-[var(--muted)]">{CATEGORY_LABELS[m.category] ?? m.category}</span>
              </span>
            </button>
          );
        })}
        {list.length === 0 && <p className="help">No materials match.</p>}
      </div>
      <p className="help !mt-0">Select a material to edit it. Changes apply everywhere it is used.</p>
    </div>
  );
}
