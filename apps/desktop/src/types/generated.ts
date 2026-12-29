// Generated from the Rust protocol types by crates/hds-building/tests/bindings.rs.
// Do not edit. Regenerate: HDS_UPDATE_BINDINGS=1 cargo test -p hds-building --test bindings
/* eslint-disable */

export type LevelId = string;

export type WallId = string;

export type OpeningId = string;

export type RoomTagId = string;

export type ColumnId = string;

export type AnnotationId = string;

export type StairId = string;

export type RoofId = string;

export type BalconyId = string;

export type FurnitureId = string;

export type FenceId = string;

export type StructureId = string;

export type ViewId = string;

export type Document = { formatVersion: number, meta: ProjectMeta, settings: Settings, 
/**
 * Ordered bottom to top.
 */
levels: Array<Level>, walls: Record<WallId, Wall>, openings: Record<OpeningId, Opening>, roomTags: Record<RoomTagId, RoomTag>, columns: Record<ColumnId, Column>, annotations: Record<AnnotationId, Annotation>, stairs: Record<StairId, Stair>, roofs: Record<RoofId, Roof>, balconies: Record<BalconyId, Balcony>, furniture: Record<FurnitureId, Furniture>, fences: Record<FenceId, Fence>, structures: Record<StructureId, Structure>, materials: Record<string, Material>, 
/**
 * Imported 3D models used by this project (metadata; the mesh and
 * texture data live in the package's `assets/<id>/` folder).
 */
assets: Record<string, ProjectAsset>, 
/**
 * Sun, sky and render quality of the 3D view.
 */
render: RenderSettings, 
/**
 * Saved camera views for presentations, in display order.
 */
views: Array<SavedView>, };

export type ProjectMeta = { name: string, description: string, createdUnix: number, modifiedUnix: number, };

export type LengthUnit = "millimeters" | "centimeters" | "meters";

export type Settings = { displayUnit: LengthUnit, defaultLevelHeight: number, exteriorWallThickness: number, interiorWallThickness: number, slabThickness: number, gridSize: number, defaultWallMaterial: string, defaultFloorMaterial: string, defaultExteriorMaterial: string, windowFrameMaterial: string, doorMaterial: string, 
/**
 * Last facade style applied (for display only).
 */
facadeStyle: FacadeStyle | null, };

export type Level = { id: LevelId, name: string, elevation: number, 
/**
 * Floor-to-ceiling height; default wall height on this level.
 */
height: number, 
/**
 * Slab thickness below this level's floor.
 */
slabThickness: number, visible: boolean, };

export type WallKind = "exterior" | "interior";

export type Wall = { id: WallId, level: LevelId, start: [number, number], end: [number, number], thickness: number, 
/**
 * `None` follows the level height.
 */
height: number | null, kind: WallKind, structural: boolean, 
/**
 * Finish on faces that look into a room (and on wall tops/reveals).
 */
material: string, 
/**
 * Finish on faces that look outside (no room on that side).
 * `None` uses `Settings::default_exterior_material`.
 */
exteriorMaterial: string | null, 
/**
 * Optional colour override (`#rrggbb`) on top of the material.
 */
color: string | null, };

export type OpeningKind = "door" | "window" | "opening" | "garageDoor";

export type Opening = { id: OpeningId, wall: WallId, kind: OpeningKind, 
/**
 * Distance of the opening centre from the wall start, along the wall.
 */
offset: number, width: number, height: number, 
/**
 * Height of the bottom edge above the floor.
 */
sill: number, 
/**
 * Door swing side (mirrors across the wall).
 */
flip: boolean, };

export type RoomKind = "generic" | "livingRoom" | "bedroom" | "bathroom" | "kitchen" | "diningRoom" | "garage" | "laundry" | "office" | "storage" | "balcony";

export type RoomTag = { id: RoomTagId, level: LevelId, anchor: [number, number], name: string, kind: RoomKind, floorMaterial: string | null, };

export type ColumnShape = "rectangular" | "round";

export type Column = { id: ColumnId, level: LevelId, position: [number, number], 
/**
 * Width (x) and depth (y) before rotation; diameter = width for round.
 */
size: [number, number], 
/**
 * Rotation in degrees (clockwise on screen).
 */
rotation: number, shape: ColumnShape, 
/**
 * `None` follows the level height.
 */
height: number | null, structural: boolean, material: string, };

export type StairShape = "straight" | "lShape";

