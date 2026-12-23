/**
 * Export dialog: floor plans (PDF, SVG, DXF, PNG), elevations, 3D model
 * (GLB, glTF, OBJ, STL), pictures, schedules and quantities, and the
 * presentation set. Choices are remembered while the app runs.
 */
import { useEffect, useState, type ReactNode } from 'react';
import { useProject } from '../../stores/project';
import { useEditor, type ExportPage } from '../../stores/editor';
import { backend } from '../../services/backend';
import type { LevelId, ModelOptions, Paper, PlanOptions, PresentationOptions, RenderPreset, Report, ReportTable, SheetOptions } from '../../types/model';
import { PRESETS, PRESET_ORDER } from '../../lib/render';
import { ELEV_SIDES, type ElevSide } from '../../lib/elevation';
import { exportElevations, exportModel, exportPicture, exportPlans, exportPresentation, exportReport, type PlanFormat } from './actions';

const PAGES: { page: ExportPage; label: string; hint: string }[] = [
  { page: 'plans', label: 'Floor plans', hint: 'PDF, SVG, DXF or PNG' },
  { page: 'elevations', label: 'Elevations', hint: 'PDF or PNG' },
  { page: 'model', label: '3D model', hint: 'GLB, glTF, OBJ or STL' },
  { page: 'image', label: 'Picture', hint: 'High-resolution render' },
  { page: 'reports', label: 'Schedules', hint: 'Rooms, quantities, materials' },
  { page: 'presentation', label: 'Presentation', hint: 'One PDF with everything' },
];

const PAPERS: Paper[] = ['a4', 'a3', 'a2', 'a1', 'letter', 'tabloid'];
const PAPER_LABEL: Record<Paper, string> = { a4: 'A4', a3: 'A3', a2: 'A2', a1: 'A1', letter: 'Letter', tabloid: 'Tabloid' };
const SCALES = [0, 20, 50, 100, 200, 500];

/** Remembered choices (module state: kept while the app runs). */
const prefs = {
  planFormat: 'pdf' as PlanFormat,
  plan: { furniture: true, roomNames: true, roomAreas: true, dimensions: true, annotations: true, roofs: true, site: true, colour: true } as PlanOptions,
  sheet: { paper: 'a3', landscape: true, scale: 0, titleBlock: true } as SheetOptions,
  dpi: 200,
  model: { format: 'glb', levels: null, furniture: true, ceilings: false, roofs: true, stlScale: 100 } as ModelOptions,
  picture: { width: 2560, height: 1440, view: '', preset: 'presentation' as RenderPreset, format: 'png' as 'png' | 'jpeg' },
  elevation: { format: 'pdf' as 'pdf' | 'png', side: 'front' as ElevSide, pxPerM: 120 },
  presentation: { plans: true, elevations: true, views: true, schedule: true, current: true, viewIds: [] as string[] },
};

function usePref<K extends keyof typeof prefs>(k: K): [(typeof prefs)[K], (v: (typeof prefs)[K]) => void] {
  const [v, setV] = useState(prefs[k]);
  return [v, (x) => { prefs[k] = x; setV(x); }];
}

function Check({ label, value, onChange, testid }: { label: string; value: boolean; onChange: (v: boolean) => void; testid?: string }) {
  return (
    <label className="check">
      <input type="checkbox" checked={value} onChange={(e) => onChange(e.target.checked)} data-testid={testid} />
      {label}
    </label>
  );
}

function Field({ label, children }: { label: string; children: ReactNode }) {
  return (
    <label className="export-field">
      <span>{label}</span>
      {children}
    </label>
  );
}

function Segmented<T extends string>({ value, options, onChange, label }: { value: T; options: { value: T; label: string }[]; onChange: (v: T) => void; label: string }) {
  return (
    <div className="segmented" role="tablist" aria-label={label}>
      {options.map((o) => (
        <button key={o.value} role="tab" aria-selected={value === o.value} className={value === o.value ? 'on' : ''} onClick={() => onChange(o.value)}>
          {o.label}
        </button>
      ))}
    </div>
  );
}

