/** Actions on the current selection shared by keyboard shortcuts and panels. */
import type { FurnitureKind } from '../../types/model';
import { assetIdOf, type Pose } from '../../lib/furniture';
import { backend } from '../../services/backend';
import { useLibrary } from '../../stores/library';
import { COLL, allSelected, elementSet, type Coll, type ElementSel } from '../../lib/multiselect';
import { useEditor } from '../../stores/editor';
import { useProject } from '../../stores/project';

const selectedElements = () => allSelected(useEditor.getState());

/** Delete everything selected. Returns false when nothing deletable is selected. */
export function deleteSelection(): boolean {
  const els = selectedElements();
  if (!els.length) return false;
  const openings = els.filter((e) => e.type === 'opening').map((e) => e.id);
  void useProject.getState().run({ type: 'deleteElements', ...elementSet(els), ...(openings.length ? { openings } : {}) });
  useEditor.getState().select(null);
  return true;
}

/** Copy the selected elements 30 cm down-right and select the copies. */
export async function duplicateSelection(): Promise<boolean> {
  const elements = elementSet(selectedElements());
  const colls = Object.keys(elements) as Coll[];
  if (!colls.length) return false;
  const doc = () => useProject.getState().snapshot!.document;
  const before = new Set(colls.flatMap((c) => Object.keys(doc()[c])));
  if (!(await useProject.getState().run({ type: 'duplicateElements', elements, offset: [0.3, 0.3] }))) return false;
  const added = colls.flatMap((c) => {
    const type = (Object.keys(COLL) as (keyof typeof COLL)[]).find((t) => COLL[t] === c)!;
    return Object.keys(doc()[c]).filter((id) => !before.has(id)).map((id) => ({ type, id }) as ElementSel);
  });
  if (added.length) useEditor.getState().selectMany(added);
  return added.length > 0;
}

/** Entity ids of the selection for hiding or isolating in 3D (walls bring their doors and windows). */
export function selectedEntities(): string[] {
  const s = useEditor.getState();
  if (s.selection?.type === 'room') return [s.selection.key];
  const ids = allSelected(s).map((e) => e.id);
  const openings = Object.values(useProject.getState().snapshot?.document.openings ?? {});
  return [...ids, ...openings.filter((o) => ids.includes(o.wall) && !ids.includes(o.id)).map((o) => o.id)];
}

export function hideSelection() {
  const ids = selectedEntities();
  if (!ids.length) return;
  const ed = useEditor.getState();
  ed.set({ hidden: [...new Set([...ed.hidden, ...ids])] });
  ed.select(null);
}

export function isolateSelection() {
  const ids = selectedEntities();
  if (ids.length) useEditor.getState().set({ isolated: ids });
}

export const showEverything = () => useEditor.getState().set({ hidden: [], isolated: null });

/** Turn the selected furniture or structure by `deg` (clockwise). */
export function rotateSelection(deg: number): boolean {
  const { selection: sel, extra } = useEditor.getState();
  const doc = useProject.getState().snapshot?.document;
  const { run } = useProject.getState();
  if (!doc || !sel || extra.length) return false; // turning is for single items
  const turn = (r: number) => (((r + deg) % 360) + 360) % 360;
  if (sel.type === 'furniture' && doc.furniture[sel.id]) {
    void run({ type: 'updateFurniture', id: sel.id, patch: { rotation: turn(doc.furniture[sel.id].rotation) } });
    return true;
  }
  if (sel.type === 'structure' && doc.structures[sel.id]) {
    void run({ type: 'updateStructure', id: sel.id, patch: { rotation: turn(doc.structures[sel.id].rotation) } });
    return true;
  }
  return false;
}

/** Add a catalog item on `level`, then select it and go back to the select tool. */
export async function placeFurniture(level: string, pose: Pose): Promise<boolean> {
  const { run } = useProject.getState();
  const before = new Set(Object.keys(useProject.getState().snapshot?.document.furniture ?? {}));
  const asset = assetIdOf(pose.kind);
  let ok: boolean;
  if (asset) {
    try {
      const u = await backend.placeAsset(asset, level, pose.position, pose.rotation);
      if (u) useProject.getState().applyUpdate(u);
      ok = true;
      void useLibrary.getState().load(); // "recently used"
    } catch (e) {
      useProject.getState().notify((e as Error).message);
      ok = false;
    }
  } else {
    ok = await run({ type: 'addFurniture', level, kind: pose.kind as FurnitureKind, position: pose.position, rotation: pose.rotation });
  }
  const added = ok && Object.keys(useProject.getState().snapshot!.document.furniture).find((id) => !before.has(id));
  if (!added) return false;
  useEditor.getState().setTool('select');
  useEditor.getState().select({ type: 'furniture', id: added });
  return true;
}
