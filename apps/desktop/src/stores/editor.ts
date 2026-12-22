/** Editor UI state (tools, view, selection). Not part of the saved project. */
import { create } from 'zustand';
import type { Id, Vec2, WallKind } from '../types/model';

export type Tool = 'select' | 'wall' | 'room' | 'door' | 'window' | 'opening' | 'column' | 'stair' | 'text' | 'dimension' | 'pan';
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
  | null;

interface EditorState {
  tool: Tool;
  viewMode: ViewMode;
  levelId: Id | null;
  selection: Selection;
  wallKind: WallKind;
  snapGrid: boolean;
  snapEndpoints: boolean;
  snapAngle: boolean;
  /** Snap to walls of the floor below (alignment guide). */
  snapBelow: boolean;
  cursor: Vec2 | null;
  /** Live measurement shown in the status bar while drawing. */
  measure: string | null;
  sidebarTab: 'draw' | 'materials';
  showCeilings: boolean;
  /** Hide floors above the current one in 3D (cutaway). */
  cutAbove: boolean;
  cameraRequest: { preset: CameraPreset; n: number };
  setTool: (t: Tool) => void;
  setViewMode: (m: ViewMode) => void;
  setLevel: (id: Id | null) => void;
  select: (s: Selection) => void;
  set: (p: Partial<EditorState>) => void;
  requestCamera: (preset: CameraPreset) => void;
}

export const useEditor = create<EditorState>((set) => ({
  tool: 'select',
  viewMode: 'split',
  levelId: null,
  selection: null,
  wallKind: 'exterior',
  snapGrid: true,
  snapEndpoints: true,
  snapAngle: true,
  snapBelow: true,
  cursor: null,
  measure: null,
  sidebarTab: 'draw',
  showCeilings: false,
  cutAbove: true,
  cameraRequest: { preset: 'perspective', n: 0 },
  setTool: (tool) => set({ tool, measure: null }),
  setViewMode: (viewMode) => set({ viewMode }),
  setLevel: (levelId) => set({ levelId, selection: null }),
  select: (selection) => set({ selection }),
  set: (p) => set(p),
  requestCamera: (preset) => set((s) => ({ cameraRequest: { preset, n: s.cameraRequest.n + 1 } })),
}));