function SheetFields({ sheet, setSheet, scale = true, scaleLabel = 'Scale' }: { sheet: SheetOptions; setSheet: (s: SheetOptions) => void; scale?: boolean; scaleLabel?: string }) {
  return (
    <div className="export-grid">
      <Field label="Paper">
        <select className="select" value={sheet.paper} onChange={(e) => setSheet({ ...sheet, paper: e.target.value as Paper })} aria-label="Paper">
          {PAPERS.map((p) => <option key={p} value={p}>{PAPER_LABEL[p]}</option>)}
        </select>
      </Field>
      <Field label="Orientation">
        <select className="select" value={sheet.landscape ? 'l' : 'p'} onChange={(e) => setSheet({ ...sheet, landscape: e.target.value === 'l' })} aria-label="Orientation">
          <option value="l">Landscape</option>
          <option value="p">Portrait</option>
        </select>
      </Field>
      {scale && (
        <Field label={scaleLabel}>
          <select className="select" value={sheet.scale} onChange={(e) => setSheet({ ...sheet, scale: Number(e.target.value) })} aria-label="Scale">
            {SCALES.map((n) => <option key={n} value={n}>{n === 0 ? 'Fit to paper' : `1:${n}`}</option>)}
          </select>
        </Field>
      )}
      <Field label="Title block">
        <select className="select" value={sheet.titleBlock ? 'y' : 'n'} onChange={(e) => setSheet({ ...sheet, titleBlock: e.target.value === 'y' })} aria-label="Title block">
          <option value="y">Border and title block</option>
          <option value="n">Drawing only</option>
        </select>
      </Field>
    </div>
  );
}

function PlanContent({ plan, setPlan }: { plan: PlanOptions; setPlan: (p: PlanOptions) => void }) {
  const c = (k: keyof PlanOptions, label: string) => <Check label={label} value={plan[k]} onChange={(v) => setPlan({ ...plan, [k]: v })} testid={`plan-${k}`} />;
  return (
    <div className="check-grid">
      {c('furniture', 'Furniture')}
      {c('roomNames', 'Room names')}
      {c('roomAreas', 'Room areas')}
      {c('dimensions', 'Dimensions')}
      {c('annotations', 'Notes and measurements')}
      {c('roofs', 'Roof outlines')}
      {c('site', 'Fences and garden structures')}
      {c('colour', 'Colour (off: black and white)')}
    </div>
  );
}

function PlansPage() {
  const levels = useProject((s) => s.snapshot?.document.levels ?? []);
  const [format, setFormat] = usePref('planFormat');
  const [plan, setPlan] = usePref('plan');
  const [sheet, setSheet] = usePref('sheet');
  const [dpi, setDpi] = usePref('dpi');
  const [chosen, setChosen] = useState<LevelId[]>(() => levels.filter((l) => l.visible).map((l) => l.id));
  const [busy, setBusy] = useState(false);
  const go = async () => {
    setBusy(true);
    await exportPlans(format, levels.map((l) => l.id).filter((id) => chosen.includes(id)), plan, sheet, dpi);
    setBusy(false);
  };
  return (
    <>
      <Segmented label="Format" value={format} onChange={setFormat} options={[{ value: 'pdf', label: 'PDF' }, { value: 'svg', label: 'SVG' }, { value: 'dxf', label: 'DXF (CAD)' }, { value: 'png', label: 'PNG' }]} />
      <p className="export-hint">
        {format === 'pdf' && 'One page per floor, to scale, with a title block. For printing and sharing.'}
        {format === 'svg' && 'One vector file per floor, with layers. Opens in Inkscape, Illustrator and browsers.'}
        {format === 'dxf' && 'For AutoCAD, LibreCAD, DraftSight and other CAD programs. Real coordinates in millimetres; each floor on its own layers.'}
        {format === 'png' && 'One picture per floor at the chosen resolution.'}
      </p>
      <h4>Floors</h4>
      <div className="check-grid">
        {[...levels].reverse().map((l) => (
          <Check key={l.id} label={l.name} value={chosen.includes(l.id)} onChange={(v) => setChosen(v ? [...chosen, l.id] : chosen.filter((x) => x !== l.id))} testid={`floor-${l.name}`} />
        ))}
      </div>
      <h4>Show</h4>
      <PlanContent plan={plan} setPlan={setPlan} />
      {format === 'dxf' ? (
        <div className="export-grid">
          <Field label="Text size for">
            <select className="select" value={sheet.scale || 100} onChange={(e) => setSheet({ ...sheet, scale: Number(e.target.value) })} aria-label="Scale">
              {SCALES.filter((n) => n).map((n) => <option key={n} value={n}>{`1:${n} prints`}</option>)}
            </select>
          </Field>
        </div>
      ) : (
        <>
          <h4>Sheet</h4>
          <SheetFields sheet={sheet} setSheet={setSheet} />
          {format === 'png' && (
            <div className="export-grid">
              <Field label="Resolution">
                <select className="select" value={dpi} onChange={(e) => setDpi(Number(e.target.value))} aria-label="Resolution">
                  {[100, 150, 200, 300].map((d) => <option key={d} value={d}>{d} dpi</option>)}
                </select>
              </Field>
            </div>
          )}
        </>
      )}
      <Footer busy={busy} disabled={!chosen.length} onExport={go} label={`Export ${format.toUpperCase()}…`} />
    </>
  );
}