export type TurnSide = "left" | "right";

export type Stair = { id: StairId, level: LevelId, 
/**
 * Centre of the bottom edge of the first step.
 */
position: [number, number], 
/**
 * Walking direction of the first flight in degrees (0 = +x, clockwise on screen).
 */
direction: number, width: number, shape: StairShape, 
/**
 * Horizontal length of the first flight.
 */
run: number, 
/**
 * Horizontal length of the second flight (L-shape only).
 */
secondRun: number, turn: TurnSide, material: string, 
/**
 * Handrails on both sides (and around the landing).
 */
railing: boolean, };

export type RoofShape = "flat" | "shed" | "gable" | "hip" | "pyramid" | "mansard";

export type Roof = { id: RoofId, level: LevelId, center: [number, number], 
/**
 * Length (along the ridge, before rotation) and width of the covered
 * rectangle, measured to the outer face of the walls.
 */
size: [number, number], 
/**
 * Rotation in degrees (clockwise on screen).
 */
rotation: number, shape: RoofShape, 
/**
 * Pitch in degrees.
 */
pitch: number, overhang: number, thickness: number, material: string, 
/**
 * Colour override (`#rrggbb`) of this roof's covering.
 */
color: string | null, 
/**
 * Raise (or lower) the roof relative to the top of the floor's walls.
 */
baseOffset: number, 
/**
 * Wall-face outline (L, T, U or free-form) in the roof's local frame
 * (relative to `center`, before rotation). `None` = the `size` rectangle.
 */
outline: Array<[number, number]> | null, 
/**
 * Refit to the floor's walls whenever they change (roofs made with
 * Auto roof). Moving or resizing the roof by hand turns this off.
 */
followWalls: boolean, };

export type BalconyKind = "balcony" | "terrace";

export type Balcony = { id: BalconyId, level: LevelId, kind: BalconyKind, center: [number, number], size: [number, number], rotation: number, thickness: number, material: string, 
/**
 * Railings on edges that are not against a wall.
 */
railing: boolean, railingHeight: number, };

export type FacadeStyle = "modernMinimalist" | "tropicalModern" | "scandinavian" | "industrial" | "contemporary" | "classic" | "mediterranean" | "traditionalIndonesian" | "japaneseMinimalist";

export type AnnotationKind = { "type": "text", position: [number, number], text: string, size: number, } | { "type": "dimension", start: [number, number], end: [number, number], offset: number, };

export type Annotation = { id: AnnotationId, level: LevelId, } & ({ "type": "text", position: [number, number], text: string, size: number, } | { "type": "dimension", start: [number, number], end: [number, number], offset: number, });

export type MaterialCategory = "concrete" | "brick" | "stone" | "ceramic" | "wood" | "glass" | "metal" | "paint" | "marble" | "granite" | "roofTile" | "fabric" | "grass" | "soil" | "water" | "imported";

export type Material = { id: string, name: string, category: MaterialCategory, 
/**
 * Base colour `#rrggbb`.
 */
color: string, roughness: number, metalness: number, opacity: number, 
/**
 * Texture reference: `procedural:<pattern>` for built-in generated
 * textures, or a path inside the project package (Phase 7).
 */
texture: string | null, 
/**
 * Size in metres of one texture tile.
 */
textureScale: number, 
/**
 * Texture rotation in degrees.
 */
textureRotation: number, 
/**
 * Texture shift in metres along its own axes.
 */
textureOffset: [number, number], 
/**
 * Render both faces (imported models often have single-sided faces).
 */
doubleSided: boolean, };

export type FurnitureKind = "sofa" | "armchair" | "coffeeTable" | "tvCabinet" | "television" | "bookshelf" | "rug" | "plant" | "floorLamp" | "singleBed" | "doubleBed" | "wardrobe" | "nightstand" | "dressingTable" | "desk" | "chair" | "tableLamp" | "kitchenCabinet" | "wallCabinet" | "kitchenIsland" | "kitchenSink" | "refrigerator" | "stove" | "oven" | "diningTable" | "toilet" | "shower" | "bathtub" | "washbasin" | "mirror" | "bathroomCabinet" | "ceilingLamp" | "pendantLamp" | "wallLamp" | "downlight" | "panelLight" | "ceilingFan" | "airConditioner" | "wallArt" | "facadePanel" | "verticalSlats" | "horizontalSlats" | "cornice" | "windowSurround" | "shutters" | "classicColumn" | "planterBox" | "vase" | "outdoorTable" | "outdoorChair" | "sunLounger" | "umbrella" | "gardenLight" | "tree" | "imported";

