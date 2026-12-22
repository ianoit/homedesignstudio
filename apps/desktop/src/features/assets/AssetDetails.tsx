/** Details of a library asset: preview, metadata, licence, size and units. */
import { useState } from 'react';
import { ask } from '@tauri-apps/plugin-dialog';
import { useLibrary } from '../../stores/library';
import { useEditor } from '../../stores/editor';
import { LengthField, ReadOnly, Row, Section, SelectField, TextField, Toggle } from '../../components/fields';
import { LICENSES, UNIT_CHOICES, type AssetEntry, type LengthUnit, type License, type Units } from '../../types/model';
import { AssetThumb, openExternal, showAsset } from './AssetLibrary';
import { formatLength } from '../../lib/units';

export function formatBytes(n: number): string {
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(0)} KB`;
  return `${(n / 1024 / 1024).toFixed(1)} MB`;
}

const FORMAT_LABEL: Record<string, string> = {
  dae: 'COLLADA (.dae)', glb: 'glTF binary (.glb)', gltf: 'glTF (.gltf)', obj: 'Wavefront OBJ', stl: 'STL', fbx: 'FBX', '3ds': '3DS',
  ply: 'PLY', blend: 'Blender', usd: 'USD', usdz: 'USDZ', usdc: 'USD', usda: 'USD', abc: 'Alembic', x3d: 'X3D',
};

/** Scale a size so one axis becomes `v`, keeping proportions. */
export function resizeKeeping(size: [number, number, number], axis: number, v: number): [number, number, number] {
  const k = size[axis] > 1e-9 ? v / size[axis] : 1;
  return [size[0] * k, size[1] * k, size[2] * k];
}

/** Width/depth/height fields with an optional proportion lock. */
export function SizeFields({ size, unit, onCommit }: { size: [number, number, number]; unit: LengthUnit; onCommit: (s: [number, number, number]) => void }) {
  const [keep, setKeep] = useState(true);
  const set = (axis: number, v: number) => {
    if (keep) onCommit(resizeKeeping(size, axis, v));
    else onCommit(size.map((x, i) => (i === axis ? v : x)) as [number, number, number]);
  };
  return (
    <>
      <LengthField label="Width" value={size[0]} unit={unit} onCommit={(v) => set(0, v)} />
      <LengthField label="Depth" value={size[1]} unit={unit} onCommit={(v) => set(1, v)} />
      <LengthField label="Height" value={size[2]} unit={unit} onCommit={(v) => set(2, v)} />
      <Toggle label="Keep proportions" value={keep} onChange={setKeep} />
    </>
  );
}

export function AssetDetails({ entry, unit }: { entry: AssetEntry; unit: LengthUnit }) {
  const { update, remove, categories, folders } = useLibrary();
  const select = useEditor((s) => s.select);
  const setTool = useEditor((s) => s.setTool);
  const patch = (p: Parameters<typeof update>[1]) => void update(entry.id, p);
  const lic = LICENSES.find((l) => l.license === entry.license) ?? LICENSES[0];
  const imp = entry.import;
  const isWarehouse = entry.sourceUrl?.startsWith('https://3dwarehouse.sketchup.com/');
  return (
    <div data-testid="asset-details">
      <Section title={entry.name}>
        <div className="mb-2 grid place-items-center rounded-md bg-[var(--canvas)] p-2">
          <AssetThumb entry={entry} size={200} />
        </div>
        <button className="btn btn-primary mb-2 w-full" onClick={() => showAsset(entry.id)} data-testid="asset-place">Place in plan</button>
        <TextField label="Name" value={entry.name} onCommit={(v) => patch({ name: v })} />
        <Row label="Category">
          <div className="field">
            <input list="asset-categories" defaultValue={entry.category} key={entry.category}
              onBlur={(e) => e.target.value.trim() && e.target.value !== entry.category && patch({ category: e.target.value })}
              onKeyDown={(e) => e.key === 'Enter' && (e.target as HTMLInputElement).blur()} data-testid="asset-category-input" />
            <datalist id="asset-categories">{categories.map((c) => <option key={c} value={c} />)}</datalist>
          </div>
        </Row>
        <Row label="Folder">
          <div className="field">
            <input list="asset-folders" placeholder="None" defaultValue={entry.folder ?? ''} key={entry.folder ?? ''}
              onBlur={(e) => e.target.value.trim() !== (entry.folder ?? '') && patch({ folder: e.target.value })}
              onKeyDown={(e) => e.key === 'Enter' && (e.target as HTMLInputElement).blur()} data-testid="asset-folder-input" />
            <datalist id="asset-folders">{folders.map((c) => <option key={c} value={c} />)}</datalist>
          </div>
        </Row>
        <Row label="Tags" hint="Comma-separated words used by search.">
          <div className="field">
            <input defaultValue={entry.tags.join(', ')} key={entry.tags.join(',')} placeholder="e.g. oak, scandinavian"
              onBlur={(e) => e.target.value !== entry.tags.join(', ') && patch({ tags: e.target.value.split(',') })}
              onKeyDown={(e) => e.key === 'Enter' && (e.target as HTMLInputElement).blur()} data-testid="asset-tags-input" />
          </div>
        </Row>
        <Toggle label="Favourite" value={entry.favorite} onChange={(v) => patch({ favorite: v })} />
      </Section>
      <Section title="Size when placed">
        <SizeFields size={entry.size} unit={unit} onCommit={(size) => patch({ size })} />
        <SelectField<Units> label="File units" value={imp.units === 'auto' ? 'metres' : imp.units}
          options={UNIT_CHOICES.map((u) => ({ value: u.units, label: u.label }))} onChange={(units) => patch({ units })} />
        <p className="pb-2 text-[11px] text-[var(--muted)]" data-testid="asset-units-note">
          {imp.unitsFromFile ? 'Units stated by the file.' : 'The file does not state its units; check the size. Changing the units rescales the model.'}
          {' '}As imported: {formatLength(entry.nativeSize[0], unit)} × {formatLength(entry.nativeSize[1], unit)} × {formatLength(entry.nativeSize[2], unit)}.
        </p>
      </Section>
      <Section title="Licence and source">
        <SelectField<License> label="Licence" value={entry.license} options={LICENSES.map((l) => ({ value: l.license, label: l.label }))}
          onChange={(license) => patch({ license })} />
        <p className={`pb-2 text-[11px] ${entry.license === 'unknown' ? 'text-[#a15c00]' : 'text-[var(--muted)]'}`} data-testid="asset-license-note">{lic.note}</p>
        <TextFieldAllowEmpty label="Author" value={entry.author ?? ''} onCommit={(v) => patch({ author: v })} />
        <TextFieldAllowEmpty label="Source page" value={entry.sourceUrl ?? ''} placeholder="https://3dwarehouse.sketchup.com/model/…" onCommit={(v) => patch({ sourceUrl: v })} />
        {isWarehouse && <button className="link mb-2 text-[12px]" onClick={() => openExternal(entry.sourceUrl!)}>Open the model page</button>}
        {entry.licenseNote && (
          <details className="mb-2 text-[11px] text-[var(--muted)]">
            <summary className="cursor-pointer">Licence text found in the download</summary>
            <pre className="mt-1 max-h-40 overflow-auto whitespace-pre-wrap">{entry.licenseNote}</pre>
          </details>
        )}
      </Section>
      <Section title="File">
        <ReadOnly label="Format" value={`${FORMAT_LABEL[imp.format] ?? imp.format.toUpperCase()}${imp.container ? ` in .${imp.container}` : ''}${imp.convertedWith ? ` (via ${imp.convertedWith})` : ''}`} />
        <ReadOnly label="File" value={entry.fileName} />
        <ReadOnly label="File size" value={formatBytes(entry.fileSize)} />
        <ReadOnly label="Triangles" value={entry.triangles.toLocaleString()} />
        <ReadOnly label="Materials" value={`${entry.materials} (${entry.textures} textures)`} />
        {imp.authoringTool && <ReadOnly label="Made with" value={imp.authoringTool} />}
        <ReadOnly label="Added" value={new Date(entry.addedUnix * 1000).toLocaleDateString()} />
        {entry.lastUsedUnix != null && <ReadOnly label="Last used" value={new Date(entry.lastUsedUnix * 1000).toLocaleDateString()} />}
        {imp.warnings.length > 0 && (
          <ul className="mb-2 list-disc pl-4 text-[11px] text-[#a15c00]" data-testid="asset-warnings">
            {imp.warnings.map((w) => <li key={w}>{w}</li>)}
          </ul>
        )}
      </Section>
      <div className="px-4 pb-4">
        <button
          className="btn btn-danger w-full"
          data-testid="asset-delete"
          onClick={async () => {
            const ok = await ask(`Remove “${entry.name}” from the library? Projects that already use it keep their copy.`, { title: 'Remove model', kind: 'warning', okLabel: 'Remove', cancelLabel: 'Cancel' });
            if (ok && (await remove(entry.id))) {
              select(null);
              setTool('select');
            }
          }}
        >
          Remove from library
        </button>
      </div>
    </div>
  );
}

/** Text field whose value may be cleared (empty clears the field). */
function TextFieldAllowEmpty({ label, value, placeholder, onCommit }: { label: string; value: string; placeholder?: string; onCommit: (v: string) => void }) {
  return (
    <Row label={label}>
      <div className="field">
        <input defaultValue={value} key={value} placeholder={placeholder}
          onBlur={(e) => e.target.value.trim() !== value && onCommit(e.target.value.trim())}
          onKeyDown={(e) => e.key === 'Enter' && (e.target as HTMLInputElement).blur()} />
      </div>
    </Row>
  );
}