function ElevationsPage() {
  const [e, setE] = usePref('elevation');
  const [sheet, setSheet] = usePref('sheet');
  const [busy, setBusy] = useState(false);
  const go = async () => {
    setBusy(true);
    await exportElevations(e.format, e.side, sheet, e.pxPerM);
    setBusy(false);
  };
  return (
    <>
      <Segmented label="Format" value={e.format} onChange={(format) => setE({ ...e, format })} options={[{ value: 'pdf', label: 'PDF (all four)' }, { value: 'png', label: 'PNG (one side)' }]} />
      <p className="export-hint">Elevations are drawn from the 3D model, so roofs, openings and balconies match exactly. PDF sheets are to scale with floor levels and overall dimensions.</p>
      {e.format === 'png' ? (
        <div className="export-grid">
          <Field label="Side">
            <select className="select" value={e.side} onChange={(x) => setE({ ...e, side: x.target.value as ElevSide })} aria-label="Side">
              {ELEV_SIDES.map((s) => <option key={s} value={s}>{s[0].toUpperCase() + s.slice(1)}</option>)}
            </select>
          </Field>
        </div>
      ) : (
        <SheetFields sheet={sheet} setSheet={setSheet} />
      )}
      <div className="export-grid">
        <Field label="Detail">
          <select className="select" value={e.pxPerM} onChange={(x) => setE({ ...e, pxPerM: Number(x.target.value) })} aria-label="Detail">
            <option value={80}>Normal</option>
            <option value={120}>Fine</option>
            <option value={200}>Very fine</option>
          </select>
        </Field>
      </div>
      <Footer busy={busy} onExport={go} label={e.format === 'pdf' ? 'Export PDF…' : 'Export PNG…'} />
    </>
  );
}

