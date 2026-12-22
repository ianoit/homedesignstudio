/**
 * TypeScript mirror of the Rust protocol (crates/hds-core, crates/hds-building).
 * Keep in sync with the serde definitions; field names are camelCase.
 * See docs/PROTOCOL.md.
 */
export type Vec2 = [number, number];
export type Id = string;

export type LengthUnit = 'millimeters' | 'centimeters' | 'meters';
export type WallKind = 'exterior' | 'interior';
export type OpeningKind = 'door' | 'window' | 'opening' | 'garageDoor';
export type RoomKind =
  | 'generic' | 'livingRoom' | 'bedroom' | 'bathroom' | 'kitchen' | 'diningRoom'
  | 'garage' | 'laundry' | 'office' | 'storage' | 'balcony';

export interface ProjectMeta { name: string; description: string; createdUnix: number; modifiedUnix: number }

export interface Settings {
  displayUnit: LengthUnit;
  defaultLevelHeight: number;
  exteriorWallThickness: number;
  interiorWallThickness: number;
  slabThickness: number;
  gridSize: number;
  defaultWallMaterial: string;
  defaultFloorMaterial: string;
  defaultExteriorMaterial: string;
  windowFrameMaterial: string;
  doorMaterial: string;
  facadeStyle: FacadeStyle | null;
}

export type RoofShape = 'flat' | 'shed' | 'gable' | 'hip' | 'pyramid' | 'mansard';
export interface Roof {
  id: Id; level: Id; center: Vec2; size: Vec2; rotation: number; shape: RoofShape; pitch: number;
  overhang: number; thickness: number; material: string; baseOffset: number;
}
export interface RoofPatch {
  center?: Vec2; size?: Vec2; rotation?: number; shape?: RoofShape; pitch?: number;
  overhang?: number; thickness?: number; material?: string; baseOffset?: number;
}
export type BalconyKind = 'balcony' | 'terrace';
export interface Balcony {
  id: Id; level: Id; kind: BalconyKind; center: Vec2; size: Vec2; rotation: number; thickness: number;
  material: string; railing: boolean; railingHeight: number;
}
export interface BalconyPatch {
  kind?: BalconyKind; center?: Vec2; size?: Vec2; rotation?: number; thickness?: number;
  material?: string; railing?: boolean; railingHeight?: number;
}
export type FacadeStyle =
  | 'modernMinimalist' | 'tropicalModern' | 'scandinavian' | 'industrial' | 'contemporary'
  | 'classic' | 'mediterranean' | 'traditionalIndonesian' | 'japaneseMinimalist';

export interface Level { id: Id; name: string; elevation: number; height: number; slabThickness: number; visible: boolean }

export interface Wall {
  id: Id; level: Id; start: Vec2; end: Vec2; thickness: number; height: number | null;
  kind: WallKind; structural: boolean; material: string; exteriorMaterial: string | null; color: string | null;
}

export interface Opening {
  id: Id; wall: Id; kind: OpeningKind; offset: number; width: number; height: number; sill: number; flip: boolean;
}

export interface RoomTag { id: Id; level: Id; anchor: Vec2; name: string; kind: RoomKind; floorMaterial: string | null }

export type ColumnShape = 'rectangular' | 'round';
export interface Column {
  id: Id; level: Id; position: Vec2; size: Vec2; rotation: number; shape: ColumnShape;
  height: number | null; structural: boolean; material: string;
}
export type AnnotationKind =
  | { type: 'text'; position: Vec2; text: string; size: number }
  | { type: 'dimension'; start: Vec2; end: Vec2; offset: number };
export type Annotation = { id: Id; level: Id } & AnnotationKind;

export type StairShape = 'straight' | 'lShape';
export type TurnSide = 'left' | 'right';
export interface Stair {
  id: Id; level: Id; position: Vec2; direction: number; width: number; shape: StairShape;
  run: number; secondRun: number; turn: TurnSide; material: string; railing: boolean;
}
export interface StairInfo {
  id: Id; level: Id; topLevel: Id | null; rise: number; risers: number; riserHeight: number;
  treadDepth: number; secondTreadDepth: number | null; steps: { poly: Vec2[]; top: number }[];
  outline: Vec2[]; path: Vec2[]; warnings: string[];
}
export interface StairPatch {
  position?: Vec2; direction?: number; width?: number; shape?: StairShape; run?: number;
  secondRun?: number; turn?: TurnSide; material?: string; railing?: boolean;
}
export interface ElementSet { walls?: Id[]; columns?: Id[]; stairs?: Id[]; annotations?: Id[]; roofs?: Id[]; balconies?: Id[] }

