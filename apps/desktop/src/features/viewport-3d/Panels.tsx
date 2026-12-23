/**
 * Popovers over the 3D view: lighting (quality, date, time, place, north,
 * exposure) and saved camera views. Everything here is saved with the
 * project through commands, so it can be undone.
 */
import { useEffect, useRef, useState } from 'react';
import { useProject } from '../../stores/project';
import { useEditor } from '../../stores/editor';
import type { RenderPatch, RenderPreset, SavedView, SunInfo } from '../../types/model';
import { MONTHS, PLACES, PRESETS, PRESET_ORDER, daysInMonth, formatTime, placeOf } from '../../lib/render';
import { currentCamera } from '../../lib/capture';
import { LengthField, NumberField, Row, Toggle } from '../../components/fields';

const setRender = (patch: RenderPatch) => useProject.getState().run({ type: 'updateRender', patch });

/** Evening with the lamps on, or back to the earlier daytime. */
export async function toggleNight(sun: SunInfo) {
  const doc = useProject.getState().snapshot?.document;
  if (!doc) return;
  const ed = useEditor.getState();
  if (sun.daylight < 0.25) {
    await setRender({ time: ed.dayTime ?? 14 });
    ed.set({ dayTime: null, activeView: null });
  } else {
    ed.set({ dayTime: doc.render.time, activeView: null });
    await setRender({ time: 20.5 });
  }
}

/** Commits a slider value once it has stopped moving (one undo step per drag). */
function useSettled(value: number, commit: (v: number) => void, delay = 300) {
  const [v, setV] = useState(value);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  useEffect(() => setV(value), [value]);
  useEffect(() => () => { if (timer.current) clearTimeout(timer.current); }, []);
  const change = (x: number) => {
    setV(x);
    if (timer.current) clearTimeout(timer.current);
    timer.current = setTimeout(() => commit(x), delay);
  };
  return [v, change] as const;
}

const COMPASS = ['north', 'north-east', 'east', 'south-east', 'south', 'south-west', 'west', 'north-west'];
const compass = (az: number) => COMPASS[Math.round((((az % 360) + 360) % 360) / 45) % 8];

export function LightingPanel({ sun }: { sun: SunInfo }) {
  const r = useProject((s) => s.snapshot?.document.render);
  const [time, setTime] = useSettled(r?.time ?? 12, (t) => void setRender({ time: t }));
  const [exposure, setExposure] = useSettled(r?.exposure ?? 1, (e) => void setRender({ exposure: e }));
  if (!r) return null;
  const place = placeOf(r);
  return (
    <div className="popover right-3 top-12 w-[22rem]" data-testid="lighting-panel">
      <div className="popover-title">Lighting</div>
      <div className="mb-2">
        <div className="segmented segmented-fill w-full" role="tablist" aria-label="Render quality">
          {PRESET_ORDER.map((p: RenderPreset) => (
            <button key={p} role="tab" aria-selected={r.preset === p} className={r.preset === p ? 'on' : ''} onClick={() => void setRender({ preset: p })}>
              {PRESETS[p].label}
            </button>
          ))}
        </div>
        <p className="mt-1 text-[11px] text-[var(--muted)]">{PRESETS[r.preset].hint}</p>
      </div>
      <Row label="Time">
        <div className="flex flex-1 items-center gap-2">
          <input type="range" min={0} max={24} step={0.25} value={time} onChange={(e) => setTime(parseFloat(e.target.value))} className="flex-1" aria-label="Time of day" />
          <span className="w-11 text-right tabular-nums">{formatTime(time)}</span>
        </div>
      </Row>
      <Row label="Date">
        <div className="flex flex-1 gap-1">
          <select className="select w-14" value={r.day} onChange={(e) => void setRender({ day: Number(e.target.value) })} aria-label="Day">
            {Array.from({ length: daysInMonth(r.month) }, (_, i) => <option key={i} value={i + 1}>{i + 1}</option>)}
          </select>
          <select className="select flex-1" value={r.month} onChange={(e) => void setRender({ month: Number(e.target.value) })} aria-label="Month">
            {MONTHS.map((m, i) => <option key={m} value={i + 1}>{m}</option>)}
          </select>
        </div>
      </Row>
      <Row label="Place">
        <select
          className="select flex-1"
          value={place ?? ''}
          aria-label="Place"
          onChange={(e) => {
            const p = PLACES.find((x) => x.name === e.target.value);
            if (p) void setRender({ latitude: p.latitude, longitude: p.longitude, utcOffset: p.utcOffset });
          }}
        >
          {!place && <option value="">Custom location</option>}
          {PLACES.map((p) => <option key={p.name} value={p.name}>{p.name}</option>)}
        </select>
      </Row>
      <NumberField label="Latitude" value={r.latitude} suffix="°" onCommit={(v) => void setRender({ latitude: v })} />
      <NumberField label="Longitude" value={r.longitude} suffix="°" onCommit={(v) => void setRender({ longitude: v })} />
      <NumberField label="Time zone" value={r.utcOffset} suffix="h UTC" onCommit={(v) => void setRender({ utcOffset: v })} />
      <NumberField label="North" value={r.north} suffix="°" onCommit={(v) => void setRender({ north: v })} />
      <p className="-mt-1 mb-1 text-[11px] text-[var(--muted)]">Direction of north on the plan, clockwise from up.</p>
      <Row label="Exposure">
        <div className="flex flex-1 items-center gap-2">
          <input type="range" min={0.3} max={3} step={0.05} value={exposure} onChange={(e) => setExposure(parseFloat(e.target.value))} className="flex-1" aria-label="Exposure" />
          <span className="w-11 text-right tabular-nums">{exposure.toFixed(2)}</span>
        </div>
      </Row>
      <p className="mt-2 text-[12px] text-[var(--muted)]" data-testid="sun-readout">
        {sun.elevation > 0
          ? `Sun ${Math.round(sun.elevation)}° above the horizon, in the ${compass(sun.azimuth)}.`
          : 'The sun is below the horizon: lamps light the house.'}
      </p>
    </div>
  );
}

