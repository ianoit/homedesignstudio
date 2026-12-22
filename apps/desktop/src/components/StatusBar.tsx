import { useEditor } from '../stores/editor';
import { useProject } from '../stores/project';
import { useCurrentLevel } from '../stores/selectors';
import { formatLength } from '../lib/units';

export function StatusBar() {
  const { tool, cursor, measure, snapGrid, snapEndpoints, snapAngle, snapBelow, set } = useEditor();
  const settings = useProject((s) => s.snapshot?.document.settings);
  const level = useCurrentLevel();
  const unit = settings?.displayUnit ?? 'meters';
  return (
    <footer className="statusbar">
      <span>Tool: <b>{tool}</b></span>
      <span>Floor: <b>{level?.name}</b></span>
      <span className="w-44">{cursor ? `x ${formatLength(cursor[0], unit)}  y ${formatLength(cursor[1], unit)}` : ''}</span>
      <span className="text-[var(--accent)]">{measure}</span>
      <div className="flex-1" />
      <span className="text-[var(--muted)]">Snap:</span>
      <button className={`chip ${snapGrid ? 'chip-on' : ''}`} onClick={() => set({ snapGrid: !snapGrid })}>Grid {settings ? formatLength(settings.gridSize, unit) : ''}</button>
      <button className={`chip ${snapEndpoints ? 'chip-on' : ''}`} onClick={() => set({ snapEndpoints: !snapEndpoints })}>Points & walls</button>
      <button className={`chip ${snapBelow ? 'chip-on' : ''}`} onClick={() => set({ snapBelow: !snapBelow })} title="Snap to walls of the floor below to align floors">Floor below</button>
      <button className={`chip ${snapAngle ? 'chip-on' : ''}`} onClick={() => set({ snapAngle: !snapAngle })}>Angle 15°</button>
    </footer>
  );
}
