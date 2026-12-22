/** Project lifecycle actions shared by the toolbar, shortcuts and dialogs. */
import { ask, open, save } from '@tauri-apps/plugin-dialog';
import { backend } from '../../services/backend';
import { useProject } from '../../stores/project';
import { useEditor } from '../../stores/editor';

const FILTERS = [{ name: 'Home Design Studio project', extensions: ['hds'] }];

async function confirmDiscard(): Promise<boolean> {
  if (!useProject.getState().snapshot?.dirty) return true;
  return ask('You have unsaved changes. Continue without saving?', { title: 'Unsaved changes', kind: 'warning', okLabel: 'Discard changes', cancelLabel: 'Cancel' });
}

function resetEditor() {
  useEditor.getState().set({ selection: null, levelId: null, tool: 'select' });
  window.dispatchEvent(new Event('hds:fit-plan'));
}

async function guard(f: () => Promise<void>) {
  try {
    await f();
  } catch (e) {
    useProject.getState().notify((e as Error).message);
  }
}

export const newProject = () =>
  guard(async () => {
    if (!(await confirmDiscard())) return;
    useProject.getState().applyUpdate(await backend.newProject());
    resetEditor();
  });

export const openProjectPath = (path: string) =>
  guard(async () => {
    if (!(await confirmDiscard())) return;
    useProject.getState().applyUpdate(await backend.openProject(path));
    resetEditor();
  });

export const openProject = () =>
  guard(async () => {
    if (!(await confirmDiscard())) return;
    const path = await open({ multiple: false, directory: false, filters: FILTERS });
    if (typeof path !== 'string') return;
    useProject.getState().applyUpdate(await backend.openProject(path));
    resetEditor();
  });

export const saveProjectAs = () =>
  guard(async () => {
    const name = useProject.getState().snapshot?.document.meta.name ?? 'house';
    const path = await save({ filters: FILTERS, defaultPath: `${name}.hds` });
    if (!path) return;
    useProject.getState().setSnapshot(await backend.saveProject(path));
    useProject.getState().notify('Project saved.', 'info');
  });

export const saveProject = () =>
  guard(async () => {
    if (!useProject.getState().snapshot?.filePath) return saveProjectAs();
    useProject.getState().setSnapshot(await backend.saveProject());
    useProject.getState().notify('Project saved.', 'info');
  });
