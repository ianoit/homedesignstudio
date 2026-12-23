// @vitest-environment jsdom
/**
 * Phase 10 UI tests: several selected elements, free roof outlines, own
 * textures, beginner mode, start screen and recent projects.
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import type { Command, Snapshot, Update } from '../types/model';
import { FIXTURE, installDom, planToClient } from './dom';

const execute = vi.fn(async (_c: Command): Promise<Update | null> => null);
const openProject = vi.fn();
const importTexture = vi.fn();
const recentProjects = vi.fn(async () => [{ path: '/tmp/villa.hds', name: 'Villa', openedUnix: 1_700_000_000 }]);
vi.mock('../services/backend', () => ({
  isTauri: () => false,
  backend: {
    execute: (c: Command) => execute(c),
    openProject: (p: string) => openProject(p),
    importTexture: (...a: unknown[]) => importTexture(...a),
    recentProjects: () => recentProjects(),
  },
}));
const pick = vi.fn();
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: () => pick(), ask: vi.fn(async () => true), save: vi.fn() }));

// jsdom has no canvas: previews are checked in the real renderer.
vi.mock('../lib/textures', async (orig) => ({ ...(await orig<typeof import('../lib/textures')>()), swatch: () => 'data:,' }));

const { useProject } = await import('../stores/project');
const { useEditor } = await import('../stores/editor');
const { PlanEditor } = await import('../features/floor-plan/PlanEditor');
const { PropertiesPanel } = await import('../features/properties/PropertiesPanel');
const { ToolPalette } = await import('../components/ToolPalette');
const { Toolbar } = await import('../components/Toolbar');
const { Welcome } = await import('../features/guide/Welcome');
const { MaterialLibrary } = await import('../features/materials/MaterialLibrary');
const { deleteSelection, hideSelection, isolateSelection, showEverything } = await import('../features/project/selection');

installDom();

const doc = FIXTURE.document;
const level = doc.levels[0].id;
const items = FIXTURE.items.filter((i) => i.kind === 'furniture' && i.level === level);
const [one, two] = items.map((i) => doc.furniture[i.id]);

beforeEach(() => {
  localStorage.clear();
  execute.mockReset().mockResolvedValue(null);
  openProject.mockReset();
  importTexture.mockReset();
  pick.mockReset();
  useProject.setState({ snapshot: structuredClone(FIXTURE), scene: new Map(), sceneVersion: 1, toasts: [] });
  useEditor.setState(useEditor.getInitialState());
});
afterEach(cleanup);

const sent = () => execute.mock.calls.map(([c]) => c);
const at = (p: [number, number], more: object = {}) => ({ ...planToClient(...p), button: 0, ...more });
const both = () => act(() => useEditor.getState().selectMany([{ type: 'furniture', id: one.id }, { type: 'furniture', id: two.id }]));

function emptyProject(): Snapshot {
  const s = structuredClone(FIXTURE);
  Object.assign(s.document, { walls: {}, openings: {}, roomTags: {}, roofs: {}, furniture: {}, columns: {}, stairs: {}, balconies: {}, fences: {}, structures: {}, annotations: {} });
  s.document.levels = [s.document.levels[0]];
  return Object.assign(s, { rooms: [], stairs: [], roofs: [], items: [], filePath: null, dirty: false });
}

describe('several selected elements', () => {
  it('Shift-click selects two; dragging one moves both in one command', async () => {
    render(<PlanEditor />);
    const el = screen.getByTestId('plan-editor');
    fireEvent.pointerDown(el, at(one.position));
    fireEvent.pointerUp(el, at(one.position));
    fireEvent.pointerDown(el, at(two.position, { shiftKey: true }));
    fireEvent.pointerUp(el, at(two.position, { shiftKey: true }));
    expect(useEditor.getState()).toMatchObject({ selection: { id: one.id }, extra: [{ id: two.id }] });
    const to: [number, number] = [two.position[0] + 0.5, two.position[1]];
    fireEvent.pointerDown(el, at(two.position));
    fireEvent.pointerMove(el, at(to));
    await act(async () => { fireEvent.pointerUp(el, at(to)); });
    const [c] = sent() as Extract<Command, { type: 'moveElements' }>[];
    expect(c.type).toBe('moveElements');
    expect([...c.elements.furniture!].sort()).toEqual([one.id, two.id].sort());
    expect(c.delta[0]).toBeCloseTo(0.5, 6);
    expect(c.delta[1]).toBeCloseTo(0, 6);
  });

  it('a box around the house selects its walls; a click on empty ground clears', () => {
    render(<PlanEditor />);
    const el = screen.getByTestId('plan-editor');
    fireEvent.pointerDown(el, at([-1.2, -1.2]));
    fireEvent.pointerMove(el, at([5, 5]));
    expect(screen.getByTestId('marquee')).toBeTruthy();
    fireEvent.pointerMove(el, at([11.2, 9.2]));
    fireEvent.pointerUp(el, at([11.2, 9.2]));
    const s = useEditor.getState();
    const walls = [s.selection, ...s.extra].filter((x) => x?.type === 'wall');
    expect(walls).toHaveLength(Object.values(doc.walls).filter((w) => w.level === level).length);
    fireEvent.pointerDown(el, at([-1.2, -1.2]));
    fireEvent.pointerUp(el, at([-1.2, -1.2]));
    expect(useEditor.getState()).toMatchObject({ selection: null, extra: [] });
  });

  it('deletes all of them, and shows a shared panel', async () => {
    render(<PropertiesPanel />);
    both();
    expect(screen.getByText('2 objects selected')).toBeTruthy();
    await act(async () => { deleteSelection(); });
    const [c] = sent() as Extract<Command, { type: 'deleteElements' }>[];
    expect([...c.furniture!].sort()).toEqual([one.id, two.id].sort());
  });

  it('hides, isolates and shows everything again', () => {
    both();
    act(() => { hideSelection(); });
    expect(useEditor.getState().hidden).toEqual(expect.arrayContaining([one.id, two.id]));
    act(() => { showEverything(); });
    expect(useEditor.getState()).toMatchObject({ hidden: [], isolated: null });
    both();
    act(() => { isolateSelection(); });
    expect(useEditor.getState().isolated).toEqual(expect.arrayContaining([one.id, two.id]));
  });
});

describe('free roof outline', () => {
  it('clicking the first corner again closes the outline', async () => {
    render(<><ToolPalette /><PlanEditor /></>);
    act(() => useEditor.getState().setTool('roof'));
    fireEvent.click(screen.getByTestId('roof-outline'));
    const el = screen.getByTestId('plan-editor');
    const pts: [number, number][] = [[-2, -2], [2, -2], [4, 1], [-2, 1]];
    for (const p of [...pts, pts[0]]) {
      fireEvent.pointerMove(el, at(p));
      await act(async () => { fireEvent.pointerDown(el, at(p)); });
      fireEvent.pointerUp(el, at(p));
    }
    const [c] = sent() as Extract<Command, { type: 'addRoofOutline' }>[];
    expect(c).toMatchObject({ type: 'addRoofOutline', level, shape: 'hip' });
    expect(c.points).toHaveLength(4);
  });

  it('a roof has its own colour', async () => {
    const roof = Object.keys(doc.roofs)[0];
    render(<PropertiesPanel />);
    act(() => useEditor.getState().select({ type: 'roof', id: roof }));
    await act(async () => { fireEvent.change(screen.getByTestId('roof-color'), { target: { value: '#aa3322' } }); });
    expect(sent()[0]).toEqual({ type: 'updateRoof', id: roof, patch: { color: '#aa3322' } });
  });
});

describe('own textures', () => {
  it('imports a picture and selects the new material', async () => {
    const snapshot = structuredClone(FIXTURE);
    const base = Object.values(snapshot.document.materials)[0];
    snapshot.document.materials['custom-1'] = { ...base, id: 'custom-1', name: 'My tiles', texture: 'image:abc/t.png' };
    pick.mockResolvedValue('/tmp/t.png');
    importTexture.mockResolvedValue({ snapshot, scene: { full: false, removed: [], upserts: [] } });
    render(<><MaterialLibrary /><PropertiesPanel /></>);
    await act(async () => { fireEvent.click(screen.getByTestId('import-texture')); });
    expect(importTexture).toHaveBeenCalledWith('/tmp/t.png', 'paint', 1);
    expect(useEditor.getState().selection).toEqual({ type: 'material', id: 'custom-1' });
    expect(screen.getByText('Own picture')).toBeTruthy();
    await act(async () => { fireEvent.click(screen.getByTestId('delete-material')); });
    expect(sent()[0]).toEqual({ type: 'deleteMaterial', id: 'custom-1' });
  });

  it('cancelling the file dialog does nothing', async () => {
    pick.mockResolvedValue(null);
    render(<MaterialLibrary />);
    await act(async () => { fireEvent.click(screen.getByTestId('import-texture')); });
    expect(importTexture).not.toHaveBeenCalled();
  });
});

describe('beginner mode', () => {
  it('builds the house from its outside size and the number of floors', async () => {
    useProject.setState({ snapshot: emptyProject() });
    render(<><Toolbar /><ToolPalette /></>);
    fireEvent.click(screen.getByTestId('mode-beginner'));
    expect(localStorage.getItem('hds-mode')).toBe('beginner');
    fireEvent.click(screen.getByTestId('guide-floors-2'));
    await act(async () => { fireEvent.click(screen.getByTestId('guide-create')); });
    const [walls, floor] = sent() as [Extract<Command, { type: 'addWalls' }>, Command];
    const t = doc.settings.exteriorWallThickness;
    expect(walls).toMatchObject({ type: 'addWalls', level, closed: true, kind: 'exterior' });
    expect(walls.points[2][0] + t).toBeCloseTo(10, 9);
    expect(walls.points[2][1] + t).toBeCloseTo(8, 9);
    expect(floor).toEqual({ type: 'addLevel', name: null, copyFrom: level });
    expect(sent()).toHaveLength(2);
  });

  it('every step opens, and naming a room sends its type', async () => {
    useEditor.setState({ mode: 'beginner' });
    render(<ToolPalette />);
    for (let i = 0; i < 7; i++) fireEvent.click(screen.getByTestId('guide-next'));
    expect(screen.getByText('Save project')).toBeTruthy();
    expect((screen.getByTestId('guide-next') as HTMLButtonElement).disabled).toBe(true);
    act(() => useEditor.setState({ guideStep: 1 }));
    const room = FIXTURE.rooms.find((r) => r.level === level)!;
    await act(async () => { fireEvent.change(screen.getByLabelText(`Type of ${room.name}`), { target: { value: 'office' } }); });
    expect(sent()[0]).toMatchObject({ type: 'setRoomTag', kind: 'office', level });
  });

  it('hides advanced properties, and advanced mode brings them back', () => {
    render(<PropertiesPanel />);
    act(() => useEditor.getState().select({ type: 'furniture', id: one.id }));
    const headings = () => screen.getAllByRole('heading').map((h) => h.textContent);
    const full = headings();
    act(() => useEditor.getState().setMode('beginner'));
    expect(headings().length).toBeLessThan(full.length);
    act(() => useEditor.getState().setMode('advanced'));
    expect(headings()).toEqual(full);
  });
});

describe('start screen and recent projects', () => {
  it('starts guided', async () => {
    useEditor.setState({ welcome: true });
    render(<Welcome />);
    await act(async () => {});
    fireEvent.click(screen.getByTestId('welcome-guided'));
    expect(useEditor.getState()).toMatchObject({ welcome: false, mode: 'beginner', guideStep: 0 });
  });

  it('opens a recent project from the toolbar', async () => {
    openProject.mockResolvedValue({ snapshot: structuredClone(FIXTURE), scene: { full: true, removed: [], upserts: [] } });
    render(<Toolbar />);
    await act(async () => { fireEvent.click(screen.getByTestId('recent-open')); });
    await act(async () => { fireEvent.click(screen.getByTestId('recent-item')); });
    expect(openProject).toHaveBeenCalledWith('/tmp/villa.hds');
    expect(screen.queryByTestId('recent-item')).toBeNull();
  });
});
