/** Editor UI state (tools, view, selection). Not part of the saved project. */
import { create } from 'zustand';
import type { FenceStyle, Id, RenderPreset, Vec2, WallKind } from '../types/model';
import type { PlaceKey } from '../lib/furniture';
import type { CameraSpec } from '../lib/capture';
import { toggled, type ElementSel } from '../lib/multiselect';

export type Tool =
  | 'select' | 'wall' | 'room' | 'door' | 'window' | 'opening' | 'column' | 'stair' | 'roof' | 'balcony' | 'garageDoor'
  | 'fence' | 'canopy' | 'pergola' | 'furniture' | 'text' | 'dimension' | 'pan';
/** 2D pane: floor plan or one of the four exterior elevations. */
export type PlanView = 'plan' | 'front' | 'back' | 'left' | 'right';
export type ViewMode = '2d' | '3d' | 'split';
export type CameraPreset = 'perspective' | 'top' | 'front' | 'back' | 'left' | 'right';

export type Selection =
  | { type: 'wall'; id: Id }
  | { type: 'opening'; id: Id }
  | { type: 'room'; key: string }
  | { type: 'column'; id: Id }
  | { type: 'annotation'; id: Id }
  | { type: 'material'; id: string }
  | { type: 'stair'; id: Id }
  | { type: 'roof'; id: Id }
  | { type: 'balcony'; id: Id }
  | { type: 'furniture'; id: Id }
  | { type: 'fence'; id: Id }
  | { type: 'structure'; id: Id }
  /** An asset in the library (not in the project): shows its details. */
  | { type: 'libraryAsset'; id: string }
  | null;

interface EditorState {
  tool: Tool;
  viewMode: ViewMode;
  levelId: Id | null;
  selection: Selection;
  /** More selected elements besides `selection` (Shift-click, box select). */
  extra: ElementSel[];
  /** Entities hidden in the 3D view, or the only ones shown. Not saved. */
  hidden: string[];
  isolated: string[] | null;
  wallKind: WallKind;
  snapGrid: boolean;
  snapEndpoints: boolean;
  snapAngle: boolean;
  /** Snap to walls of the floor below (alignment guide). */
  snapBelow: boolean;
  cursor: Vec2 | null;
  /** Live measurement shown in the status bar while drawing. */
  measure: string | null;
  sidebarTab: 'draw' | 'furniture' | 'materials';
  /** Right side of the window: properties, or the chat with Claude. */
  rightTab: 'properties' | 'agent';
  showCeilings: boolean;
  /** Hide floors above the current one in 3D (cutaway). */
  cutAbove: boolean;
  cameraRequest: { preset: CameraPreset; n: number };
  projection: 'perspective' | 'orthographic';
  /** Walking through the house; `n` changes with every new start. */
  walk: { from: 'inside' | 'outside'; n: number } | null;
  /** Cut the 3D model open along an axis, at `at` metres; `flip` keeps the other side. */
  section: { axis: 'x' | 'y' | 'z'; at: number; flip: boolean } | null;
  /** Guided steps with the essentials, or every tool and property. */
  mode: 'beginner' | 'advanced';
  guideStep: number;
  /** Start screen (guided or empty start, recent projects). */
  welcome: boolean;
  /** Roof tool: drag a rectangle, or click the corners of any outline. */
  roofDraw: 'rectangle' | 'outline';
  roofShape: 'hip' | 'flat' | 'shed';
  planView: PlanView;
  /** Balcony tool: balcony (railings) or terrace. */
  balconyKind: 'balcony' | 'terrace';
  /** Furniture tool: the catalog item or library asset being placed. */
  furnitureKind: PlaceKey | null;
  fenceStyle: FenceStyle;
  /** Saved view whose own time of day lights the 3D view (null: project time). */
  activeView: string | null;
  /** Rendering a picture: gizmos, grid and selection highlights are hidden. */
  capturing: boolean;
  /** Quality used while rendering a picture (the project's own stays saved). */
  presetOverride: RenderPreset | null;
  /** Request to move the 3D camera to a saved view. */
  viewRequest: { view: CameraSpec; n: number } | null;
  /** Popover open over the 3D view. */
  panel3d: 'lighting' | 'views' | 'section' | null;
  /** Export dialog open (and on which page). */
  exportPage: ExportPage | null;
  /** Clock time before switching to night, to switch back. */
  dayTime: number | null;
  /** Catalog item currently being dragged from the library (for previews). */
  dragFurniture: PlaceKey | null;
  /** Furniture tab: built-in catalog or the imported-model library. */
  furnitureSource: 'catalog' | 'library';
  setTool: (t: Tool) => void;
  setViewMode: (m: ViewMode) => void;
  setLevel: (id: Id | null) => void;
  select: (s: Selection) => void;
  /** Shift-click: add to or remove from the selection. */
  toggleSelect: (s: ElementSel) => void;
  selectMany: (s: ElementSel[]) => void;
  setMode: (m: 'beginner' | 'advanced') => void;
  set: (p: Partial<EditorState>) => void;
  requestCamera: (preset: CameraPreset) => void;
  requestView: (view: CameraSpec) => void;
}

