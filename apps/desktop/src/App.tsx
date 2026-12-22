import { useEffect, useState } from 'react';
import { ask } from '@tauri-apps/plugin-dialog';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { listen } from '@tauri-apps/api/event';
import { backend, isTauri } from './services/backend';
import { useProject } from './stores/project';
import { useEditor } from './stores/editor';
import { Toolbar } from './components/Toolbar';
import { ToolPalette, TOOL_KEYS } from './components/ToolPalette';
import { StatusBar } from './components/StatusBar';
import { DrawingPane } from './features/floor-plan/DrawingPane';
import { Viewport3D } from './features/viewport-3d/Viewport3D';
import { PropertiesPanel } from './features/properties/PropertiesPanel';
import { newProject, openProject, openProjectPath, saveProject, saveProjectAs } from './features/project/actions';

export default function App() {
  const snapshot = useProject((s) => s.snapshot);
  const [fatal, setFatal] = useState<string | null>(null);
  const viewMode = useEditor((s) => s.viewMode);

  // Bootstrap: load engine state and offer crash recovery.
  useEffect(() => {
    if (!isTauri()) {
      setFatal('Home Design Studio must be started as a desktop app (npm run tauri dev).');
      return;
    }
    (async () => {
      try {
        const b = await backend.bootstrap();
        useProject.getState().applyUpdate(b.update);
        if (b.startupError) useProject.getState().notify(b.startupError);
        if (b.recovery) {
          const when = new Date(b.recovery.savedUnix * 1000).toLocaleString();
          const restore = await ask(`Home Design Studio closed before "${b.recovery.projectName}" was saved (last autosave ${when}). Restore it?`, {
            title: 'Restore unsaved work', kind: 'info', okLabel: 'Restore', cancelLabel: 'Discard',
          });
          if (restore) useProject.getState().applyUpdate(await backend.restoreRecovery());
          else await backend.discardRecovery();
        }
      } catch (e) {
        setFatal((e as Error).message);
      }
    })();
  }, []);

  // Files opened from the OS while the app is running (Finder "Open With",
  // double-clicking a .hds file). Goes through the unsaved-changes prompt.
  useEffect(() => {
    if (!isTauri()) return;
    const off = listen<string>('hds://open-file', (e) => void openProjectPath(e.payload));
    return () => void off.then((f) => f());
  }, []);

  // Window title and unsaved-changes guard.
  useEffect(() => {
    if (!isTauri() || !snapshot) return;
    void getCurrentWindow().setTitle(`${snapshot.document.meta.name}${snapshot.dirty ? ' •' : ''} — Home Design Studio`);
  }, [snapshot?.document.meta.name, snapshot?.dirty]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => {
    if (!isTauri()) return;
    const w = getCurrentWindow();
    const un = w.onCloseRequested(async (ev) => {
      if (!useProject.getState().snapshot?.dirty) return;
      ev.preventDefault();
      const quit = await ask('You have unsaved changes. Quit without saving?', { title: 'Unsaved changes', kind: 'warning', okLabel: 'Quit', cancelLabel: 'Cancel' });
      if (quit) {
        await backend.discardRecovery();
        await w.destroy();
      }
    });
    return () => void un.then((f) => f());
  }, []);

  // Global keyboard shortcuts.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const inField = (e.target as HTMLElement)?.closest('input,textarea,select');
      const mod = e.metaKey || e.ctrlKey;
      const k = e.key.toLowerCase();
      const { undo, redo, run } = useProject.getState();
      if (mod) {
        if (k === 'z' && !e.shiftKey && !inField) { e.preventDefault(); void undo(); }
        else if ((k === 'z' && e.shiftKey) || k === 'y') { if (!inField) { e.preventDefault(); void redo(); } }
        else if (k === 's') { e.preventDefault(); void (e.shiftKey ? saveProjectAs() : saveProject()); }
        else if (k === 'o') { e.preventDefault(); void openProject(); }
        else if (k === 'n') { e.preventDefault(); void newProject(); }
        return;
      }
      if (inField) return;
      if (k === 'delete' || k === 'backspace') {
        const sel = useEditor.getState().selection;
        if (sel?.type === 'wall') void run({ type: 'deleteElements', walls: [sel.id] });
        else if (sel?.type === 'opening') void run({ type: 'deleteElements', openings: [sel.id] });
        else if (sel?.type === 'stair') void run({ type: 'deleteElements', stairs: [sel.id] });
        else if (sel?.type === 'column') void run({ type: 'deleteElements', columns: [sel.id] });
        else if (sel?.type === 'annotation') void run({ type: 'deleteElements', annotations: [sel.id] });
        else if (sel?.type === 'roof') void run({ type: 'deleteElements', roofs: [sel.id] });
        else if (sel?.type === 'balcony') void run({ type: 'deleteElements', balconies: [sel.id] });
        else return;
        useEditor.getState().select(null);
        e.preventDefault();
        return;
      }
      if (TOOL_KEYS[k]) useEditor.getState().setTool(TOOL_KEYS[k]);
      if (k === '1') useEditor.getState().setViewMode('2d');
      if (k === '2') useEditor.getState().setViewMode('split');
      if (k === '3') useEditor.getState().setViewMode('3d');
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);

  if (fatal) {
    return <div className="grid h-full place-items-center p-8 text-center text-[var(--muted)]">{fatal}</div>;
  }
  if (!snapshot) {
    return <div className="grid h-full place-items-center text-[var(--muted)]">Loading…</div>;
  }

  return (
    <div className="app">
      <Toolbar />
      <div className="workspace">
        <ToolPalette />
        <main className={`viewports mode-${viewMode}`}>
          {viewMode !== '3d' && <div className="pane"><DrawingPane /></div>}
          {viewMode !== '2d' && <div className="pane"><Viewport3D /></div>}
        </main>
        <aside className="sidebar-right"><PropertiesPanel /></aside>
      </div>
      <StatusBar />
      <Toasts />
    </div>
  );
}

function Toasts() {
  const { toasts, dismiss } = useProject();
  return (
    <div className="toasts" aria-live="polite">
      {toasts.map((t) => (
        <button key={t.id} className={`toast toast-${t.tone}`} onClick={() => dismiss(t.id)}>{t.message}</button>
      ))}
    </div>
  );
}