export type FurnitureCategory = "living" | "bedroom" | "kitchen" | "bathroom" | "lighting" | "decor" | "outdoor" | "facade";

export type Mount = "floor" | "wall" | "ceiling";

export type FurnitureLight = { on: boolean, 
/**
 * `#rrggbb`.
 */
color: string, 
/**
 * Luminous intensity in candela.
 */
intensity: number, 
/**
 * Distance in metres where the light fades out.
 */
range: number, 
/**
 * Spotlights: full cone angle in degrees (`None` uses the catalog's).
 */
beam: number | null, };

export type Furniture = { id: FurnitureId, level: LevelId, kind: FurnitureKind, name: string, 
/**
 * Centre of the footprint.
 */
position: [number, number], 
/**
 * Degrees, clockwise on screen. 0 = front facing +y (down the screen).
 */
rotation: number, 
/**
 * Width, depth, height.
 */
size: [number, number, number], 
/**
 * Floor and wall items: bottom above the floor. Ceiling items: gap
 * between the item's top and the ceiling.
 */
elevation: number, material: string, accentMaterial: string, 
/**
 * Colour override (`#rrggbb`) of the main material.
 */
color: string | null, light: FurnitureLight | null, 
/**
 * Imported model shown instead of a catalog item (kind `imported`).
 */
asset: string | null, };

export type FenceStyle = "picket" | "slats" | "panel" | "rail" | "masonry";

export type Fence = { id: FenceId, level: LevelId, points: Array<[number, number]>, height: number, style: FenceStyle, 
/**
 * Largest distance between posts.
 */
postSpacing: number, material: string, };

export type StructureKind = "canopy" | "pergola";

export type Structure = { id: StructureId, level: LevelId, kind: StructureKind, center: [number, number], 
/**
 * Width (along the wall) and depth (away from it, towards local +y).
 */
size: [number, number], rotation: number, 
/**
 * Canopy: underside at the wall. Pergola: top of the rafters.
 */
height: number, thickness: number, 
/**
 * Canopy slope in degrees.
 */
pitch: number, 
/**
 * Canopy: posts under the front edge.
 */
posts: boolean, 
/**
 * Pergola rafter spacing.
 */
spacing: number, 
/**
 * Posts, beams and brackets.
 */
material: string, 
/**
 * Canopy covering.
 */
coverMaterial: string, };

export type ProjectAsset = { id: string, name: string, 
/**
 * Original format (`dae`, `glb`, …).
 */
format: string, fileName: string, 
/**
 * SHA-256 of the original file.
 */
sha256: string, 
/**
 * Size of the stored model in metres (width, depth, height).
 */
nativeSize: [number, number, number], 
/**
 * Licence label and notes, author and source, copied from the library
 * so the project documents where its models came from.
 */
license: string, licenseNote: string | null, author: string | null, sourceUrl: string | null, triangles: number, 
/**
 * Material ids, in model material order.
 */
materials: Array<string>, };

export type RenderPreset = "draft" | "standard" | "high" | "presentation";

export type RenderSettings = { preset: RenderPreset, 
/**
 * Date (1-12, 1-31); the year does not matter for the sun.
 */
month: number, day: number, 
/**
 * Clock time at the site in hours (0 to 24).
 */
time: number, 
/**
 * Site latitude (degrees, north positive) and longitude (east positive).
 */
latitude: number, longitude: number, 
/**
 * Site time zone in hours from UTC (Jakarta +7).
 */
utcOffset: number, 
/**
 * Direction of north on the plan, degrees clockwise from "up".
 */
north: number, 
/**
 * Exposure multiplier (1 = neutral).
 */
exposure: number, };

export type SavedView = { id: ViewId, name: string, position: [number, number, number], target: [number, number, number], 
/**
 * Vertical field of view in degrees.
 */
fov: number, 
/**
 * Clock time for this view (`None` keeps the project's time).
 */
time: number | null, };

export type LightDefaults = { 
/**
 * `#rrggbb`.
 */
color: string, 
/**
 * Luminous intensity in candela.
 */
intensity: number, 
/**
 * Distance in metres where the light fades out.
 */
range: number, 
/**
 * Whether the lamp starts switched on.
 */
on: boolean, 
/**
 * Spotlights: default full cone angle in degrees.
 */
beam: number | null, };