function ModelPage() {
  const level = useEditor((s) => s.levelId);
  const levels = useProject((s) => s.snapshot?.document.levels ?? []);
  const [m, setM] = usePref('model');
  const [busy, setBusy] = useState(false);
  const current = level ?? levels[0]?.id;
  const go = async () => {
    setBusy(true);
    await exportModel(m);
    setBusy(false);
  };
  return (
    <>
      <Segmented label="Format" value={m.format} onChange={(format) => setM({ ...m, format })}
        options={[{ value: 'glb', label: 'GLB' }, { value: 'gltf', label: 'glTF' }, { value: 'obj', label: 'OBJ' }, { value: 'stl', label: 'STL' }]} />
      <p className="export-hint">
        {m.format === 'glb' && 'One file with materials and textures. Opens in Blender, SketchUp (glTF importer), Unreal, Unity, three.js and Windows 3D Viewer.'}
        {m.format === 'gltf' && 'glTF with a separate .bin and texture images next to it.'}
        {m.format === 'obj' && 'Widely supported mesh format with an .mtl material file and texture images. Metres, Y up.'}
        {m.format === 'stl' && 'Geometry only, for 3D printing: millimetres, Z up, at the chosen scale. Glass is left out.'}
      </p>
      <div className="export-grid">
        <Field label="Floors">
          <select className="select" value={m.levels ? 'current' : 'all'} onChange={(e) => setM({ ...m, levels: e.target.value === 'all' ? null : current ? [current] : null })} aria-label="Floors">
            <option value="all">All visible floors</option>
            <option value="current">Current floor only</option>
          </select>
        </Field>
        {m.format === 'stl' && (
          <Field label="Scale">
            <select className="select" value={m.stlScale} onChange={(e) => setM({ ...m, stlScale: Number(e.target.value) })} aria-label="STL scale">
              {[1, 50, 100, 200, 500].map((n) => <option key={n} value={n}>{n === 1 ? 'Full size' : `1:${n}`}</option>)}
            </select>
          </Field>
        )}
      </div>
      <div className="check-grid">
        <Check label="Furniture and lamps" value={m.furniture} onChange={(v) => setM({ ...m, furniture: v })} testid="model-furniture" />
        <Check label="Roofs" value={m.roofs} onChange={(v) => setM({ ...m, roofs: v })} testid="model-roofs" />
        <Check label="Ceilings" value={m.ceilings} onChange={(v) => setM({ ...m, ceilings: v })} testid="model-ceilings" />
      </div>
      <Footer busy={busy} onExport={go} label={`Export ${m.format.toUpperCase()}…`} />
    </>
  );
}

const SIZES = [
  { w: 1920, h: 1080, label: 'Full HD (1920 × 1080)' },
  { w: 2560, h: 1440, label: 'QHD (2560 × 1440)' },
  { w: 3840, h: 2160, label: '4K (3840 × 2160)' },
  { w: 3000, h: 2000, label: 'Print 3:2 (3000 × 2000)' },
  { w: 2400, h: 2400, label: 'Square (2400 × 2400)' },
];

function ImagePage() {
  const views = useProject((s) => s.snapshot?.document.views ?? []);
  const [p, setP] = usePref('picture');
  const [busy, setBusy] = useState(false);
  const size = SIZES.findIndex((s) => s.w === p.width && s.h === p.height);
  const go = async () => {
    setBusy(true);
    await exportPicture({ width: p.width, height: p.height, view: views.find((v) => v.id === p.view) ?? null, preset: p.preset, format: p.format });
    setBusy(false);
  };
  return (
    <>
      <p className="export-hint">Renders the 3D model at high resolution, without the grid and handles. Views with their own time of day are lit at that time.</p>
      <div className="export-grid">
        <Field label="Camera">
          <select className="select" value={p.view} onChange={(e) => setP({ ...p, view: e.target.value })} aria-label="Camera">
            <option value="">Current 3D view</option>
            {views.map((v) => <option key={v.id} value={v.id}>{v.name}</option>)}
          </select>
        </Field>
        <Field label="Size">
          <select className="select" value={size} onChange={(e) => { const s = SIZES[Number(e.target.value)]; setP({ ...p, width: s.w, height: s.h }); }} aria-label="Size">
            {SIZES.map((s, i) => <option key={s.label} value={i}>{s.label}</option>)}
          </select>
        </Field>
        <Field label="Quality">
          <select className="select" value={p.preset} onChange={(e) => setP({ ...p, preset: e.target.value as RenderPreset })} aria-label="Quality">
            {PRESET_ORDER.map((q) => <option key={q} value={q}>{PRESETS[q].label}</option>)}
          </select>
        </Field>
        <Field label="Format">
          <select className="select" value={p.format} onChange={(e) => setP({ ...p, format: e.target.value as 'png' | 'jpeg' })} aria-label="Picture format">
            <option value="png">PNG</option>
            <option value="jpeg">JPEG</option>
          </select>
        </Field>
      </div>
      <Footer busy={busy} onExport={go} label="Render picture…" />
    </>
  );
}