export interface Material {
  id: string; name: string; category: string; color: string; roughness: number; metalness: number;
  opacity: number; texture: string | null; textureScale: number; textureRotation: number;
}

export interface Document {
  formatVersion: number;
  meta: ProjectMeta;
  settings: Settings;
  levels: Level[];
  walls: Record<Id, Wall>;
  openings: Record<Id, Opening>;
  roomTags: Record<Id, RoomTag>;
  columns: Record<Id, Column>;
  annotations: Record<Id, Annotation>;
  stairs: Record<Id, Stair>;
  roofs: Record<Id, Roof>;
  balconies: Record<Id, Balcony>;
  materials: Record<string, Material>;
}

export interface Room {
  key: string; level: Id; tag: Id | null; name: string; kind: RoomKind; floorMaterial: string; walls: Id[];
  boundary: Vec2[]; inner: Vec2[]; grossArea: number; netArea: number; perimeter: number; size: Vec2; interiorPoint: Vec2;
  sources: number[];
  /** Free-standing wall loops inside the room (centreline / outer face). */
  holes: Vec2[][];
  innerHoles: Vec2[][];
}

export interface Snapshot {
  revision: number; document: Document; rooms: Room[]; stairs: StairInfo[]; canUndo: boolean; canRedo: boolean;
  undoLabel: string | null; redoLabel: string | null; dirty: boolean; filePath: string | null;
}

export type ElementKind = 'wall' | 'floor' | 'slab' | 'ceiling' | 'frame' | 'glass' | 'doorLeaf' | 'column' | 'stair' | 'railing' | 'roof' | 'balcony';

export interface MeshData { positions: number[]; normals: number[]; uvs: number[]; indices: number[] }

export interface SceneElement { key: string; kind: ElementKind; entity: string; level: Id; material: string; color: string | null; mesh: MeshData }

export interface ScenePatch { full: boolean; upserts: SceneElement[]; removed: string[] }

export interface Update { snapshot: Snapshot; scene: ScenePatch }

export interface RecoveryInfo { originalPath: string | null; projectName: string; savedUnix: number }
export interface RecentEntry { path: string; name: string; openedUnix: number }
export interface Bootstrap { update: Update; recovery: RecoveryInfo | null; recent: RecentEntry[]; appVersion: string; startupError: string | null }

export interface WallPatch {
  start?: Vec2; end?: Vec2; thickness?: number; height?: number; followLevelHeight?: boolean;
  kind?: WallKind; structural?: boolean; material?: string; exteriorMaterial?: string; color?: string;
}
export interface ColumnPatch {
  position?: Vec2; size?: Vec2; rotation?: number; shape?: ColumnShape; height?: number;
  followLevelHeight?: boolean; structural?: boolean; material?: string;
}
export interface OpeningPatch { kind?: OpeningKind; offset?: number; width?: number; height?: number; sill?: number; flip?: boolean }
export interface LevelPatch { name?: string; elevation?: number; height?: number; slabThickness?: number; visible?: boolean }
export interface SettingsPatch {
  displayUnit?: LengthUnit; defaultLevelHeight?: number; exteriorWallThickness?: number;
  interiorWallThickness?: number; slabThickness?: number; gridSize?: number; defaultExteriorMaterial?: string;
  windowFrameMaterial?: string; doorMaterial?: string;
}