export type CatalogItem = { kind: FurnitureKind, name: string, category: FurnitureCategory, size: [number, number, number], mount: Mount, elevation: number, material: string, accent: string, collides: boolean, 
/**
 * Depth always equals width (one diameter).
 */
round: boolean, tags: string, light: LightDefaults | null, 
/**
 * Shown in the furniture library (false for the imported-model kind).
 */
listed: boolean, 
/**
 * Plan symbol at the default size, local frame (closed polygons).
 */
symbol: Array<Array<[number, number]>>, };

export type Command = { "type": "addWalls", level: LevelId, points: Array<[number, number]>, closed: boolean, kind: WallKind, thickness: number | null, } | { "type": "updateWall", id: WallId, patch: WallPatch, } | { "type": "setWallLength", id: WallId, length: number, anchor: WallAnchor, } | { "type": "moveNode", level: LevelId, from: [number, number], to: [number, number], } | { "type": "moveWalls", ids: Array<WallId>, delta: [number, number], } | { "type": "deleteElements", walls?: Array<WallId>, openings?: Array<OpeningId>, roomTags?: Array<RoomTagId>, columns?: Array<ColumnId>, annotations?: Array<AnnotationId>, stairs?: Array<StairId>, roofs?: Array<RoofId>, balconies?: Array<BalconyId>, furniture?: Array<FurnitureId>, fences?: Array<FenceId>, structures?: Array<StructureId>, } | { "type": "duplicateElements", elements: ElementSet, offset: [number, number], } | { "type": "addFurniture", level: LevelId, kind: FurnitureKind, position: [number, number], rotation: number, } | { "type": "updateFurniture", id: FurnitureId, patch: FurniturePatch, } | { "type": "placeAsset", asset: ProjectAsset, materials: Array<Material>, level: LevelId, position: [number, number], rotation: number, size: [number, number, number], elevation: number, } | { "type": "purgeUnusedAssets" } | { "type": "addFence", level: LevelId, points: Array<[number, number]>, style: FenceStyle, } | { "type": "updateFence", id: FenceId, patch: FencePatch, } | { "type": "addStructure", level: LevelId, kind: StructureKind, center: [number, number], size: [number, number], rotation: number, } | { "type": "updateStructure", id: StructureId, patch: StructurePatch, } | { "type": "addRoof", level: LevelId, center: [number, number], size: [number, number], rotation: number, shape: RoofShape, } | { "type": "addRoofOutline", level: LevelId, points: Array<[number, number]>, shape: RoofShape, } | { "type": "moveElements", elements: ElementSet, delta: [number, number], } | { "type": "autoRoof", level: LevelId, shape: RoofShape, } | { "type": "updateRoof", id: RoofId, patch: RoofPatch, } | { "type": "addBalcony", level: LevelId, kind: BalconyKind, center: [number, number], size: [number, number], rotation: number, } | { "type": "updateBalcony", id: BalconyId, patch: BalconyPatch, } | { "type": "applyFacadeStyle", style: FacadeStyle, roofs: boolean, } | { "type": "addStair", level: LevelId, position: [number, number], direction: number, run: number, width: number | null, } | { "type": "updateStair", id: StairId, patch: StairPatch, } | { "type": "transferToLevel", elements: ElementSet, target: LevelId, copy: boolean, } | { "type": "addColumn", level: LevelId, position: [number, number], size: [number, number] | null, shape: ColumnShape, } | { "type": "updateColumn", id: ColumnId, patch: ColumnPatch, } | { "type": "addAnnotation", level: LevelId, kind: AnnotationKind, } | { "type": "updateAnnotation", id: AnnotationId, kind: AnnotationKind, } | { "type": "addOpening", wall: WallId, kind: OpeningKind, offset: number, width: number | null, height: number | null, sill: number | null, } | { "type": "updateOpening", id: OpeningId, patch: OpeningPatch, } | { "type": "addLevel", name: string | null, copyFrom: LevelId | null, } | { "type": "updateLevel", id: LevelId, patch: LevelPatch, } | { "type": "deleteLevel", id: LevelId, } | { "type": "setRoomTag", id: RoomTagId | null, level: LevelId, anchor: [number, number], name: string, kind: RoomKind, floorMaterial: string | null, } | { "type": "updateMeta", name: string | null, description: string | null, } | { "type": "updateSettings", patch: SettingsPatch, } | { "type": "upsertMaterial", material: Material, } | { "type": "addImageMaterial", asset: ProjectAsset, material: Material, } | { "type": "deleteMaterial", id: string, } | { "type": "updateRender", patch: RenderPatch, } | { "type": "addView", name: string, position: [number, number, number], target: [number, number, number], fov: number, time: number | null, } | { "type": "updateView", id: ViewId, patch: ViewPatch, } | { "type": "deleteView", id: ViewId, };