const TABLES: { table: ReportTable; label: string }[] = [
  { table: 'rooms', label: 'Rooms' },
  { table: 'quantities', label: 'Quantities' },
  { table: 'materials', label: 'Materials' },
  { table: 'levels', label: 'Floors' },
];

const n2 = (v: number) => v.toFixed(2);

function ReportsPage() {
  const revision = useProject((s) => s.snapshot?.revision);
  const [report, setReport] = useState<Report | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [table, setTable] = useState<ReportTable>('rooms');
  const [sheet, setSheet] = usePref('sheet');
  useEffect(() => {
    backend.reportData().then(setReport, (e) => setError((e as Error).message));
  }, [revision]);
  const rows: { head: string[]; right: number[]; body: string[][] } = !report
    ? { head: [], right: [], body: [] }
    : table === 'rooms'
      ? { head: ['Floor', 'Room', 'Net m²', 'Gross m²', 'Perimeter m', 'Floor finish'], right: [2, 3, 4], body: report.rooms.map((r) => [r.level, r.name, n2(r.netArea), n2(r.grossArea), n2(r.perimeter), r.floor]) }
      : table === 'quantities'
        ? { head: ['Group', 'Item', 'Quantity', 'Unit'], right: [2], body: report.quantities.map((q) => [q.group, q.item, q.unit === 'pcs' ? String(q.quantity) : n2(q.quantity), q.unit]) }
        : table === 'materials'
          ? { head: ['Material', 'Used for', 'Area m²'], right: [2], body: report.materials.map((m) => [m.material, m.usedFor, n2(m.area)]) }
          : { head: ['Floor', 'Rooms', 'Net m²', 'Gross m²', 'Ext. walls m', 'Int. walls m'], right: [1, 2, 3, 4, 5], body: report.levels.map((l) => [l.name, String(l.rooms), n2(l.netArea), n2(l.grossArea), n2(l.exteriorWalls), n2(l.interiorWalls)]) };
  return (
    <>
      {report && (
        <p className="export-hint" data-testid="report-summary">
          {report.totals.rooms} rooms on {report.totals.levels} floor{report.totals.levels === 1 ? '' : 's'}, {n2(report.totals.netArea)} m² net floor area.
          Quantities are estimates from the model for planning a concept.
        </p>
      )}
      {error && <p className="export-hint text-[var(--danger)]">{error}</p>}
      <Segmented label="Table" value={table} onChange={setTable} options={TABLES.map((t) => ({ value: t.table, label: t.label }))} />
      <div className="report-table" data-testid="report-table">
        <table>
          <thead>
            <tr>{rows.head.map((h, i) => <th key={h} className={rows.right.includes(i) ? 'num' : ''}>{h}</th>)}</tr>
          </thead>
          <tbody>
            {rows.body.map((r, i) => (
              <tr key={i}>{r.map((c, j) => <td key={j} className={rows.right.includes(j) ? 'num' : ''}>{c}</td>)}</tr>
            ))}
            {report && rows.body.length === 0 && <tr><td colSpan={rows.head.length} className="muted">Nothing to list yet.</td></tr>}
          </tbody>
        </table>
      </div>
      <h4>PDF report</h4>
      <SheetFields sheet={sheet} setSheet={setSheet} scale={false} />
      <div className="export-footer">
        <button className="btn px-4" onClick={() => void exportReport(table, sheet)} data-testid="export-csv">Save table as CSV…</button>
        <button className="btn btn-primary px-4" onClick={() => void exportReport(null, sheet)} data-testid="export-report-pdf">Export PDF report…</button>
      </div>
    </>
  );
}