function ViewRow({ v }: { v: SavedView }) {
  const run = useProject((s) => s.run);
  const { activeView, requestView, set } = useEditor();
  const [renaming, setRenaming] = useState(false);
  const [name, setName] = useState(v.name);
  const go = () => {
    requestView({ position: v.position, target: v.target, fov: v.fov });
    set({ activeView: v.time != null ? v.id : null });
  };
  const update = () => {
    const c = currentCamera();
    if (c) void run({ type: 'updateView', id: v.id, patch: { position: c.position, target: c.target, fov: c.fov } });
  };
  return (
    <li className={`view-row ${activeView === v.id ? 'view-row-on' : ''}`} data-testid={`view-${v.name}`}>
      {renaming ? (
        <input
          className="field flex-1"
          autoFocus
          value={name}
          aria-label="View name"
          onChange={(e) => setName(e.target.value)}
          onBlur={() => {
            setRenaming(false);
            if (name.trim() && name !== v.name) void run({ type: 'updateView', id: v.id, patch: { name: name.trim() } });
            else setName(v.name);
          }}
          onKeyDown={(e) => {
            if (e.key === 'Enter') (e.target as HTMLInputElement).blur();
            if (e.key === 'Escape') { setName(v.name); setRenaming(false); }
          }}
        />
      ) : (
        <button className="flex-1 truncate text-left" onClick={go} onDoubleClick={() => setRenaming(true)} title="Go to this view (double-click to rename)">
          {v.name}
        </button>
      )}
      <select
        className="select w-20"
        value={v.time == null ? '' : String(v.time)}
        aria-label={`Time of ${v.name}`}
        title="Time of day for this view (pictures and presentations)"
        onChange={(e) => {
          const t = e.target.value === '' ? null : Number(e.target.value);
          void run({ type: 'updateView', id: v.id, patch: { time: t } });
          if (activeView === v.id && t == null) set({ activeView: null });
        }}
      >
        <option value="">Project</option>
        {[7, 9, 12, 15, 17.5, 19, 21].map((t) => <option key={t} value={String(t)}>{formatTime(t)}</option>)}
        {v.time != null && ![7, 9, 12, 15, 17.5, 19, 21].includes(v.time) && <option value={String(v.time)}>{formatTime(v.time)}</option>}
      </select>
      <button className="icon-btn" onClick={update} title="Replace with the current camera" aria-label={`Update ${v.name}`}>⟳</button>
      <button className="icon-btn" onClick={() => void run({ type: 'deleteView', id: v.id })} title="Delete view" aria-label={`Delete ${v.name}`}>×</button>
    </li>
  );
}