export type WallPatch = { start?: [number, number], end?: [number, number], thickness?: number, height?: number, 
/**
 * `true` resets height to follow the level.
 */
followLevelHeight?: boolean, kind?: WallKind, structural?: boolean, material?: string, 
/**
 * Empty string resets to the project default exterior finish.
 */
exteriorMaterial?: string, 
/**
 * Empty string clears the override.
 */
color?: string, };

export type OpeningPatch = { kind?: OpeningKind, offset?: number, width?: number, height?: number, sill?: number, flip?: boolean, };

export type LevelPatch = { name?: string, elevation?: number, height?: number, slabThickness?: number, visible?: boolean, };

export type SettingsPatch = { displayUnit?: LengthUnit, defaultLevelHeight?: number, exteriorWallThickness?: number, interiorWallThickness?: number, slabThickness?: number, gridSize?: number, defaultExteriorMaterial?: string, windowFrameMaterial?: string, doorMaterial?: string, };

export type ColumnPatch = { position?: [number, number], size?: [number, number], rotation?: number, shape?: ColumnShape, height?: number, followLevelHeight?: boolean, structural?: boolean, material?: string, };

export type StairPatch = { position?: [number, number], direction?: number, width?: number, shape?: StairShape, run?: number, secondRun?: number, turn?: TurnSide, material?: string, railing?: boolean, };

export type RoofPatch = { center?: [number, number], size?: [number, number], rotation?: number, shape?: RoofShape, pitch?: number, overhang?: number, thickness?: number, material?: string, 
/**
 * Empty string clears the override.
 */
color?: string, baseOffset?: number, 
/**
 * Turn the roof's frame 90° while covering the same area (turns a
 * gable ridge or a shed's slope direction).
 */
turnRidge?: boolean, 
/**
 * Follow the floor's walls (refits at once when switched on).
 */
followWalls?: boolean, };

export type BalconyPatch = { kind?: BalconyKind, center?: [number, number], size?: [number, number], rotation?: number, thickness?: number, material?: string, railing?: boolean, railingHeight?: number, };

export type FurniturePatch = { name?: string, position?: [number, number], rotation?: number, size?: [number, number, number], elevation?: number, material?: string, accentMaterial?: string, 
/**
 * Empty string clears the override.
 */
color?: string, lightOn?: boolean, lightColor?: string, lightIntensity?: number, lightRange?: number, 
/**
 * Spotlights: full cone angle in degrees.
 */
lightBeam?: number, };

export type FencePatch = { points?: Array<[number, number]>, height?: number, style?: FenceStyle, postSpacing?: number, material?: string, };

export type StructurePatch = { center?: [number, number], size?: [number, number], rotation?: number, height?: number, thickness?: number, pitch?: number, posts?: boolean, spacing?: number, material?: string, coverMaterial?: string, };

export type ElementSet = { walls?: Array<WallId>, columns?: Array<ColumnId>, stairs?: Array<StairId>, annotations?: Array<AnnotationId>, roofs?: Array<RoofId>, balconies?: Array<BalconyId>, furniture?: Array<FurnitureId>, fences?: Array<FenceId>, structures?: Array<StructureId>, };

export type RenderPatch = { preset?: RenderPreset, month?: number, day?: number, time?: number, latitude?: number, longitude?: number, utcOffset?: number, north?: number, exposure?: number, };

export type ViewPatch = { name?: string, position?: [number, number, number], target?: [number, number, number], fov?: number, 
/**
 * `Some(None)` returns the view to the project's time.
 */
time?: number | null, };

export type WallAnchor = "start" | "end" | "center";

