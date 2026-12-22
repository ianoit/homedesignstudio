// @vitest-environment jsdom
/**
 * UI interaction tests: real components driven with pointer events against a
 * real engine snapshot; the backend is mocked so we can assert the exact
 * commands each interaction sends.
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

// Imported after the mock so the stores use it.
const { useProject } = await import('../stores/project');
const { useEditor } = await import('../stores/editor');
const { PlanEditor } = await import('../features/floor-plan/PlanEditor');
const { PropertiesPanel } = await import('../features/properties/PropertiesPanel');

installDom();

const doc = FIXTURE.document;
const roof = Object.values(doc.roofs)[0];
const frontWall = Object.values(doc.walls).find((w) => w.start[1] > 7.9 && w.end[1] > 7.9)!;

beforeEach(() => {
  execute.mockClear();
  useProject.setState({ snapshot: structuredClone(FIXTURE), scene: new Map(), sceneVersion: 1 });
  useEditor.setState(useEditor.getInitialState());
});
afterEach(cleanup);

function plan() {
  render(<PlanEditor />);
  return screen.getByTestId('plan-editor');
}

/** Press at `a`, drag through `b`, release (plan metres). Each event is its own act(). */
function drag(el: Element, a: [number, number], b: [number, number]) {
  fireEvent.pointerMove(el, planToClient(...a));
  fireEvent.pointerDown(el, { ...planToClient(...a), button: 0 });
  fireEvent.pointerMove(el, planToClient((a[0] + b[0]) / 2, (a[1] + b[1]) / 2));
  fireEvent.pointerMove(el, planToClient(...b));
  fireEvent.pointerUp(el, { ...planToClient(...b), button: 0 });
}

const sent = () => execute.mock.calls.map(([c]) => c);

describe('plan editor interactions', () => {
  it('roof tool: dragging a rectangle adds a roof over it', async () => {
    const el = plan();
    act(() => useEditor.getState().setTool('roof'));
    drag(el, [2, 2], [5, 6]);
    expect(sent()).toEqual([{ type: 'addRoof', level: doc.levels[0].id, center: [3.5, 4], size: [3, 4], rotation: 0, shape: 'gable' }]);
  });

  it('balcony tool: dragging adds a balcony of the chosen kind', async () => {
    const el = plan();
    act(() => useEditor.setState({ tool: 'balcony', balconyKind: 'terrace' }));
    drag(el, [11, 1], [13, 4]);
    expect(sent()).toEqual([{ type: 'addBalcony', level: doc.levels[0].id, kind: 'terrace', center: [12, 2.5], size: [2, 3], rotation: 0 }]);
  });

  it('a drag smaller than the minimum size adds nothing', async () => {
    const el = plan();
    act(() => useEditor.getState().setTool('roof'));
    drag(el, [2, 2], [2.2, 5]);
    expect(sent()).toEqual([]);
  });

  it('garage door tool: clicking a wall inserts a garage door at that spot', async () => {
    const el = plan();
    act(() => useEditor.getState().setTool('garageDoor'));
    fireEvent.pointerMove(el, planToClient(3, 8));
    fireEvent.pointerDown(el, { ...planToClient(3, 8), button: 0 });
    const [c] = sent();
    expect(c).toMatchObject({ type: 'addOpening', wall: frontWall.id, kind: 'garageDoor', width: null, height: null, sill: null });
    // The front wall runs from (10, 8) to (0, 8): x = 3 is 7 m along it.
    expect((c as Extract<Command, { type: 'addOpening' }>).offset).toBeCloseTo(7, 6);
  });

  it('select tool: clicking the roof overhang selects the roof and dragging moves it', async () => {
    const el = plan();
    // Between the outer wall face (y = -0.075) and the eave (y = -0.575).
    drag(el, [5, -0.35], [6, 0.15]);
    expect(useEditor.getState().selection).toEqual({ type: 'roof', id: roof.id });
    const [c] = sent() as Extract<Command, { type: 'updateRoof' }>[];
    expect(c.type).toBe('updateRoof');
    expect(c.id).toBe(roof.id);
    expect(c.patch.center![0]).toBeCloseTo(roof.center[0] + 1, 6);
    expect(c.patch.center![1]).toBeCloseTo(roof.center[1] + 0.5, 6);
  });

  it('clicking inside a room selects the room, not the roof above it', async () => {
    const el = plan();
    // (2, 4) is inside the left room and away from every hip/ridge line in plan.
    fireEvent.pointerDown(el, { ...planToClient(2, 4), button: 0 });
    fireEvent.pointerUp(el, { ...planToClient(2, 4), button: 0 });
    expect(useEditor.getState().selection?.type).toBe('room');
    expect(sent()).toEqual([]);
  });
});

describe('properties panel interactions', () => {
  it('apply facade style sends the chosen style', async () => {
    render(<PropertiesPanel />);
    const select = screen.getAllByRole<HTMLSelectElement>('combobox').find((s) => [...s.options].some((o) => o.value === 'tropicalModern'))!;
    fireEvent.change(select, { target: { value: 'tropicalModern' } });
    await act(async () => fireEvent.click(screen.getByTestId('apply-facade-style')));
    expect(sent()).toEqual([{ type: 'applyFacadeStyle', style: 'tropicalModern', roofs: true }]);
  });

  it('roof: turn ridge sends turnRidge and the top height comes from the generator', async () => {
    useEditor.getState().select({ type: 'roof', id: roof.id });
    render(<PropertiesPanel />);
    const info = FIXTURE.roofs.find((r) => r.id === roof.id)!;
    expect(info.ridgeHeight).toBeGreaterThan(0);
    expect(screen.getByText('Top above walls')).toBeTruthy();
    await act(async () => fireEvent.click(screen.getByRole('button', { name: /Turn ridge 90°/ })));
    expect(sent()).toEqual([{ type: 'updateRoof', id: roof.id, patch: { turnRidge: true } }]);
  });

  it('roof: an auto roof follows the walls and the switch turns that off', async () => {
    useEditor.getState().select({ type: 'roof', id: roof.id });
    render(<PropertiesPanel />);
    expect(roof.followWalls).toBe(true);
    expect(screen.getByTestId('roof-follow-note').textContent).toMatch(/Refits to the walls/);
    const toggle = screen.getByText('Follow walls').closest('label')!.querySelector('[role=switch]')!;
    await act(async () => fireEvent.click(toggle));
    expect(sent()).toEqual([{ type: 'updateRoof', id: roof.id, patch: { followWalls: false } }]);
  });

  it('auto roof sends the chosen shape for the current floor', async () => {
    render(<PropertiesPanel />);
    await act(async () => fireEvent.click(screen.getByTestId('level-auto-roof')));
    expect(sent()).toEqual([{ type: 'autoRoof', level: doc.levels[0].id, shape: 'gable' }]);
  });
});