export function ViewsPanel() {
  const views = useProject((s) => s.snapshot?.document.views ?? NO_VIEWS);
  const run = useProject((s) => s.run);
  const [name, setName] = useState('');
  const save = () => {
    const c = currentCamera();
    if (!c) return;
    const n = name.trim() || `View ${views.length + 1}`;
    void run({ type: 'addView', name: n, position: c.position, target: c.target, fov: c.fov, time: null }).then((ok) => ok && setName(''));
  };
  return (
    <div className="popover right-3 top-12 w-80" data-testid="views-panel">
      <div className="popover-title">Saved views</div>
      <div className="mb-2 flex gap-1">
        <input
          className="field flex-1"
          placeholder={`View ${views.length + 1}`}
          value={name}
          aria-label="New view name"
          onChange={(e) => setName(e.target.value)}
          onKeyDown={(e) => e.key === 'Enter' && save()}
        />
        <button className="btn btn-primary px-3" onClick={save} data-testid="save-view">Save view</button>
      </div>
      {views.length === 0 ? (
        <p className="text-[12px] text-[var(--muted)]">Frame the house the way you like and save the view. Saved views can be revisited and used for pictures and presentations.</p>
      ) : (
        <ul className="flex flex-col gap-1">
          {views.map((v) => <ViewRow key={v.id} v={v} />)}
        </ul>
      )}
    </div>
  );
}

const NO_VIEWS: SavedView[] = [];

/** Section cut: which way, where, and which side stays. */
export function SectionPanel({ center, radius }: { center: [number, number, number]; radius: number }) {
  const { section, set } = useEditor();
  const unit = useProject((s) => s.snapshot?.document.settings.displayUnit ?? 'meters');
  const axes = [
    { axis: 'x', label: 'Across', i: 0 },
    { axis: 'z', label: 'Length', i: 2 },
    { axis: 'y', label: 'Height', i: 1 },
  ] as const;
  const i = axes.find((a) => a.axis === section?.axis)?.i ?? 0;
  // A height cut starts at the usual 1.2 m of a floor plan.
  const start = (axis: 'x' | 'y' | 'z', k: number) => set({ section: { axis, at: axis === 'y' ? 1.2 : Math.round(center[k] * 100) / 100, flip: false } });
  const lo = section?.axis === 'y' ? 0 : center[i] - radius;
  const hi = section?.axis === 'y' ? radius * 2 : center[i] + radius;
  return (
    <div className="popover right-3 top-12 w-80" data-testid="section-panel">
      <div className="popover-title">Section cut</div>
      <div className="segmented segmented-fill mb-2 w-full" role="tablist" aria-label="Section direction">
        <button role="tab" aria-selected={!section} className={!section ? 'on' : ''} onClick={() => set({ section: null })}>Off</button>
        {axes.map((a) => (
          <button key={a.axis} role="tab" aria-selected={section?.axis === a.axis} className={section?.axis === a.axis ? 'on' : ''} onClick={() => start(a.axis, a.i)}>{a.label}</button>
        ))}
      </div>
      {section ? (
        <>
          <Row label="Position">
            <input type="range" min={lo} max={hi} step={0.05} value={section.at} onChange={(e) => set({ section: { ...section, at: parseFloat(e.target.value) } })} aria-label="Section position" />
          </Row>
          <LengthField label="Exactly at" value={section.at} unit={unit} onCommit={(at) => set({ section: { ...section, at } })} />
          <Toggle label="Keep other side" value={section.flip} onChange={(flip) => set({ section: { ...section, flip } })} />
        </>
      ) : (
        <p className="text-[12px] text-[var(--muted)]">Cut the house open to look inside. Pictures you export show the cut too.</p>
      )}
    </div>
  );
}
