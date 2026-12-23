/** Working with several selected elements at once (pure, unit tested). */
import type { Annotation, ElementSet, Snapshot, Vec2 } from '../types/model';
import type { Selection } from '../stores/editor';
import { columnOutline, dimensionLine, rectOutline } from './shapes';

export type Coll = 'walls' | 'columns' | 'stairs' | 'annotations' | 'roofs' | 'balconies' | 'furniture' | 'fences' | 'structures';
/** A selected element that can be part of a group. */
export type ElementSel = Extract<NonNullable<Selection>, { id: string }> & { type: ElementType };
type ElementType = 'wall' | 'opening' | 'column' | 'stair' | 'annotation' | 'roof' | 'balcony' | 'furniture' | 'fence' | 'structure';

export const COLL: Record<Exclude<ElementType, 'opening'>, Coll> = {
  wall: 'walls', column: 'columns', stair: 'stairs', annotation: 'annotations', roof: 'roofs', balcony: 'balconies',
  furniture: 'furniture', fence: 'fences', structure: 'structures',
};

export const isElement = (s: Selection): s is ElementSel => !!s && (s.type in COLL || s.type === 'opening');
export const sameSel = (a: Selection, b: Selection) => !!a && !!b && a.type === b.type && 'id' in a && 'id' in b && a.id === b.id;

/** Everything selected: the primary element first, then the added ones. */
export const allSelected = (s: { selection: Selection; extra: ElementSel[] }): ElementSel[] => (isElement(s.selection) ? [s.selection, ...s.extra] : []);

/** Shift-click: add an element to the selection, or take it out again. */
export function toggled(s: { selection: Selection; extra: ElementSel[] }, el: ElementSel): { selection: Selection; extra: ElementSel[] } {
  const all = allSelected(s);
  const next = all.some((x) => sameSel(x, el)) ? all.filter((x) => !sameSel(x, el)) : [...all, el];
  return { selection: next[0] ?? null, extra: next.slice(1) };
}

/** Commands take ids by collection. Doors and windows move with their wall, so they are left out. */
export function elementSet(els: ElementSel[]): ElementSet {
  const out: ElementSet = {};
  for (const e of els) if (e.type !== 'opening') (out[COLL[e.type]] ??= []).push(e.id);
  return out;
}

/** Elements of one floor lying completely inside a box drawn on the plan. */
export function elementsInBox(snap: Snapshot, level: string, a: Vec2, b: Vec2): ElementSel[] {
  const [x0, x1] = [Math.min(a[0], b[0]), Math.max(a[0], b[0])];
  const [y0, y1] = [Math.min(a[1], b[1]), Math.max(a[1], b[1])];
  const inside = (pts: Vec2[]) => pts.length > 0 && pts.every(([x, y]) => x >= x0 && x <= x1 && y >= y0 && y <= y1);
  const d = snap.document;
  const out: ElementSel[] = [];
  const take = <T extends { id: string; level: string }>(type: ElementSel['type'], list: Iterable<T>, pts: (t: T) => Vec2[]) => {
    for (const t of list) if (t.level === level && inside(pts(t))) out.push({ type, id: t.id } as ElementSel);
  };
  take('wall', Object.values(d.walls), (w) => [w.start, w.end]);
  take('column', Object.values(d.columns), columnOutline);
  take('stair', snap.stairs, (s) => s.outline);
  take('balcony', Object.values(d.balconies), (x) => rectOutline(x.center, x.size, x.rotation));
  take('roof', snap.roofs, (r) => r.eave);
  take('annotation', Object.values(d.annotations), (x: Annotation) => (x.type === 'text' ? [x.position] : dimensionLine(x.start, x.end, x.offset)));
  for (const it of snap.items) {
    if (it.level !== level) continue;
    const pts = it.kind === 'fence' ? it.lines[0] ?? [] : it.outline;
    if (inside(pts)) out.push({ type: it.kind === 'furniture' ? 'furniture' : it.kind === 'fence' ? 'fence' : 'structure', id: it.id } as ElementSel);
  }
  return out;
}