export type Snapshot = { revision: number, document: Document, rooms: Array<Room>, stairs: Array<StairInfo>, roofs: Array<RoofInfo>, 
/**
 * Plan symbols of furniture, fences, canopies and pergolas.
 */
items: Array<PlanItem>, 
/**
 * Lamps that are switched on.
 */
lights: Array<LightInfo>, 
/**
 * Imported models whose data is missing (items show as outlines).
 */
missingAssets: Array<string>, 
/**
 * Sun for the project's date, time and site.
 */
sun: SunInfo, 
/**
 * Sun of each saved view that has its own time, by view id.
 */
viewSuns: Record<string, SunInfo>, canUndo: boolean, canRedo: boolean, undoLabel: string | null, redoLabel: string | null, dirty: boolean, filePath: string | null, };

export type Update = { snapshot: Snapshot, scene: ScenePatch, };

export type Room = { 
/**
 * Stable key for selection: tag id when tagged, otherwise geometric.
 */
key: string, level: LevelId, tag: RoomTagId | null, name: string, kind: RoomKind, floorMaterial: string, walls: Array<WallId>, 
/**
 * Centreline boundary, counter-clockwise (math orientation), simplified.
 */
boundary: Array<[number, number]>, 
/**
 * Net floor polygon bounded by the inner wall faces.
 */
inner: Array<[number, number]>, grossArea: number, netArea: number, 
/**
 * Perimeter of the net polygon.
 */
perimeter: number, 
/**
 * Axis-aligned extents of the net polygon (length along x, width along y).
 */
size: [number, number], 
/**
 * A point inside the room (label anchor).
 */
interiorPoint: [number, number], 
/**
 * Sources (wall indices) bounding this room, deduplicated.
 */
sources: Array<number>, 
/**
 * Free-standing wall loops inside the room (centreline outlines).
 */
holes: Array<Array<[number, number]>>, 
/**
 * The same islands measured to the outer face of their walls.
 */
innerHoles: Array<Array<[number, number]>>, };

export type DetectedRoom = { 
/**
 * Centreline boundary, counter-clockwise (math orientation), simplified.
 */
boundary: Array<[number, number]>, 
/**
 * Net floor polygon bounded by the inner wall faces.
 */
inner: Array<[number, number]>, grossArea: number, netArea: number, 
/**
 * Perimeter of the net polygon.
 */
perimeter: number, 
/**
 * Axis-aligned extents of the net polygon (length along x, width along y).
 */
size: [number, number], 
/**
 * A point inside the room (label anchor).
 */
interiorPoint: [number, number], 
/**
 * Sources (wall indices) bounding this room, deduplicated.
 */
sources: Array<number>, 
/**
 * Free-standing wall loops inside the room (centreline outlines).
 */
holes: Array<Array<[number, number]>>, 
/**
 * The same islands measured to the outer face of their walls.
 */
innerHoles: Array<Array<[number, number]>>, };

export type StairInfo = { id: StairId, level: LevelId, 
/**
 * Floor the stair arrives at (None on the top floor).
 */
topLevel: LevelId | null, rise: number, risers: number, riserHeight: number, 
/**
 * Tread depth of the first flight (and second, for L-shapes).
 */
treadDepth: number, secondTreadDepth: number | null, steps: Array<Step>, 
/**
 * Plan outline of the whole stair (used for the stairwell opening).
 */
outline: Array<[number, number]>, 
/**
 * Arrow from the first step towards the top, for plan symbols.
 */
path: Array<[number, number]>, warnings: Array<string>, 
/**
 * Railing bars (handrails and posts) as 3D segments; heights are
 * relative to the stair's floor level.
 */
rails: Array<[[number, number, number], [number, number, number]]>, };

export type Step = { poly: Array<[number, number]>, 
/**
 * Top of this step above the stair's floor level.
 */
top: number, };

export type RoofInfo = { id: RoofId, level: LevelId, 
/**
 * Outer wall-face outline the roof is built on.
 */
walls: Array<[number, number]>, 
/**
 * Eave outline (walls + overhang).
 */
eave: Array<[number, number]>, 
/**
 * Ridge, hip, valley and slope-break lines.
 */
lines: Array<[[number, number], [number, number]]>, 
/**
 * Up-slope arrow of a shed roof.
 */
arrow: [[number, number], [number, number]] | null, 
/**
 * Height of the highest point above the floor's wall top.
 */
ridgeHeight: number, };

export type PlanItemKind = "furniture" | "fence" | "canopy" | "pergola";

