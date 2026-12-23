// @vitest-environment jsdom
/**
 * Phase 8 UI tests: lighting (quality presets, time, place, night), saved
 * views, and the export dialog (plans, 3D model, pictures, schedules,
 * presentation). WebGL rendering is mocked; the tests check what is sent
 * to the backend.
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { act, cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import type { Command, ExportReport, Report, SavedView, SunInfo } from '../types/model';
import { FIXTURE, installDom } from './dom';

const execute = vi.fn(async (_c: Command) => null);
const done = (files = ['/out/file']): ExportReport => ({ files, warnings: [] });
const report: Report = {
  project: 'UI test house', description: '', unit: 'meters',
  levels: [{ name: 'Ground floor', elevation: 0, height: 2.8, rooms: 2, netArea: 70.5, grossArea: 80, exteriorWalls: 36, interiorWalls: 8 }],
  rooms: [
    { level: 'Ground floor', name: 'Living', kind: 'livingRoom', netArea: 41.2, grossArea: 48, perimeter: 26, length: 5.8, width: 7.8, height: 2.8, floor: 'Oak wood' },
    { level: 'Ground floor', name: 'Bedroom', kind: 'bedroom', netArea: 29.3, grossArea: 32, perimeter: 22, length: 3.8, width: 7.8, height: 2.8, floor: 'Carpet' },
  ],
  quantities: [{ group: 'Walls', item: 'Exterior walls, length', quantity: 36, unit: 'm', note: '' }],
  materials: [{ material: 'White paint', category: 'paint', usedFor: 'Wall finish, inside', area: 120.5 }],
  totals: { levels: 1, rooms: 2, netArea: 70.5, grossArea: 80, doors: 1, windows: 1, furniture: 2 },
};
const backend = {
  execute: (c: Command) => execute(c),
  stageBlob: vi.fn(async () => undefined),
  clearStaged: vi.fn(async () => undefined),
  writeExportFile: vi.fn(async (path: string) => path),
  exportPlans: vi.fn(async () => done()),
  planSvg: vi.fn(async () => ({ svg: '<svg/>', width: 420, height: 297, warnings: [] })),
  exportModel: vi.fn(async () => done(['/out/house.glb'])),
  reportData: vi.fn(async () => report),
  exportReport: vi.fn(async () => done()),
  exportElevations: vi.fn(async () => done()),
  exportPresentation: vi.fn(async () => ({ files: ['/out/p.pdf'], warnings: ['Ground floor does not fit.'] })),
};
vi.mock('../services/backend', () => ({ isTauri: () => false, backend }));
const savePath = vi.fn(async (_o: unknown): Promise<string | null> => '/out/House plans.svg');
vi.mock('@tauri-apps/plugin-dialog', () => ({ save: (o: unknown) => savePath(o), ask: async () => true, open: async () => null }));

// WebGL is not available in jsdom: the capture module is replaced.
const camera = { position: [12, 8, 14] as [number, number, number], target: [5, 1, 4] as [number, number, number], fov: 45 };
const capture = {
  currentCamera: vi.fn(() => camera),
  viewportHandle: vi.fn(() => ({})),
  nextFrames: vi.fn(async () => undefined),
  render3D: vi.fn(async () => new Blob([new Uint8Array([0xff, 0xd8, 1, 2])], { type: 'image/jpeg' })),
  renderElevation: vi.fn(async (side: string) => ({ blob: new Blob([new Uint8Array([0xff, 0xd8])]), frame: { side, u0: -0.5, u1: 10.5, v0: -0.3, v1: 7 } })),
  patternKeys: vi.fn(() => ['brick|#a0522d']),
  patternPng: vi.fn(async () => new Uint8Array([0x89, 0x50])),
  blobBytes: async (b: Blob) => new Uint8Array(await b.arrayBuffer()),
  setViewportHandle: vi.fn(),
};
vi.mock('../lib/capture', () => capture);

const { useProject } = await import('../stores/project');
const { useEditor } = await import('../stores/editor');
const { LightingPanel, ViewsPanel, toggleNight } = await import('../features/viewport-3d/Panels');
const { ExportDialog } = await import('../features/export/ExportDialog');

installDom();

const day: SunInfo = { azimuth: 300, elevation: 40, direction: [-0.6, 0.64, 0.4], daylight: 1, color: '#fff2e0', planDirection: [-0.8, 0.5] };
const night: SunInfo = { ...day, elevation: -20, daylight: 0 };
const sent = () => execute.mock.calls.map((c) => c[0]);

beforeEach(() => {
  vi.useRealTimers();
  execute.mockClear();
  for (const f of Object.values(backend)) if ('mockClear' in f) f.mockClear();
  for (const f of Object.values(capture)) if (typeof f === 'function' && 'mockClear' in f) f.mockClear();
  savePath.mockClear();
  useProject.setState({ snapshot: structuredClone(FIXTURE), scene: new Map(), sceneVersion: 1, toasts: [] });
  useEditor.setState(useEditor.getInitialState());
});
afterEach(cleanup);

const withViews = (views: SavedView[]) => {
  const s = structuredClone(FIXTURE);
  s.document.views = views;
  useProject.setState({ snapshot: s });
};
const view = (id: string, name: string, time: number | null = null): SavedView => ({ id, name, position: [1, 2, 3], target: [0, 1, 0], fov: 50, time });

describe('lighting panel', () => {
  it('sets quality, place and date through undoable commands', async () => {
    render(<LightingPanel sun={day} />);
    await act(async () => { fireEvent.click(screen.getByRole('tab', { name: 'High' })); });
    expect(sent()).toContainEqual({ type: 'updateRender', patch: { preset: 'high' } });
    await act(async () => { fireEvent.change(screen.getByLabelText('Place'), { target: { value: 'Tokyo' } }); });
    expect(sent()).toContainEqual({ type: 'updateRender', patch: { latitude: 35.68, longitude: 139.69, utcOffset: 9 } });
    await act(async () => { fireEvent.change(screen.getByLabelText('Month'), { target: { value: '7' } }); });
    expect(sent()).toContainEqual({ type: 'updateRender', patch: { month: 7 } });
    expect(screen.getByTestId('sun-readout').textContent).toContain('40° above the horizon, in the north-west');
  });

  it('a time drag sends one command once the slider settles', async () => {
    vi.useFakeTimers();
    render(<LightingPanel sun={day} />);
    const slider = screen.getByLabelText('Time of day');
    for (const v of ['15', '16.25', '17.5']) fireEvent.change(slider, { target: { value: v } });
    expect(screen.getByText('17:30')).toBeTruthy();
    expect(sent()).toEqual([]);
    await act(async () => { vi.advanceTimersByTime(400); });
    expect(sent()).toEqual([{ type: 'updateRender', patch: { time: 17.5 } }]);
  });

  it('night switches to the evening and back to the earlier time', async () => {
    await toggleNight(day);
    expect(sent()).toEqual([{ type: 'updateRender', patch: { time: 20.5 } }]);
    expect(useEditor.getState().dayTime).toBe(FIXTURE.document.render.time);
    execute.mockClear();
    await toggleNight(night);
    expect(sent()).toEqual([{ type: 'updateRender', patch: { time: FIXTURE.document.render.time } }]);
    expect(useEditor.getState().dayTime).toBeNull();
  });
});

describe('saved views', () => {
  it('saves the current camera under a default name', async () => {
    render(<ViewsPanel />);
    await act(async () => { fireEvent.click(screen.getByTestId('save-view')); });
    expect(sent()).toEqual([{ type: 'addView', name: 'View 1', position: camera.position, target: camera.target, fov: 45, time: null }]);
  });

  it('goes to, retimes, updates and deletes views', async () => {
    withViews([view('v1', 'Street'), view('v2', 'Garden at dusk', 19)]);
    render(<ViewsPanel />);
    // A view with its own time lights the 3D view at that time.
    fireEvent.click(within(screen.getByTestId('view-Garden at dusk')).getByText('Garden at dusk'));
    expect(useEditor.getState().viewRequest?.view).toEqual({ position: [1, 2, 3], target: [0, 1, 0], fov: 50 });
    expect(useEditor.getState().activeView).toBe('v2');
    await act(async () => { fireEvent.change(screen.getByLabelText('Time of Street'), { target: { value: '9' } }); });
    expect(sent()).toContainEqual({ type: 'updateView', id: 'v1', patch: { time: 9 } });
    await act(async () => { fireEvent.click(screen.getByLabelText('Update Street')); });
    expect(sent()).toContainEqual({ type: 'updateView', id: 'v1', patch: { position: camera.position, target: camera.target, fov: 45 } });
    await act(async () => { fireEvent.click(screen.getByLabelText('Delete Garden at dusk')); });
    expect(sent()).toContainEqual({ type: 'deleteView', id: 'v2' });
  });
});

const openExport = async (page: 'plans' | 'model' | 'image' | 'reports' | 'presentation' | 'elevations') => {
  useEditor.setState({ exportPage: page });
  await act(async () => { render(<ExportDialog />); });
};

describe('export dialog', () => {
  it('exports floor plans with the chosen format, floors and content', async () => {
    await openExport('plans');
    fireEvent.click(screen.getByRole('tab', { name: 'SVG' }));
    fireEvent.click(screen.getByTestId('plan-furniture'));
    fireEvent.change(screen.getByLabelText('Paper'), { target: { value: 'a4' } });
    fireEvent.change(screen.getByLabelText('Scale'), { target: { value: '100' } });
    await act(async () => { fireEvent.click(screen.getByTestId('export-go')); });
    expect(savePath).toHaveBeenCalledWith(expect.objectContaining({ filters: [{ name: 'SVG drawing', extensions: ['svg'] }] }));
    const [options, path] = backend.exportPlans.mock.calls[0] as unknown as [{ format: string; levels: string[]; plan: { furniture: boolean; roomNames: boolean }; sheet: { paper: string; scale: number } }, string];
    expect(options.format).toBe('svg');
    expect(options.levels).toEqual([FIXTURE.document.levels[0].id]);
    expect(options.plan.furniture).toBe(false);
    expect(options.plan.roomNames).toBe(true);
    expect(options.sheet).toMatchObject({ paper: 'a4', scale: 100 });
    expect(path).toBe('/out/House plans.svg');
    expect(useProject.getState().toasts.map((t) => t.message)).toContain('Floor plans saved.');
  });

  it('a cancelled save dialog exports nothing; no floors disables the button', async () => {
    savePath.mockResolvedValueOnce(null);
    await openExport('plans');
    await act(async () => { fireEvent.click(screen.getByTestId('export-go')); });
    expect(backend.exportPlans).not.toHaveBeenCalled();
    fireEvent.click(screen.getByTestId(`floor-${FIXTURE.document.levels[0].name}`));
    expect((screen.getByTestId('export-go') as HTMLButtonElement).disabled).toBe(true);
  });

  it('exports a 3D model with the procedural textures it uses', async () => {
    await openExport('model');
    fireEvent.click(screen.getByRole('tab', { name: 'GLB' }));
    fireEvent.click(screen.getByTestId('model-ceilings'));
    await act(async () => { fireEvent.click(screen.getByTestId('export-go')); });
    expect(backend.clearStaged).toHaveBeenCalled();
    expect(backend.stageBlob).toHaveBeenCalledWith('pattern:brick|#a0522d', new Uint8Array([0x89, 0x50]));
    expect(backend.exportModel).toHaveBeenCalledWith(expect.objectContaining({ format: 'glb', ceilings: true }), expect.any(String));
  });

  it('exports STL for printing at a model scale, without textures', async () => {
    await openExport('model');
    fireEvent.click(screen.getByRole('tab', { name: 'STL' }));
    fireEvent.change(screen.getByLabelText('STL scale'), { target: { value: '50' } });
    await act(async () => { fireEvent.click(screen.getByTestId('export-go')); });
    expect(backend.stageBlob).not.toHaveBeenCalled();
    expect(backend.exportModel).toHaveBeenCalledWith(expect.objectContaining({ format: 'stl', stlScale: 50 }), expect.any(String));
  });

  it('renders a picture from a saved view at the chosen size and quality', async () => {
    withViews([view('v1', 'Street', 18)]);
    await openExport('image');
    fireEvent.change(screen.getByLabelText('Camera'), { target: { value: 'v1' } });
    fireEvent.change(screen.getByLabelText('Size'), { target: { value: '2' } });
    fireEvent.change(screen.getByLabelText('Quality'), { target: { value: 'high' } });
    let during: { capturing: boolean; presetOverride: string | null; activeView: string | null } | null = null;
    capture.render3D.mockImplementationOnce(async () => {
      const s = useEditor.getState();
      during = { capturing: s.capturing, presetOverride: s.presetOverride, activeView: s.activeView };
      return new Blob([new Uint8Array([1])]);
    });
    await act(async () => { fireEvent.click(screen.getByTestId('export-go')); });
    expect(capture.render3D).toHaveBeenCalledWith(expect.objectContaining({ width: 3840, height: 2160, camera: { position: [1, 2, 3], target: [0, 1, 0], fov: 50 }, aoSamples: 12 }));
    // Gizmos hidden, the chosen quality and the view's own time while rendering; restored after.
    expect(during).toEqual({ capturing: true, presetOverride: 'high', activeView: 'v1' });
    expect(useEditor.getState().capturing).toBe(false);
    expect(useEditor.getState().presetOverride).toBeNull();
    expect(backend.writeExportFile).toHaveBeenCalledWith(expect.any(String), new Uint8Array([1]));
  });

  it('previews schedules and saves a table as CSV or the report as PDF', async () => {
    await openExport('reports');
    expect(screen.getByTestId('report-summary').textContent).toContain('2 rooms on 1 floor, 70.50 m²');
    const table = screen.getByTestId('report-table');
    expect(within(table).getByText('Living')).toBeTruthy();
    expect(within(table).getByText('41.20')).toBeTruthy();
    fireEvent.click(screen.getByRole('tab', { name: 'Materials' }));
    expect(within(screen.getByTestId('report-table')).getByText('White paint')).toBeTruthy();
    savePath.mockResolvedValueOnce('/out/materials.csv');
    await act(async () => { fireEvent.click(screen.getByTestId('export-csv')); });
    expect(backend.exportReport).toHaveBeenCalledWith('materials', expect.any(Object), '/out/materials.csv', expect.any(String));
    savePath.mockResolvedValueOnce('/out/report.pdf');
    await act(async () => { fireEvent.click(screen.getByTestId('export-report-pdf')); });
    expect(backend.exportReport).toHaveBeenLastCalledWith(null, expect.any(Object), '/out/report.pdf', expect.any(String));
  });

  it('builds a presentation from views, elevations, plans and the schedule', async () => {
    withViews([view('v1', 'Street'), view('v2', 'Garden')]);
    savePath.mockResolvedValueOnce('/out/p.pdf');
    await openExport('presentation');
    fireEvent.click(screen.getByTestId('pres-view-Garden'));
    await act(async () => { fireEvent.click(screen.getByTestId('export-go')); });
    // The current view plus "Garden", then four elevations.
    expect(capture.render3D).toHaveBeenCalledTimes(2);
    expect(capture.renderElevation).toHaveBeenCalledTimes(4);
    const staged = backend.stageBlob.mock.calls.map((c) => (c as unknown as [string])[0]);
    expect(staged).toEqual(['picture:0', 'picture:1', 'elevation:front', 'elevation:back', 'elevation:left', 'elevation:right']);
    const [options, pictures, frames, path] = backend.exportPresentation.mock.calls[0] as unknown as [{ plans: boolean; schedule: boolean }, { title: string; key: string }[], { side: string }[], string];
    expect(options).toMatchObject({ plans: true, schedule: true });
    expect(pictures).toEqual([{ title: '3D view', key: 'picture:0' }, { title: 'Garden', key: 'picture:1' }]);
    expect(frames.map((f) => f.side)).toEqual(['front', 'back', 'left', 'right']);
    expect(path).toBe('/out/p.pdf');
    // Warnings from Rust are shown.
    expect(useProject.getState().toasts.map((t) => t.message)).toContain('Ground floor does not fit.');
  });

  it('closes with Escape', async () => {
    await openExport('plans');
    fireEvent.keyDown(window, { key: 'Escape' });
    expect(useEditor.getState().exportPage).toBeNull();
  });
});
