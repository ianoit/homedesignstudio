import { useEditor, type ViewMode } from '../stores/editor';
import { useProject } from '../stores/project';
import { useCurrentLevel } from '../stores/selectors';
import { newProject, openProject, saveProject, saveProjectAs } from '../features/project/actions';
import { ask } from '@tauri-apps/plugin-dialog';
import { Icon } from './Icon';
import { RecentMenu } from '../features/project/Recent';
import { AboutDialog } from './AboutDialog';
import { useState } from 'react';

export function Toolbar() {
  const snapshot = useProject((s) => s.snapshot);
  const { undo, redo, run } = useProject();
  const { viewMode, setViewMode, setLevel, mode, setMode, rightTab, set } = useEditor();
  const level = useCurrentLevel();
  const levels = snapshot?.document.levels ?? [];
  const mod = navigator.platform.includes('Mac') ? '⌘' : 'Ctrl+';
  const [about, setAbout] = useState(false);

  const addLevel = async (copy: boolean) => {
    const before = new Set(levels.map((l) => l.id));
    const ok = await run({ type: 'addLevel', name: null, copyFrom: copy && level ? level.id : null });
    if (ok) {
      const added = useProject.getState().snapshot?.document.levels.find((l) => !before.has(l.id));
      if (added) setLevel(added.id);
    }
  };
  const deleteLevel = async () => {
    if (!level) return;
    const yes = await ask(`Delete "${level.name}" and everything on it?`, { title: 'Delete floor', kind: 'warning', okLabel: 'Delete', cancelLabel: 'Cancel' });
    if (yes && (await run({ type: 'deleteLevel', id: level.id }))) setLevel(null);
  };

  const modes: { m: ViewMode; label: string }[] = [
    { m: '2d', label: '2D' },
    { m: 'split', label: 'Split' },
    { m: '3d', label: '3D' },
  ];

  return (
    <header className="toolbar">
      <div className="flex items-center gap-2 pr-3">
        <button className="logo-btn" onClick={() => setAbout(true)} title="About Home Design Studio" data-testid="about-open"><div className="logo">H</div></button>
        {about && <AboutDialog onClose={() => setAbout(false)} />}
        <div className="toolbar-name">
          <div className="text-[13px] font-semibold">{snapshot?.document.meta.name ?? 'Home Design Studio'}{snapshot?.dirty ? ' •' : ''}</div>
          <div className="text-[11px] text-[var(--muted)]">{snapshot?.filePath ?? 'Not saved yet'}</div>
        </div>
      </div>
      <div className="tb-group">
        <button className="tb-btn tb-text" onClick={newProject} title={`New project (${mod}N)`}><Icon name="file" />New</button>
        <button className="tb-btn tb-text" onClick={openProject} title={`Open project (${mod}O)`}><Icon name="folder" />Open</button>
        <RecentMenu />
        <button className="tb-btn tb-text" onClick={saveProject} title={`Save (${mod}S)`}><Icon name="save" />Save</button>
        <button className="tb-btn" onClick={saveProjectAs} title={`Save as (${mod}⇧S)`}>Save as</button>
        <button className="tb-btn" onClick={() => useEditor.getState().set({ exportPage: useEditor.getState().exportPage ?? 'plans' })} title={`Export plans, elevations, 3D model, pictures and schedules (${mod}E)`} data-testid="export-open">Export</button>
      </div>
      <div className="tb-group">
        <button className="tb-btn" onClick={undo} disabled={!snapshot?.canUndo} title={snapshot?.undoLabel ? `Undo ${snapshot.undoLabel} (${mod}Z)` : 'Nothing to undo'}><Icon name="undo" /></button>
        <button className="tb-btn" onClick={redo} disabled={!snapshot?.canRedo} title={snapshot?.redoLabel ? `Redo ${snapshot.redoLabel} (${mod}⇧Z)` : 'Nothing to redo'}><Icon name="redo" /></button>
      </div>
      <div className="tb-group">
        <select className="select w-36" aria-label="Floor" value={level?.id ?? ''} onChange={(e) => setLevel(e.target.value)} data-testid="level-select">
          {[...levels].reverse().map((l) => <option key={l.id} value={l.id}>{l.name}</option>)}
        </select>
        <button className="tb-btn tb-text" onClick={() => addLevel(false)} title="Add an empty floor on top"><Icon name="plus" />Add floor</button>
        <button className="tb-btn" onClick={() => addLevel(true)} title="Add a floor on top with a copy of the current floor plan">Duplicate</button>
        <button className="tb-btn" onClick={deleteLevel} disabled={levels.length <= 1} title="Delete current floor"><Icon name="trash" /></button>
      </div>
      <div className="flex-1" />
      <button className={`tb-btn ${rightTab === 'agent' ? 'tb-on' : ''}`} aria-pressed={rightTab === 'agent'} onClick={() => set({ rightTab: rightTab === 'agent' ? 'properties' : 'agent' })} title="Describe what you want and let Claude design it" data-testid="agent-open"><Icon name="chat" />Claude</button>
      <div className="segmented" title="Beginner: guided steps and the essentials. Advanced: every tool and measurement.">
        <button className={mode === 'beginner' ? 'on' : ''} onClick={() => setMode('beginner')} data-testid="mode-beginner">Beginner</button>
        <button className={mode === 'advanced' ? 'on' : ''} onClick={() => setMode('advanced')} data-testid="mode-advanced">Advanced</button>
      </div>
      <div className="segmented" role="tablist">
        {modes.map((x) => (
          <button key={x.m} role="tab" aria-selected={viewMode === x.m} className={viewMode === x.m ? 'on' : ''} onClick={() => setViewMode(x.m)}>
            {x.label}
          </button>
        ))}
      </div>
    </header>
  );
}