export type PlanItem = { id: string, level: LevelId, kind: PlanItemKind, 
/**
 * Footprint used for selection (empty for fences: pick their line).
 */
outline: Array<[number, number]>, 
/**
 * Closed outlines of the visible parts.
 */
shapes: Array<Array<[number, number]>>, 
/**
 * Open lines (fence line, duvet fold, slope arrow, …).
 */
lines: Array<Array<[number, number]>>, 
/**
 * Hangs from the ceiling or high on a wall: drawn dashed.
 */
overhead: boolean, 
/**
 * What this item runs into: other item ids, or `"wall"` / `"column"`.
 */
clashes: Array<string>, };

export type LightInfo = { id: string, level: LevelId, position: [number, number, number], color: string, intensity: number, range: number, kind: LightKind, 
/**
 * Spotlights: full cone angle in degrees (they point straight down).
 */
beam: number, };

export type LightKind = "point" | "spot" | "panel";

export type SunInfo = { 
/**
 * Degrees clockwise from north.
 */
azimuth: number, 
/**
 * Degrees above the horizon (negative at night).
 */
elevation: number, 
/**
 * Unit vector from the model towards the sun (3D, Y up).
 */
direction: [number, number, number], 
/**
 * 0 at night, 1 in full daylight, smooth through twilight.
 */
daylight: number, 
/**
 * Sunlight colour `#rrggbb` (warmer near the horizon).
 */
color: string, 
/**
 * Sun direction drawn on the plan: unit vector in plan coordinates.
 */
planDirection: [number, number], };

export type ElementKind = "wall" | "floor" | "slab" | "ceiling" | "frame" | "glass" | "doorLeaf" | "column" | "stair" | "railing" | "roof" | "balcony" | "furniture" | "lampGlow" | "fence" | "structure";

export type SceneElement = { 
/**
 * Unique key, e.g. `wall:<id>:left` or `opening:<id>:glass`.
 */
key: string, kind: ElementKind, 
/**
 * Id of the model entity this mesh represents (for picking).
 */
entity: string, level: LevelId, material: string, color: string | null, mesh: Mesh, };

export type ScenePatch = { 
/**
 * When true the client must drop everything it has before applying.
 */
full: boolean, upserts: Array<SceneElement>, removed: Array<string>, };

export type Mesh = { positions: Float32Array, normals: Float32Array, uvs: Float32Array, indices: Uint32Array, };

export type RecoveryInfo = { originalPath: string | null, projectName: string, savedUnix: number, };

export type RecentEntry = { path: string, name: string, openedUnix: number, };

export type Units = "auto" | "metres" | "centimetres" | "millimetres" | "inches" | "feet";

export type ImportInfo = { 
/**
 * Format of the model that was read (`dae`, `glb`, `fbx`, …).
 */
format: string, 
/**
 * `zip` / `kmz` when the model came in an archive.
 */
container: string | null, 
/**
 * Converter used (`Blender`, `Assimp`).
 */
convertedWith: string | null, 
/**
 * File name of the model (inside the archive if any).
 */
modelFile: string, 
/**
 * Units applied, and whether the file stated them.
 */
units: Units, unitsFromFile: boolean, 
/**
 * Exact scale when the file states a unit not in [`Units`].
 */
unitMetres: number, author: string | null, authoringTool: string | null, 
/**
 * Copyright or licence text found in the file or archive.
 */
licenseText: string | null, warnings: Array<string>, };

export type ConverterInfo = { name: string, path: string | null, formats: Array<string>, website: string, };

export type License = "unknown" | "ownWork" | "warehouse3d" | "cc0" | "ccBy" | "ccBySa" | "royaltyFree" | "other";

export type AssetEntry = { id: string, name: string, category: string, tags: Array<string>, favorite: boolean, 
/**
 * User folder (`None` = top level).
 */
folder: string | null, license: License, 
/**
 * Licence text found in the file, or the user's notes.
 */
licenseNote: string | null, author: string | null, 
/**
 * Where the model was downloaded from.
 */
sourceUrl: string | null, 
/**
 * Original file name and size in bytes.
 */
fileName: string, fileSize: number, 
/**
 * SHA-256 of the original file (duplicate detection).
 */
sha256: string, addedUnix: number, lastUsedUnix: number | null, 
/**
 * Size used when placing: width, depth, height in metres.
 */
size: [number, number, number], 
/**
 * Size of the stored model (as imported).
 */
nativeSize: [number, number, number], triangles: number, materials: number, textures: number, import: ImportInfo, 
/**
 * Top-view outlines at `native_size` (width along x, depth along y).
 */
symbol: Array<Array<[number, number]>>, };

