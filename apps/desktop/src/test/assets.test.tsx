// @vitest-environment jsdom
/**
 * Phase 7 UI tests: the imported-model library (search, filters, favourites,
 * folders, details, licences), the 3D Warehouse workflow, importing,
 * placing a library model, and properties of placed imported models.
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { act, cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import type { AssetEntry, Command, Furniture, ProjectAsset } from '../types/model';
import { FIXTURE, installDom, planToClient } from './dom';

const entry = (id: string, name: string, extra: Partial<AssetEntry> = {}): AssetEntry => ({
  id, name, category: 'Furniture', tags: [], favorite: false, folder: null, license: 'unknown', licenseNote: null, author: null,
  sourceUrl: null, fileName: `${name}.zip`, fileSize: 2_400_000, sha256: id, addedUnix: 1_700_000_000, lastUsedUnix: null,
  size: [0.8, 0.6, 1.0], nativeSize: [0.8, 0.6, 1.0], triangles: 1234, materials: 3, textures: 2,
  import: { format: 'dae', container: 'zip', convertedWith: null, modelFile: 'model.dae', units: 'inches', unitsFromFile: true, unitMetres: 0.0254, author: null, authoringTool: 'SketchUp 23', licenseText: null, warnings: [] },
  symbol: [[[-0.4, -0.3], [0.4, -0.3], [0.4, 0.3], [-0.4, 0.3]]],
  ...extra,
});

let entries: AssetEntry[] = [];
const libraryState = () => ({ entries, folders: ['Dining'], categories: ['Furniture', 'Lighting', 'Plants'], converters: [{ name: 'Blender', path: '/opt/blender', formats: ['fbx'], website: '' }], extensions: ['dae', 'fbx', 'glb', 'zip'] });

const execute = vi.fn(async (_c: Command) => null);
const backend = {
  execute: (c: Command) => execute(c),
  libraryList: vi.fn(async () => libraryState()),
  libraryDetectConverters: vi.fn(async () => libraryState()),
  libraryImport: vi.fn(async (paths: string[]) => paths.map((path) => ({ path, outcome: { entry: entries[0], duplicate: true }, error: null }))),
  libraryUpdate: vi.fn(async (id: string, patch: Partial<AssetEntry>) => ({ ...entries.find((e) => e.id === id)!, ...patch })),
  libraryDelete: vi.fn(async () => undefined),
  libraryAddFolder: vi.fn(async () => libraryState()),
  libraryRenameFolder: vi.fn(async () => libraryState()),
  libraryThumbnail: vi.fn(async () => new Uint8Array([0x89, 0x50, 0x4e, 0x47])),
  placeAsset: vi.fn(async () => null),
  assetTexture: vi.fn(async () => new Uint8Array()),
  openExternal: vi.fn(async () => undefined),
};
vi.mock('../services/backend', () => ({ isTauri: () => false, backend }));
const dialogOpen = vi.fn(async () => ['/Downloads/Chair.zip']);
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: () => dialogOpen(), ask: async () => true }));

const { useProject } = await import('../stores/project');
const { useEditor } = await import('../stores/editor');
const { useLibrary, filterLibrary } = await import('../stores/library');
const { AssetLibrary } = await import('../features/assets/AssetLibrary');
const { PropertiesPanel } = await import('../features/properties/PropertiesPanel');
const { PlanEditor } = await import('../features/floor-plan/PlanEditor');
const { resizeKeeping } = await import('../features/assets/AssetDetails');

installDom();
URL.createObjectURL = () => 'blob:thumb';

const level = FIXTURE.document.levels[0].id;

beforeEach(() => {
  entries = [
    entry('a1', 'Oak dining chair', { favorite: true, tags: ['oak'], folder: 'Dining', lastUsedUnix: 1_700_000_500 }),
    entry('a2', 'Floor lamp', { category: 'Lighting' }),
    entry('a3', 'Monstera', { category: 'Plants', lastUsedUnix: 1_700_000_900, import: { ...entry('x', 'x').import, units: 'centimetres', unitsFromFile: false, warnings: ['The file does not state its units; centimetres were assumed.'] } }),
  ];
  for (const f of Object.values(backend)) if ('mockClear' in f) f.mockClear();
  execute.mockClear();
  useProject.setState({ snapshot: structuredClone(FIXTURE), scene: new Map(), sceneVersion: 1, toasts: [] });
  useEditor.setState(useEditor.getInitialState());
  useLibrary.setState({ ...useLibrary.getInitialState(), ...libraryState(), loaded: true });
});
afterEach(cleanup);

describe('library search and filters', () => {
  it('searches names and tags; favourites first', () => {
    expect(filterLibrary(entries, '', { kind: 'all' }, 'all').map((e) => e.id)).toEqual(['a1', 'a2', 'a3']);
    expect(filterLibrary(entries, 'oak', { kind: 'all' }, 'all').map((e) => e.id)).toEqual(['a1']);
    expect(filterLibrary(entries, '', { kind: 'favorites' }, 'all').map((e) => e.id)).toEqual(['a1']);
    expect(filterLibrary(entries, '', { kind: 'recent' }, 'all').map((e) => e.id)).toEqual(['a3', 'a1']);
    expect(filterLibrary(entries, '', { kind: 'folder', folder: 'Dining' }, 'all').map((e) => e.id)).toEqual(['a1']);
    expect(filterLibrary(entries, '', { kind: 'all' }, 'Plants').map((e) => e.id)).toEqual(['a3']);
  });

  it('the panel lists models with thumbnails and filters them', async () => {
    await act(async () => { render(<AssetLibrary />); });
    expect(screen.getByTestId('asset-a1')).toBeTruthy();
    expect(backend.libraryThumbnail).toHaveBeenCalledWith('a1');
    fireEvent.change(screen.getByTestId('asset-search'), { target: { value: 'lamp' } });
    expect(screen.queryByTestId('asset-a1')).toBeNull();
    expect(screen.getByTestId('asset-a2')).toBeTruthy();
    fireEvent.change(screen.getByTestId('asset-search'), { target: { value: '' } });
    fireEvent.change(screen.getByTestId('asset-filter'), { target: { value: 'favorites' } });
    expect(screen.getByTestId('asset-a1')).toBeTruthy();
    expect(screen.queryByTestId('asset-a2')).toBeNull();
  });

  it('a new folder is created inline', async () => {
    await act(async () => { render(<AssetLibrary />); });
    fireEvent.change(screen.getByTestId('asset-filter'), { target: { value: '+folder' } });
    const input = screen.getByTestId('asset-new-folder');
    fireEvent.change(input, { target: { value: 'Garden' } });
    await act(async () => { fireEvent.keyDown(input, { key: 'Enter' }); });
    expect(backend.libraryAddFolder).toHaveBeenCalledWith('Garden');
  });
});

describe('3D Warehouse workflow and importing', () => {
  it('opens 3D Warehouse in the browser and explains the Collada download', async () => {
    await act(async () => { render(<AssetLibrary />); });
    expect(screen.getByTestId('warehouse-note').textContent).toContain('Opens Trimble’s website in your browser');
    fireEvent.click(screen.getByTestId('open-warehouse'));
    expect(backend.openExternal).toHaveBeenCalledWith('https://3dwarehouse.sketchup.com/');
    fireEvent.click(screen.getByTestId('warehouse-help-toggle'));
    const help = screen.getByTestId('warehouse-help');
    expect(help.textContent).toContain('Collada File (.dae)');
    expect(help.textContent).toContain('converted with Blender');
  });

  it('Import model… imports the chosen files; duplicates are reported and selected', async () => {
    await act(async () => { render(<><AssetLibrary /><PropertiesPanel /></>); });
    await act(async () => { fireEvent.click(screen.getByTestId('asset-import')); });
    expect(backend.libraryImport).toHaveBeenCalledWith(['/Downloads/Chair.zip'], {});
    expect(useProject.getState().toasts.some((t) => t.message.includes('already in the library'))).toBe(true);
    expect(useEditor.getState().selection).toEqual({ type: 'libraryAsset', id: 'a1' });
    expect(screen.getByTestId('asset-details')).toBeTruthy();
  });
});

describe('asset details', () => {
  const open = async (id: string) => {
    act(() => useEditor.setState({ selection: { type: 'libraryAsset', id } }));
    await act(async () => { render(<PropertiesPanel />); });
  };

  it('shows file facts and the licence note; licence changes are saved', async () => {
    await open('a1');
    const d = screen.getByTestId('asset-details');
    expect(d.textContent).toContain('COLLADA (.dae) in .zip');
    expect(d.textContent).toContain('2.3 MB');
    expect(d.textContent).toContain('1,234');
    expect(screen.getByTestId('asset-license-note').textContent).toContain('Check the licence');
    const select = within(d).getByDisplayValue('Unknown') as HTMLSelectElement;
    await act(async () => { fireEvent.change(select, { target: { value: 'warehouse3d' } }); });
    expect(backend.libraryUpdate).toHaveBeenCalledWith('a1', { license: 'warehouse3d' });
  });

  it('guessed units are flagged and can be changed; size edits keep proportions', async () => {
    await open('a3');
    expect(screen.getByTestId('asset-units-note').textContent).toContain('does not state its units');
    expect(screen.getByTestId('asset-warnings').textContent).toContain('centimetres were assumed');
    const d = screen.getByTestId('asset-details');
    await act(async () => { fireEvent.change(within(d).getByDisplayValue('Centimetres'), { target: { value: 'inches' } }); });
    expect(backend.libraryUpdate).toHaveBeenCalledWith('a3', { units: 'inches' });
    const width = screen.getAllByText('Width')[0].closest('label')!.querySelector('input')!;
    fireEvent.change(width, { target: { value: '1.6' } });
    await act(async () => { fireEvent.blur(width); });
    expect(backend.libraryUpdate).toHaveBeenLastCalledWith('a3', { size: [1.6, 1.2, 2] });
    expect(resizeKeeping([2, 1, 0.5], 2, 1)).toEqual([4, 2, 1]);
  });

  it('removing asks first, then deletes and clears the selection', async () => {
    await open('a2');
    await act(async () => { fireEvent.click(screen.getByTestId('asset-delete')); });
    expect(backend.libraryDelete).toHaveBeenCalledWith('a2');
    expect(useEditor.getState().selection).toBeNull();
  });
});

describe('placing and editing imported models', () => {
  it('clicking a model arms placement; clicking the plan places it through the backend', async () => {
    await act(async () => { render(<><AssetLibrary /><PlanEditor /></>); });
    fireEvent.click(screen.getByTestId('asset-a2'));
    expect(useEditor.getState()).toMatchObject({ tool: 'furniture', furnitureKind: 'asset:a2', selection: { type: 'libraryAsset', id: 'a2' } });
    const el = screen.getByTestId('plan-editor');
    fireEvent.pointerMove(el, planToClient(4.52, 4.47));
    expect(screen.getByTestId('furniture-ghost')).toBeTruthy();
    await act(async () => { fireEvent.pointerDown(el, { ...planToClient(4.52, 4.47), button: 0 }); });
    expect(backend.placeAsset).toHaveBeenCalledWith('a2', level, [4.5, 4.5], 0);
    expect(execute).not.toHaveBeenCalled();
  });

  it('placed models show their source, a missing-data warning and proportional resizing', async () => {
    const snap = structuredClone(FIXTURE);
    const asset: ProjectAsset = {
      id: 'a1', name: 'Oak dining chair', format: 'dae', fileName: 'chair.zip', sha256: 'x', nativeSize: [0.5, 0.5, 1], license: '3D Warehouse General Model License',
      licenseNote: null, author: 'Jane', sourceUrl: 'https://3dwarehouse.sketchup.com/model/x', triangles: 900, materials: [],
    };
    const f: Furniture = { ...Object.values(snap.document.furniture)[0], id: 'imp1', kind: 'imported', asset: 'a1', name: 'Oak dining chair', size: [0.5, 0.5, 1], light: null };
    snap.document.assets = { a1: asset };
    snap.document.furniture = { ...snap.document.furniture, imp1: f };
    snap.missingAssets = ['a1'];
    useProject.setState({ snapshot: snap });
    act(() => useEditor.setState({ selection: { type: 'furniture', id: 'imp1' } }));
    await act(async () => { render(<PropertiesPanel />); });
    expect(screen.getByText('Imported model')).toBeTruthy();
    expect(screen.getByTestId('asset-missing')).toBeTruthy();
    expect(screen.getByText('3D Warehouse General Model License')).toBeTruthy();
    expect(screen.queryByText('Accent')).toBeNull(); // the model's own materials are used
    const height = screen.getAllByText('Height')[0].closest('label')!.querySelector('input')!;
    fireEvent.change(height, { target: { value: '2' } });
    await act(async () => { fireEvent.blur(height); });
    expect(execute).toHaveBeenLastCalledWith({ type: 'updateFurniture', id: 'imp1', patch: { size: [1, 1, 2] } });
    fireEvent.click(screen.getByText('Open the source page'));
    expect(backend.openExternal).toHaveBeenCalledWith('https://3dwarehouse.sketchup.com/model/x');
  });
});
