import { useEffect, useState } from 'react';
import { ask } from '@tauri-apps/plugin-dialog';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { backend, isTauri } from './services/backend';
import { useProject } from './stores/project';
import { useEditor } from './stores/editor';
import { Toolbar } from './components/Toolbar';
import { ToolPalette, TOOL_KEYS } from './components/ToolPalette';
import { StatusBar } from './components/StatusBar';
import { DrawingPane } from './features/floor-plan/DrawingPane';
import { Viewport3D } from './features/viewport-3d/Viewport3D';
import { PropertiesPanel } from './features/properties/PropertiesPanel';
import { AgentPanel } from './features/agent/AgentPanel';
import { useAgent } from './stores/agent';
import { newProject, openProject, openProjectPath, saveProject, saveProjectAs } from './features/project/actions';
import { deleteSelection, duplicateSelection, rotateSelection } from './features/project/selection';
import { useLibrary } from './stores/library';
import { showAsset } from './features/assets/AssetLibrary';
import { ExportDialog } from './features/export/ExportDialog';
import { Welcome } from './features/guide/Welcome';
import { ErrorBoundary, reportError } from './components/ErrorBoundary';

export default function App() {
  const snapshot = useProject((s) => s.snapshot);
  const [fatal, setFatal] = useState<string | null>(null);
  const viewMode = useEditor((s) => s.viewMode);
  const rightTab = useEditor((s) => s.rightTab);
  const agentBusy = useAgent((s) => s.busy);
  const claudeCode = useAgent((s) => s.status?.source === 'claudeCode');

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
        // Nothing opened, restored or drawn yet: offer the start screen.
        const now = useProject.getState().snapshot;
        if (now && !now.filePath && !now.dirty && !Object.keys(now.document.walls).length) useEditor.getState().set({ welcome: true });
      } catch (e) {
        setFatal((e as Error).message);
      }
    })();
  }, []);

  // Errors outside React rendering (event handlers, promises) go to the log.
  useEffect(() => {
    if (!isTauri()) return;
    const onError = (e: ErrorEvent) => reportError('window', e.error ?? e.message);
    const onRejection = (e: PromiseRejectionEvent) => reportError('promise', e.reason);
    window.addEventListener('error', onError);
    window.addEventListener('unhandledrejection', onRejection);
    return () => {
      window.removeEventListener('error', onError);
      window.removeEventListener('unhandledrejection', onRejection);
    };
  }, []);

  // Files opened from the OS while the app is running (Finder "Open With",
  // double-clicking a .hds file). Goes through the unsaved-changes prompt.
  useEffect(() => {
    if (!isTauri()) return;
    const off = listen<string>('hds://open-file', (e) => void openProjectPath(e.payload));
    return () => void off.then((f) => f());
  }, []);

  // 3D model files dropped on the window go into the asset library
  // (a 3D Warehouse ZIP straight from the Downloads folder, say).
  useEffect(() => {
    if (!isTauri()) return;
    const off = getCurrentWebview().onDragDropEvent(async (e) => {
      if (e.payload.type !== 'drop') return;
      const lib = useLibrary.getState();
      if (!lib.loaded) await lib.load();
      const exts = new Set(useLibrary.getState().extensions);
      const paths = e.payload.paths.filter((p) => exts.has(p.split('.').pop()?.toLowerCase() ?? ''));
      if (!paths.length) {
        if (e.payload.paths.length) useProject.getState().notify('Drop 3D model files (GLB, glTF, DAE, OBJ, STL, ZIP, KMZ…) to import them.', 'info');
        return;
      }
      const ids = await useLibrary.getState().importFiles(paths);
      if (ids.length) showAsset(ids[ids.length - 1]);
    });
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
      const inField = e.target instanceof Element && e.target.closest('input,textarea,select');
      const mod = e.metaKey || e.ctrlKey;
      const k = e.key.toLowerCase();
      const { undo, redo } = useProject.getState();
      if (mod) {
        if (k === 'd' && !inField) { e.preventDefault(); void duplicateSelection(); }
        else if (k === 'z' && !e.shiftKey && !inField) { e.preventDefault(); void undo(); }
        else if ((k === 'z' && e.shiftKey) || k === 'y') { if (!inField) { e.preventDefault(); void redo(); } }
        else if (k === 's') { e.preventDefault(); void (e.shiftKey ? saveProjectAs() : saveProject()); }
        else if (k === 'o') { e.preventDefault(); void openProject(); }
        else if (k === 'n') { e.preventDefault(); void newProject(); }
        else if (k === 'e') { e.preventDefault(); useEditor.getState().set({ exportPage: 'plans' }); }
        return;
      }
      if (inField) return;
      const editor = useEditor.getState();
      // While walking the keys move the visitor; the start screen has no plan to edit.
      if (editor.welcome) return;
      if (editor.walk) {
        if (k === 'escape') editor.set({ walk: null });
        return;
      }
      if (k === 'delete' || k === 'backspace') {
        if (deleteSelection()) e.preventDefault();
        return;
      }
      // [ and ] turn furniture and structures by 90° (Alt: 15°).
      if (e.code === 'BracketLeft' || e.code === 'BracketRight') {
        const step = e.altKey ? 15 : 90;
        if (rotateSelection(e.code === 'BracketRight' ? step : -step)) e.preventDefault();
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
      <ErrorBoundary area="toolbar" compact><Toolbar /></ErrorBoundary>
      <div className={`workspace ${rightTab !== 'agent' ? '' : claudeCode ? 'workspace-terminal' : 'workspace-agent'}`}>
        <ErrorBoundary area="tool palette"><ToolPalette /></ErrorBoundary>
        <main className={`viewports mode-${viewMode}`}>
          {viewMode !== '3d' && <div className="pane"><ErrorBoundary area="drawing"><DrawingPane /></ErrorBoundary></div>}
          {viewMode !== '2d' && <div className="pane"><ErrorBoundary area="3D view"><Viewport3D /></ErrorBoundary></div>}
        </main>
        <aside className="sidebar-right">
          <div className="side-tabs" role="tablist" aria-label="Right panel">
            <button role="tab" aria-selected={rightTab === 'properties'} onClick={() => useEditor.getState().set({ rightTab: 'properties' })}>Properties</button>
            <button role="tab" aria-selected={rightTab === 'agent'} onClick={() => useEditor.getState().set({ rightTab: 'agent' })} data-testid="tab-agent">Claude{agentBusy && <span className="agent-dot" title="Claude is working" />}</button>
          </div>
          <div className="side-body">
            {rightTab === 'agent'
              ? <ErrorBoundary area="Claude panel"><AgentPanel /></ErrorBoundary>
              : <ErrorBoundary area="properties panel"><PropertiesPanel /></ErrorBoundary>}
          </div>
        </aside>
      </div>
      <StatusBar />
      <ErrorBoundary area="export dialog" compact><ExportDialog /></ErrorBoundary>
      <ErrorBoundary area="start screen" compact><Welcome /></ErrorBoundary>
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