export type Command =
  | { type: 'addWalls'; level: Id; points: Vec2[]; closed: boolean; kind: WallKind; thickness: number | null }
  | { type: 'updateWall'; id: Id; patch: WallPatch }
  | { type: 'setWallLength'; id: Id; length: number; anchor: 'start' | 'end' | 'center' }
  | { type: 'moveNode'; level: Id; from: Vec2; to: Vec2 }
  | { type: 'moveWalls'; ids: Id[]; delta: Vec2 }
  | { type: 'deleteElements'; walls?: Id[]; openings?: Id[]; roomTags?: Id[]; columns?: Id[]; annotations?: Id[]; stairs?: Id[]; roofs?: Id[]; balconies?: Id[] }
  | { type: 'addStair'; level: Id; position: Vec2; direction: number; run: number; width: number | null }
  | { type: 'updateStair'; id: Id; patch: StairPatch }
  | { type: 'transferToLevel'; elements: ElementSet; target: Id; copy: boolean }
  | { type: 'addColumn'; level: Id; position: Vec2; size: Vec2 | null; shape: ColumnShape }
  | { type: 'updateColumn'; id: Id; patch: ColumnPatch }
  | { type: 'addAnnotation'; level: Id; kind: AnnotationKind }
  | { type: 'updateAnnotation'; id: Id; kind: AnnotationKind }
  | { type: 'addOpening'; wall: Id; kind: OpeningKind; offset: number; width: number | null; height: number | null; sill: number | null }
  | { type: 'updateOpening'; id: Id; patch: OpeningPatch }
  | { type: 'addLevel'; name: string | null; copyFrom: Id | null }
  | { type: 'updateLevel'; id: Id; patch: LevelPatch }
  | { type: 'deleteLevel'; id: Id }
  | { type: 'setRoomTag'; id: Id | null; level: Id; anchor: Vec2; name: string; kind: RoomKind; floorMaterial: string | null }
  | { type: 'updateMeta'; name: string | null; description: string | null }
  | { type: 'updateSettings'; patch: SettingsPatch }
  | { type: 'upsertMaterial'; material: Material }
  | { type: 'addRoof'; level: Id; center: Vec2; size: Vec2; rotation: number; shape: RoofShape }
  | { type: 'autoRoof'; level: Id; shape: RoofShape }
  | { type: 'updateRoof'; id: Id; patch: RoofPatch }
  | { type: 'addBalcony'; level: Id; kind: BalconyKind; center: Vec2; size: Vec2; rotation: number }
  | { type: 'updateBalcony'; id: Id; patch: BalconyPatch }
  | { type: 'applyFacadeStyle'; style: FacadeStyle; roofs: boolean };

export const ROOF_SHAPES: { shape: RoofShape; label: string }[] = [
  { shape: 'gable', label: 'Gable' },
  { shape: 'hip', label: 'Hip' },
  { shape: 'flat', label: 'Flat' },
  { shape: 'shed', label: 'Shed (lean-to)' },
  { shape: 'pyramid', label: 'Pyramid' },
  { shape: 'mansard', label: 'Mansard' },
];

/** Mirrors crates/hds-core/src/styles.rs (labels and summaries for the UI). */
export const FACADE_STYLES: { style: FacadeStyle; label: string; summary: string }[] = [
  { style: 'modernMinimalist', label: 'Modern minimalist', summary: 'White plaster, black frames, flat roof' },
  { style: 'tropicalModern', label: 'Tropical modern', summary: 'White plaster, deep 1 m overhang, 30° slate hip roof' },
  { style: 'scandinavian', label: 'Scandinavian', summary: 'White walls, oak doors, steep 40° metal gable' },
  { style: 'industrial', label: 'Industrial', summary: 'Red brick, black steel, 10° metal shed roof' },
  { style: 'contemporary', label: 'Contemporary', summary: 'Textured plaster, aluminium frames, low shed roof' },
  { style: 'classic', label: 'Classic', summary: 'Cream plaster, white frames, 30° clay hip roof' },
  { style: 'mediterranean', label: 'Mediterranean', summary: 'White plaster, walnut frames, 22° terracotta hip' },
  { style: 'traditionalIndonesian', label: 'Traditional Indonesian', summary: 'Wood cladding, 40° clay gable, 1 m overhang' },
  { style: 'japaneseMinimalist', label: 'Japanese minimalist', summary: 'White plaster, oak frames, 25° slate gable' },
];

export const ROOM_KINDS: { kind: RoomKind; label: string }[] = [
  { kind: 'generic', label: 'Room' },
  { kind: 'livingRoom', label: 'Living room' },
  { kind: 'bedroom', label: 'Bedroom' },
  { kind: 'bathroom', label: 'Bathroom' },
  { kind: 'kitchen', label: 'Kitchen' },
  { kind: 'diningRoom', label: 'Dining room' },
  { kind: 'garage', label: 'Garage' },
  { kind: 'laundry', label: 'Laundry room' },
  { kind: 'office', label: 'Office' },
  { kind: 'storage', label: 'Storage room' },
  { kind: 'balcony', label: 'Balcony' },
];
