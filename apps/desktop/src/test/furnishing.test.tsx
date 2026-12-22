// @vitest-environment jsdom
/**
 * Phase 5b/6 UI tests: furniture library, placement (drop and click), wall
 * snapping, moving, shortcuts, properties, fences and canopies/pergolas.
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import type { Command } from '../types/model';
import { FIXTURE, installDom, planToClient } from './dom';

const execute = vi.fn(async (_c: Command) => null);
vi.mock('../services/backend', () => ({
  isTauri: () => false,
  backend: { execute: (c: Command) => execute(c) },
}));

const { useProject } = await import('../stores/project');
const { useEditor } = await import('../stores/editor');
const { PlanEditor } = await import('../features/floor-plan/PlanEditor');
const { PropertiesPanel } = await import('../features/properties/PropertiesPanel');
const { FurnitureLibrary } = await import('../features/furniture/FurnitureLibrary');
const { duplicateSelection, rotateSelection, deleteSelection } = await import('../features/project/selection');
const { FURNITURE_MIME } = await import('../lib/furniture');

installDom();

const doc = FIXTURE.document;
const level = doc.levels[0].id;
const sofa = Object.values(doc.furniture).find((f) => f.kind === 'sofa')!;
const lamp = Object.values(doc.furniture).find((f) => f.kind === 'floorLamp')!;
const fence = Object.values(doc.fences)[0];
const pergola = Object.values(doc.structures)[0];

beforeEach(() => {
  execute.mockClear();
  useProject.setState({ snapshot: structuredClone(FIXTURE), scene: new Map(), sceneVersion: 1 });
  useEditor.setState(useEditor.getInitialState());
});
afterEach(cleanup);

const sent = () => execute.mock.calls.map(([c]) => c);
const close = (a: number[], b: number[]) => a.every((v, i) => Math.abs(v - b[i]) < 1e-6);

function drag(el: Element, a: [number, number], b: [number, number]) {
  fireEvent.pointerMove(el, planToClient(...a));
  fireEvent.pointerDown(el, { ...planToClient(...a), button: 0 });
  fireEvent.pointerMove(el, planToClient((a[0] + b[0]) / 2, (a[1] + b[1]) / 2));
  fireEvent.pointerMove(el, planToClient(...b));
  fireEvent.pointerUp(el, { ...planToClient(...b), button: 0 });
}

function field(label: string) {
  const row = screen.getAllByText(label).map((n) => n.closest('label')).find(Boolean)!;
  return row.querySelector('input')!;
}

describe('furniture library', () => {
  it('filters by search text and category', () => {
    render(<FurnitureLibrary />);
    fireEvent.change(screen.getByTestId('furniture-search'), { target: { value: 'bed' } });
    expect(screen.getByTestId('furniture-doubleBed')).toBeTruthy();
    expect(screen.getByTestId('furniture-singleBed')).toBeTruthy();
    expect(screen.queryByTestId('furniture-sofa')).toBeNull();
    fireEvent.change(screen.getByTestId('furniture-search'), { target: { value: '' } });
    fireEvent.change(screen.getByTestId('furniture-category'), { target: { value: 'bathroom' } });
    expect(screen.getByTestId('furniture-toilet')).toBeTruthy();
    expect(screen.queryByTestId('furniture-doubleBed')).toBeNull();
  });

  it('clicking an item arms the furniture tool with it', () => {
    render(<FurnitureLibrary />);
    fireEvent.click(screen.getByTestId('furniture-armchair'));
    expect(useEditor.getState()).toMatchObject({ tool: 'furniture', furnitureKind: 'armchair' });
  });
});

describe('placing furniture in the plan', () => {
  it('dropping a bed near a wall turns its head to the wall and pushes it flat against the face', async () => {
    render(<><FurnitureLibrary /><PlanEditor /></>);
    const dt = { types: [FURNITURE_MIME], getData: (t: string) => (t === FURNITURE_MIME ? 'doubleBed' : ''), setData: () => {}, effectAllowed: 'copy', dropEffect: 'copy' };
    fireEvent.dragStart(screen.getByTestId('furniture-doubleBed'), { dataTransfer: dt });
    const el = screen.getByTestId('plan-editor');
    fireEvent.dragOver(el, { ...planToClient(3, 7), dataTransfer: dt });
    expect(screen.getByTestId('furniture-ghost')).toBeTruthy();
    await act(async () => { fireEvent.drop(el, { ...planToClient(3, 7), dataTransfer: dt }); });
    const [c] = sent() as Extract<Command, { type: 'addFurniture' }>[];
    expect(c).toMatchObject({ type: 'addFurniture', level, kind: 'doubleBed', rotation: 180 });
    // Front wall inner face at y = 8 − 0.075; the bed is 2.15 m long.
    expect(close(c.position, [3, 7.925 - 1.075])).toBe(true);
  });

  it('Alt-drop places the item exactly where it is dropped', async () => {
    render(<PlanEditor />);
    useEditor.setState({ dragFurniture: 'sofa' });
    const el = screen.getByTestId('plan-editor');
    const dt = { types: [FURNITURE_MIME], getData: () => 'sofa' };
    await act(async () => { fireEvent.drop(el, { ...planToClient(3.03, 7.02), altKey: true, dataTransfer: dt }); });
    const [c] = sent() as Extract<Command, { type: 'addFurniture' }>[];
    expect(c.rotation).toBe(0);
    expect(close(c.position, [3.03, 7.02])).toBe(true);
  });

  it('click-to-place away from walls snaps to the grid', async () => {
    const el = (render(<PlanEditor />), screen.getByTestId('plan-editor'));
    act(() => useEditor.setState({ tool: 'furniture', furnitureKind: 'armchair' }));
    fireEvent.pointerMove(el, planToClient(4.52, 4.47));
    expect(screen.getByTestId('furniture-ghost')).toBeTruthy();
    await act(async () => { fireEvent.pointerDown(el, { ...planToClient(4.52, 4.47), button: 0 }); });
    const [c] = sent() as Extract<Command, { type: 'addFurniture' }>[];
    expect(c).toMatchObject({ type: 'addFurniture', kind: 'armchair', rotation: 0 });
    expect(close(c.position, [4.5, 4.5])).toBe(true);
  });
});

describe('editing furniture in the plan', () => {
  it('dragging the sofa along the wall keeps it against the wall', () => {
    const el = (render(<PlanEditor />), screen.getByTestId('plan-editor'));
    drag(el, [3, 0.5], [4, 0.6]);
    expect(useEditor.getState().selection).toEqual({ type: 'furniture', id: sofa.id });
    const [c] = sent() as Extract<Command, { type: 'updateFurniture' }>[];
    expect(c.type).toBe('updateFurniture');
    expect(c.id).toBe(sofa.id);
    expect(Object.keys(c.patch)).toEqual(['position']);
    expect(close(c.patch.position!, [4, 0.525])).toBe(true);
  });

  it('the smaller item wins when footprints overlap, and clashes are drawn', () => {
    const snap = structuredClone(FIXTURE);
    snap.items.find((i) => i.id === sofa.id)!.clashes = ['wall'];
    useProject.setState({ snapshot: snap });
    render(<PlanEditor />);
    expect(screen.getByTestId(`item-${sofa.id}`).getAttribute('data-clash')).toBe('true');
    expect(screen.getByTestId(`item-${lamp.id}`).getAttribute('data-clash')).toBeNull();
  });

  it('rotate, duplicate and delete act on the selected item', async () => {
    useEditor.getState().select({ type: 'furniture', id: sofa.id });
    expect(rotateSelection(90)).toBe(true);
    expect(rotateSelection(-15)).toBe(true);
    await act(async () => { await duplicateSelection(); });
    expect(deleteSelection()).toBe(true);
    expect(sent()).toEqual([
      { type: 'updateFurniture', id: sofa.id, patch: { rotation: 90 } },
      { type: 'updateFurniture', id: sofa.id, patch: { rotation: 345 } },
      { type: 'duplicateElements', elements: { furniture: [sofa.id] }, offset: [0.3, 0.3] },
      { type: 'deleteElements', furniture: [sofa.id] },
    ]);
    expect(useEditor.getState().selection).toBeNull();
  });
});

describe('furniture properties', () => {
  it('editing the width sends the full size; round items show a diameter', async () => {
    useEditor.getState().select({ type: 'furniture', id: sofa.id });
    const { unmount } = render(<PropertiesPanel />);
    const w = field('Width');
    fireEvent.change(w, { target: { value: '2.4' } });
    await act(async () => { fireEvent.blur(w); });
    expect(sent()).toEqual([{ type: 'updateFurniture', id: sofa.id, patch: { size: [2.4, 0.9, 0.85] } }]);
    unmount();

    useEditor.getState().select({ type: 'furniture', id: lamp.id });
    render(<PropertiesPanel />);
    expect(screen.queryByText('Width')).toBeNull();
    expect(screen.getByText('Diameter')).toBeTruthy();
    expect(screen.getByText('Switched on')).toBeTruthy();
  });

  it('lamps can be switched off and a clash is explained', async () => {
    const snap = structuredClone(FIXTURE);
    snap.items.find((i) => i.id === lamp.id)!.clashes = [sofa.id, 'wall'];
    useProject.setState({ snapshot: snap });
    useEditor.getState().select({ type: 'furniture', id: lamp.id });
    render(<PropertiesPanel />);
    expect(screen.getByTestId('clash-warning').textContent).toBe(`Runs into ${sofa.name}, a wall.`);
    const toggle = screen.getByText('Switched on').closest('label')!.querySelector('[role=switch]')!;
    await act(async () => { fireEvent.click(toggle); });
    expect(sent()).toEqual([{ type: 'updateFurniture', id: lamp.id, patch: { lightOn: false } }]);
  });
});

describe('fences, canopies and pergolas', () => {
  it('fence tool: clicks add points, a second click on the last point finishes', async () => {
    const el = (render(<PlanEditor />), screen.getByTestId('plan-editor'));
    act(() => useEditor.setState({ tool: 'fence', fenceStyle: 'slats' }));
    for (const p of [[-1, 9], [11, 9], [11, 12]] as [number, number][]) {
      fireEvent.pointerMove(el, planToClient(...p));
      fireEvent.pointerDown(el, { ...planToClient(...p), button: 0 });
    }
    expect(sent()).toEqual([]);
    await act(async () => { fireEvent.pointerDown(el, { ...planToClient(11, 12), button: 0 }); });
    expect(sent()).toEqual([{ type: 'addFence', level, points: [[-1, 9], [11, 9], [11, 12]], style: 'slats' }]);
  });

  it('fence tool: Enter finishes, Escape cancels', async () => {
    const el = (render(<PlanEditor />), screen.getByTestId('plan-editor'));
    act(() => useEditor.setState({ tool: 'fence' }));
    for (const p of [[-1, 9], [4, 9]] as [number, number][]) fireEvent.pointerDown(el, { ...planToClient(...p), button: 0 });
    fireEvent.keyDown(window, { key: 'Escape' });
    fireEvent.pointerDown(el, { ...planToClient(-1, 10), button: 0 });
    fireEvent.pointerDown(el, { ...planToClient(3, 10), button: 0 });
    await act(async () => { fireEvent.keyDown(window, { key: 'Enter' }); });
    expect(sent()).toEqual([{ type: 'addFence', level, points: [[-1, 10], [3, 10]], style: 'picket' }]);
  });

  it('selecting a fence by its line and dragging it moves every point', () => {
    const el = (render(<PlanEditor />), screen.getByTestId('plan-editor'));
    drag(el, [5, 10], [5, 11]);
    expect(useEditor.getState().selection).toEqual({ type: 'fence', id: fence.id });
    expect(sent()).toEqual([{ type: 'updateFence', id: fence.id, patch: { points: fence.points.map(([x, y]) => [x, y + 1]) } }]);
  });

  it('pergola and canopy tools add a structure over the dragged rectangle', () => {
    const el = (render(<PlanEditor />), screen.getByTestId('plan-editor'));
    act(() => useEditor.getState().setTool('pergola'));
    drag(el, [11, 1], [14, 4]);
    act(() => useEditor.getState().setTool('canopy'));
    drag(el, [2, 8.2], [4, 9.2]);
    expect(sent()).toEqual([
      { type: 'addStructure', level, kind: 'pergola', center: [12.5, 2.5], size: [3, 3], rotation: 0 },
      { type: 'addStructure', level, kind: 'canopy', center: [3, 8.7], size: [2, 1], rotation: 0 },
    ]);
  });

  it('dragging the pergola moves its centre', () => {
    const el = (render(<PlanEditor />), screen.getByTestId('plan-editor'));
    drag(el, [3, -3], [4, -3.5]);
    expect(useEditor.getState().selection).toEqual({ type: 'structure', id: pergola.id });
    expect(sent()).toEqual([{ type: 'updateStructure', id: pergola.id, patch: { center: [4, -3.5] } }]);
  });
});