function PresentationPage() {
  const views = useProject((s) => s.snapshot?.document.views ?? []);
  const [c, setC] = usePref('presentation');
  const [sheet, setSheet] = usePref('sheet');
  const [plan] = usePref('plan');
  const [busy, setBusy] = useState(false);
  const chosen = views.filter((v) => c.viewIds.includes(v.id));
  const go = async () => {
    setBusy(true);
    const options: PresentationOptions = { sheet, plan, plans: c.plans, elevations: c.elevations, views: c.views, schedule: c.schedule };
    await exportPresentation({ options, views: c.views ? chosen : [], current: c.views && c.current, preset: 'presentation' });
    setBusy(false);
  };
  return (
    <>
      <p className="export-hint">A cover with the first 3D picture and key figures, then the floor plans, elevations, more 3D pictures and the room schedule, on titled sheets.</p>
      <div className="check-grid">
        <Check label="Floor plans" value={c.plans} onChange={(v) => setC({ ...c, plans: v })} testid="pres-plans" />
        <Check label="Elevations" value={c.elevations} onChange={(v) => setC({ ...c, elevations: v })} testid="pres-elevations" />
        <Check label="3D pictures" value={c.views} onChange={(v) => setC({ ...c, views: v })} testid="pres-views" />
        <Check label="Room schedule" value={c.schedule} onChange={(v) => setC({ ...c, schedule: v })} testid="pres-schedule" />
      </div>
      {c.views && (
        <>
          <h4>Pictures</h4>
          <div className="check-grid">
            <Check label="Current 3D view" value={c.current} onChange={(v) => setC({ ...c, current: v })} testid="pres-current" />
            {views.map((v) => (
              <Check key={v.id} label={v.name} value={c.viewIds.includes(v.id)} onChange={(on) => setC({ ...c, viewIds: on ? [...c.viewIds, v.id] : c.viewIds.filter((x) => x !== v.id) })} testid={`pres-view-${v.name}`} />
            ))}
          </div>
          {views.length === 0 && <p className="export-hint">Save views in the 3D view (Views) to add more pictures.</p>}
        </>
      )}
      <h4>Sheets</h4>
      <SheetFields sheet={sheet} setSheet={setSheet} />
      <Footer busy={busy} onExport={go} label="Export presentation PDF…" />
    </>
  );
}

function Footer({ busy, onExport, label, disabled }: { busy: boolean; onExport: () => void; label: string; disabled?: boolean }) {
  return (
    <div className="export-footer">
      <button className="btn btn-primary px-4" onClick={onExport} disabled={busy || disabled} data-testid="export-go">
        {busy ? 'Exporting…' : label}
      </button>
    </div>
  );
}

export function ExportDialog() {
  const page = useEditor((s) => s.exportPage);
  const set = useEditor((s) => s.set);
  useEffect(() => {
    if (!page) return;
    const k = (e: KeyboardEvent) => e.key === 'Escape' && set({ exportPage: null });
    window.addEventListener('keydown', k);
    return () => window.removeEventListener('keydown', k);
  }, [page, set]);
  if (!page) return null;
  return (
    <div className="modal-backdrop" onMouseDown={(e) => e.target === e.currentTarget && set({ exportPage: null })}>
      <div className="modal" role="dialog" aria-modal="true" aria-label="Export" data-testid="export-dialog">
        <nav className="modal-nav">
          <div className="modal-title">Export</div>
          {PAGES.map((p) => (
            <button key={p.page} className={`modal-tab ${page === p.page ? 'on' : ''}`} onClick={() => set({ exportPage: p.page })}>
              <span>{p.label}</span>
              <small>{p.hint}</small>
            </button>
          ))}
          <p className="modal-note">Exports are conceptual designs, not certified architectural or structural construction documents.</p>
        </nav>
        <section className="modal-body">
          <button className="modal-close" onClick={() => set({ exportPage: null })} aria-label="Close">×</button>
          <h3>{PAGES.find((p) => p.page === page)?.label}</h3>
          {page === 'plans' && <PlansPage />}
          {page === 'elevations' && <ElevationsPage />}
          {page === 'model' && <ModelPage />}
          {page === 'image' && <ImagePage />}
          {page === 'reports' && <ReportsPage />}
          {page === 'presentation' && <PresentationPage />}
        </section>
      </div>
    </div>
  );
}
