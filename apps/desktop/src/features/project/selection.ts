/** Actions on the current selection shared by keyboard shortcuts and panels. */
import type { ElementSet, FurnitureKind } from '../../types/model';
import { assetIdOf, type Pose } from '../../lib/furniture';
import { backend } from '../../services/backend';
import { useLibrary } from '../../stores/library';
import { useEditor, type Selection } from '../../stores/editor';
import { useProject } from '../../stores/project';

type Coll = 'walls' | 'columns' | 'stairs' | 'annotations' | 'roofs' | 'balconies' | 'furniture' | 'fences' | 'structures';
const COLL: Partial<Record<NonNullable<Selection>['type'], Coll>> = {
  wall: 'walls', column: 'columns', stair: 'stairs', annotation: 'annotations', roof: 'roofs', balcony: 'balconies',
  furniture: 'furniture', fence: 'fences', structure: 'structures',
};

function selected(): { sel: NonNullable<Selection>; id: string; coll: Coll } | null {
  const sel = useEditor.getState().selection;
  if (!sel || !('id' in sel)) return null;
  const coll = COLL[sel.type];
  return coll ? { sel, id: sel.id, coll } : null;
}

/** Delete the selected element. Returns false when nothing deletable is selected. */
export function deleteSelection(): boolean {
  const sel = useEditor.getState().selection;
  if (!sel) return false;
  const { run } = useProject.getState();
  if (sel.type === 'opening') void run({ type: 'deleteElements', openings: [sel.id] });
  else {
    const s = selected();
    if (!s) return false;
    void run({ type: 'deleteElements', [s.coll]: [s.id] });
  }
  useEditor.getState().select(null);
  return true;
}

/** Copy the selected element 30 cm down-right and select the copy. */
export async function duplicateSelection(): Promise<boolean> {
  const s = selected();
  if (!s) return false;
  const { run } = useProject.getState();
  const before = new Set(Object.keys(useProject.getState().snapshot?.document[s.coll] ?? {}));
  const elements: ElementSet = { [s.coll]: [s.id] };
  const ok = await run({ type: 'duplicateElements', elements, offset: [0.3, 0.3] });
  const added = ok && Object.keys(useProject.getState().snapshot!.document[s.coll]).find((id) => !before.has(id));
  if (added) useEditor.getState().select({ ...s.sel, id: added } as Selection);
  return !!added;
}

/** Turn the selected furniture or structure by `deg` (clockwise). */
export function rotateSelection(deg: number): boolean {
  const sel = useEditor.getState().selection;
  const doc = useProject.getState().snapshot?.document;
  const { run } = useProject.getState();
  if (!doc || !sel) return false;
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