export type ImportMeta = { name?: string, category?: string, folder?: string, license?: License, sourceUrl?: string, author?: string, units?: Units, };

export type AssetPatch = { name?: string, category?: string, tags?: Array<string>, favorite?: boolean, folder?: string, license?: License, licenseNote?: string, author?: string, sourceUrl?: string, size?: [number, number, number], 
/**
 * Reinterpret the file's units (rescales `size`).
 */
units?: Units, };

export type ImportOutcome = { entry: AssetEntry, 
/**
 * The same file was already in the library; nothing was added.
 */
duplicate: boolean, };

export type PlanOptions = { furniture: boolean, roomNames: boolean, roomAreas: boolean, 
/**
 * Wall lengths and overall dimensions.
 */
dimensions: boolean, 
/**
 * Texts and dimensions drawn by the user.
 */
annotations: boolean, 
/**
 * Roof outlines (dashed) on the floor they sit on.
 */
roofs: boolean, 
/**
 * Fences, canopies and pergolas.
 */
site: boolean, 
/**
 * Room colours and coloured symbols (off: black and white).
 */
colour: boolean, };

export type Paper = "a4" | "a3" | "a2" | "a1" | "letter" | "tabloid";

export type SheetOptions = { paper: Paper, landscape: boolean, 
/**
 * Scale denominator (100 = 1:100); 0 picks the largest standard scale
 * that fits.
 */
scale: number, 
/**
 * Border and title block.
 */
titleBlock: boolean, };

export type DrawingFormat = "pdf" | "svg" | "dxf";

export type PlanExportOptions = { levels: Array<LevelId>, format: DrawingFormat, plan: PlanOptions, sheet: SheetOptions, };

export type ModelFormat = "glb" | "gltf" | "obj" | "stl";

export type ModelOptions = { format: ModelFormat, 
/**
 * Floors to include (`null`: every visible floor).
 */
levels: string[] | null, furniture: boolean, ceilings: boolean, roofs: boolean, 
/**
 * STL only: scale denominator (1 = full size, 100 = 1:100).
 */
stlScale: number, };

export type ReportTable = "rooms" | "quantities" | "materials" | "levels";

export type Report = { project: string, description: string, unit: LengthUnit, levels: Array<LevelRow>, rooms: Array<RoomRow>, quantities: Array<QuantityRow>, materials: Array<MaterialRow>, totals: Totals, };

export type LevelRow = { name: string, elevation: number, height: number, rooms: number, netArea: number, 
/**
 * Area inside the wall centrelines of the floor's rooms.
 */
grossArea: number, exteriorWalls: number, interiorWalls: number, };

export type RoomRow = { level: string, name: string, kind: RoomKind, netArea: number, grossArea: number, perimeter: number, 
/**
 * Extents of the room along x and y.
 */
length: number, width: number, height: number, 
/**
 * Floor finish name.
 */
floor: string, };

export type QuantityRow = { group: string, item: string, quantity: number, 
/**
 * "m", "m²", "m³" or "pcs".
 */
unit: string, note: string, };

export type MaterialRow = { material: string, category: MaterialCategory, 
/**
 * Where the material is used ("Wall finish, inside", "Floor", …).
 */
usedFor: string, area: number, };

export type Totals = { levels: number, rooms: number, netArea: number, grossArea: number, doors: number, windows: number, furniture: number, };

export type ElevationFrame = { 
/**
 * "front", "back", "left" or "right".
 */
side: string, u0: number, u1: number, v0: number, v1: number, };

export type PresentationOptions = { sheet: SheetOptions, plan: PlanOptions, plans: boolean, elevations: boolean, views: boolean, schedule: boolean, };

export type AgentEvent = { "type": "thinking" } | { "type": "textStart", note: boolean, } | { "type": "text", delta: string, } | { "type": "restart" } | { "type": "toolStart", id: string, name: string, } | { "type": "toolProgress", id: string, count: number, } | { "type": "toolEnd", id: string, ok: boolean, title: string, } | { "type": "picture", id: number, request: PictureRequest, } | { "type": "usage", input: number, cached: number, output: number, };

export type End = "done" | "stopped" | "paused";

export type ModelChoice = { id: string, label: string, note: string, };

export type PictureView = "plan" | "front" | "back" | "left" | "right" | "aerial" | "cutaway" | "interior";

export type PictureRequest = { view: PictureView, level: LevelId, from: [number, number] | null, to: [number, number] | null, };