export type ExportPage = 'plans' | 'elevations' | 'model' | 'image' | 'reports' | 'presentation';

const MODE_KEY = 'hds-mode';
/** The mode chosen last time (kept on this computer). */
function storedMode(): 'beginner' | 'advanced' {
  try {
    return localStorage.getItem(MODE_KEY) === 'beginner' ? 'beginner' : 'advanced';
  } catch {
    return 'advanced';
  }
}

export const useEditor = create<EditorState>((set) => ({
  tool: 'select',
  viewMode: 'split',
  levelId: null,
  selection: null,
  extra: [],
  hidden: [],
  isolated: null,
  wallKind: 'exterior',
  snapGrid: true,
  snapEndpoints: true,
  snapAngle: true,
  snapBelow: true,
  cursor: null,
  measure: null,
  sidebarTab: 'draw',
  rightTab: 'properties',
  showCeilings: false,
  cutAbove: true,
  cameraRequest: { preset: 'perspective', n: 0 },
  projection: 'perspective',
  walk: null,
  section: null,
  mode: storedMode(),
  guideStep: 0,
  welcome: false,
  roofDraw: 'rectangle',
  roofShape: 'hip',
  planView: 'plan',
  balconyKind: 'balcony',
  furnitureKind: null,
  fenceStyle: 'picket',
  activeView: null,
  capturing: false,
  presetOverride: null,
  viewRequest: null,
  panel3d: null,
  exportPage: null,
  dayTime: null,
  dragFurniture: null,
  furnitureSource: 'catalog',
  setTool: (tool) => set({ tool, measure: null }),
  setViewMode: (viewMode) => set({ viewMode }),
  setLevel: (levelId) => set({ levelId, selection: null, extra: [] }),
  select: (selection) => set({ selection, extra: [] }),
  toggleSelect: (el) => set((s) => toggled(s, el)),
  selectMany: (els) => set({ selection: els[0] ?? null, extra: els.slice(1) }),
  setMode: (mode) => {
    try {
      localStorage.setItem(MODE_KEY, mode);
    } catch {
      // Private storage may be unavailable; the choice then lasts for this session.
    }
    set({ mode, sidebarTab: 'draw' });
  },
  set: (p) => set(p),
  requestCamera: (preset) => set((s) => ({ cameraRequest: { preset, n: s.cameraRequest.n + 1 }, activeView: null, walk: null })),
  // Saved views are perspective cameras.
  requestView: (view) => set((s) => ({ walk: null, projection: 'perspective', viewRequest: { view, n: (s.viewRequest?.n ?? 0) + 1 } })),
}));
