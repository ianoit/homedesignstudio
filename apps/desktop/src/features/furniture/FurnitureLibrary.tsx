/**
 * Searchable furniture catalog. Drag an item onto the plan or the 3D view,
 * or click it and then click in the plan to place it.
 */
import { useMemo, useState } from 'react';
import { useEditor } from '../../stores/editor';
import { FURNITURE_CATEGORIES, FURNITURE_MIME, searchCatalog } from '../../lib/furniture';
import type { CatalogItem, FurnitureCategory } from '../../types/model';
import { formatLength } from '../../lib/units';
import { useProject } from '../../stores/project';

/** Top-view symbol scaled into a square icon. */
export function FurnitureIcon({ item, size = 44 }: { item: CatalogItem; size?: number }) {
  const [w, d] = item.size;
  const s = Math.max(w, d);
  const pad = s * 0.08;
  return (
    <svg width={size} height={size} viewBox={`${-s / 2 - pad} ${-s / 2 - pad} ${s + 2 * pad} ${s + 2 * pad}`} aria-hidden>
      {item.symbol.map((poly, i) => (
        <polygon key={i} points={poly.map((p) => p.join(',')).join(' ')} fill={i === 0 ? '#efe9df' : 'none'} stroke="var(--symbol)"
          strokeWidth={1} strokeLinejoin="round" vectorEffect="non-scaling-stroke" />
      ))}
    </svg>
  );
}

export function FurnitureLibrary() {
  const { set, setTool, tool, furnitureKind } = useEditor();
  const unit = useProject((s) => s.snapshot?.document.settings.displayUnit ?? 'meters');
  const [q, setQ] = useState('');
  const [cat, setCat] = useState<FurnitureCategory | 'all'>('all');
  const items = useMemo(() => searchCatalog(q, cat), [q, cat]);
  const pick = (item: CatalogItem) => {
    setTool('furniture');
    set({ furnitureKind: item.kind });
  };
  return (
    <div className="flex min-h-0 flex-1 flex-col" data-testid="furniture-library">
      <div className="flex flex-col gap-2 px-2">
        <div className="field"><input placeholder="Search furniture" value={q} onChange={(e) => setQ(e.target.value)} data-testid="furniture-search" /></div>
        <select className="select" value={cat} onChange={(e) => setCat(e.target.value as FurnitureCategory | 'all')} data-testid="furniture-category">
          <option value="all">All categories</option>
          {FURNITURE_CATEGORIES.map((c) => <option key={c.id} value={c.id}>{c.label}</option>)}
        </select>
      </div>
      <div className="mt-2 grid min-h-0 flex-1 grid-cols-2 content-start gap-1.5 overflow-y-auto px-2 pb-2">
        {items.map((item) => {
          const on = tool === 'furniture' && furnitureKind === item.kind;
          return (
            <button
              key={item.kind}
              className={`tool !gap-1 !py-2 ${on ? 'tool-on' : ''}`}
              draggable
              onDragStart={(e) => {
                e.dataTransfer.setData(FURNITURE_MIME, item.kind);
                e.dataTransfer.effectAllowed = 'copy';
                set({ dragFurniture: item.kind });
              }}
              onDragEnd={() => set({ dragFurniture: null })}
              onClick={() => pick(item)}
              title={`${item.name}: ${formatLength(item.size[0], unit)} × ${formatLength(item.size[1], unit)} × ${formatLength(item.size[2], unit)}. Drag onto the plan or 3D view, or click and then click in the plan.`}
              data-testid={`furniture-${item.kind}`}
            >
              <FurnitureIcon item={item} />
              <span className="w-full truncate text-center">{item.name}</span>
            </button>
          );
        })}
        {items.length === 0 && <p className="help col-span-2">Nothing matches “{q}”.</p>}
      </div>
      <p className="help !mt-0">Drag an item onto the plan or the 3D view. Near a wall it turns and snaps against it (hold Alt to place freely).</p>
    </div>
  );
}
