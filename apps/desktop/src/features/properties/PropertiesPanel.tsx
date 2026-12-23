import { useMemo } from 'react';
import { useEditor } from '../../stores/editor';
import { useProject } from '../../stores/project';
import { useCurrentLevel } from '../../stores/selectors';
import { useEffect, useState } from 'react';
import { PATTERNS, PATTERN_LABELS, parsePattern } from '../../lib/textures';
import { LengthField, NumberField, ReadOnly, Row, Section, SelectField, TextField, Toggle } from '../../components/fields';
import { formatArea, formatLength } from '../../lib/units';
import { FACADE_STYLES, ROOF_SHAPES, ROOM_KINDS, type Balcony, type BalconyPatch, type FacadeStyle, type Roof, type RoofPatch, type RoofShape, type Document, type LengthUnit, type Annotation, type AnnotationKind, type Column, type ColumnPatch, type ElementSet, type Material, type Stair, type StairInfo, type StairPatch, type Opening, type OpeningPatch, type Room, type Wall, type Furniture, type FurniturePatch, type Fence, type FencePatch, type Structure, type StructurePatch, FENCE_STYLES } from '../../types/model';
import { catalogItem } from '../../lib/furniture';
import { useLibrary } from '../../stores/library';
import { AssetDetails, SizeFields } from '../assets/AssetDetails';
import { openExternal } from '../assets/AssetLibrary';
import { deleteSelection, duplicateSelection, hideSelection, isolateSelection } from '../project/selection';
import { COLL, allSelected, elementSet } from '../../lib/multiselect';
import { MaterialSwatch, MATERIAL_CATEGORIES } from '../materials/MaterialLibrary';

export function PropertiesPanel() {
  const snapshot = useProject((s) => s.snapshot);
  const selection = useEditor((s) => s.selection);
  const extra = useEditor((s) => s.extra);
  const libraryAsset = useLibrary((s) => (selection?.type === 'libraryAsset' ? s.entries.find((e) => e.id === selection.id) : undefined));
  if (!snapshot) return null;
  const doc = snapshot.document;
  const unit = doc.settings.displayUnit;
  let body: React.ReactNode = <LevelAndProject doc={doc} unit={unit} />;
  if (extra.length) body = <MultiProps doc={doc} unit={unit} />;
  else if (selection?.type === 'wall' && doc.walls[selection.id]) body = <WallProps wall={doc.walls[selection.id]} doc={doc} unit={unit} />;
  else if (selection?.type === 'opening' && doc.openings[selection.id]) body = <OpeningProps o={doc.openings[selection.id]} doc={doc} unit={unit} />;
  else if (selection?.type === 'room') {
    const room = snapshot.rooms.find((r) => r.key === selection.key);
    if (room) body = <RoomProps room={room} doc={doc} unit={unit} />;
  } else if (selection?.type === 'column' && doc.columns[selection.id]) body = <ColumnProps c={doc.columns[selection.id]} doc={doc} unit={unit} />;
  else if (selection?.type === 'stair' && doc.stairs[selection.id]) {
    const info = snapshot.stairs.find((s) => s.id === selection.id);
    if (info) body = <StairProps s={doc.stairs[selection.id]} info={info} doc={doc} unit={unit} />;
  } else if (selection?.type === 'material' && doc.materials[selection.id]) body = <MaterialProps m={doc.materials[selection.id]} doc={doc} unit={unit} />;
  else if (selection?.type === 'annotation' && doc.annotations[selection.id]) body = <AnnotationProps a={doc.annotations[selection.id]} doc={doc} unit={unit} />;
  else if (selection?.type === 'roof' && doc.roofs[selection.id]) body = <RoofProps r={doc.roofs[selection.id]} doc={doc} unit={unit} />;
  else if (selection?.type === 'balcony' && doc.balconies[selection.id]) body = <BalconyProps b={doc.balconies[selection.id]} doc={doc} unit={unit} />;
  else if (selection?.type === 'furniture' && doc.furniture[selection.id]) body = <FurnitureProps f={doc.furniture[selection.id]} doc={doc} unit={unit} />;
  else if (selection?.type === 'fence' && doc.fences[selection.id]) body = <FenceProps f={doc.fences[selection.id]} doc={doc} unit={unit} />;
  else if (selection?.type === 'structure' && doc.structures[selection.id]) body = <StructureProps s={doc.structures[selection.id]} doc={doc} unit={unit} />;
  else if (libraryAsset) body = <AssetDetails entry={libraryAsset} unit={unit} />;
  return <div className="flex h-full flex-col overflow-y-auto" data-testid="properties">{body}</div>;
}

function DeleteButton({ label, onClick }: { label: string; onClick: () => void }) {
  return (
    <div className="px-4 pb-4">
      <button className="btn btn-danger w-full" onClick={onClick}>{label}</button>
    </div>
  );
}

const OPENING_LABEL = { door: 'Door', window: 'Window', garageDoor: 'Garage door', opening: 'Opening' } as const;

const WALL_CATS = ['paint', 'concrete', 'brick', 'stone', 'wood', 'ceramic', 'marble', 'granite', 'metal'];

function materialOptions(doc: Document, categories?: string[]) {
  return Object.values(doc.materials)
    .filter((m) => m.category !== 'imported' && (!categories || categories.includes(m.category)))
    .map((m) => ({ value: m.id, label: m.name }));
}

function WallProps({ wall, doc, unit }: { wall: Wall; doc: Document; unit: LengthUnit }) {
  const run = useProject((s) => s.run);
  const select = useEditor((s) => s.select);
  const level = doc.levels.find((l) => l.id === wall.level)!;
  const length = Math.hypot(wall.end[0] - wall.start[0], wall.end[1] - wall.start[1]);
  const openings = Object.values(doc.openings).filter((o) => o.wall === wall.id);
  return (
    <>
      <Section title="Wall">
        <LengthField label="Length" value={length} unit={unit} hint="Keeps the start point; connected walls follow."
          onCommit={(v) => run({ type: 'setWallLength', id: wall.id, length: v, anchor: 'start' })} />
        <LengthField label="Thickness" value={wall.thickness} unit={unit} onCommit={(v) => run({ type: 'updateWall', id: wall.id, patch: { thickness: v } })} />
        <LengthField label="Height" value={wall.height ?? level.height} unit={unit} onCommit={(v) => run({ type: 'updateWall', id: wall.id, patch: { height: v } })} />
        <Toggle label="Follow floor height" value={wall.height === null}
          onChange={(v) => run({ type: 'updateWall', id: wall.id, patch: v ? { followLevelHeight: true } : { height: level.height } })} />
        <SelectField label="Type" value={wall.kind} options={[{ value: 'exterior', label: 'Exterior' }, { value: 'interior', label: 'Interior' }]}
          onChange={(v) => run({ type: 'updateWall', id: wall.id, patch: { kind: v } })} />
        <Toggle label="Structural" value={wall.structural} onChange={(v) => run({ type: 'updateWall', id: wall.id, patch: { structural: v } })} />
      </Section>
      <Section title="Finish">
        <SelectField label="Inside finish" value={wall.material} options={materialOptions(doc, WALL_CATS)}
          onChange={(v) => run({ type: 'updateWall', id: wall.id, patch: { material: v } })} />
        <SelectField label="Outside finish" value={wall.exteriorMaterial ?? ''}
          options={[{ value: '', label: `Project default (${doc.materials[doc.settings.defaultExteriorMaterial]?.name ?? '—'})` }, ...materialOptions(doc, WALL_CATS)]}
          onChange={(v) => run({ type: 'updateWall', id: wall.id, patch: { exteriorMaterial: v } })} />
        <p className="pb-1 text-[11px] text-[var(--muted)]">Faces next to a room use the inside finish; faces to the outdoors use the outside finish.</p>
        <label className="prop-row">
          <span className="prop-label">Colour</span>
          <div className="flex items-center gap-2">
            <input type="color" className="color" value={wall.color ?? doc.materials[wall.material]?.color ?? '#ffffff'}
              onChange={(e) => run({ type: 'updateWall', id: wall.id, patch: { color: e.target.value } })} />
            {wall.color && <button className="link" onClick={() => run({ type: 'updateWall', id: wall.id, patch: { color: '' } })}>Reset</button>}
          </div>
        </label>
      </Section>
      <Section title="Position" advanced>
        <ReadOnly label="Start" value={`${formatLength(wall.start[0], unit)}, ${formatLength(wall.start[1], unit)}`} />
        <ReadOnly label="End" value={`${formatLength(wall.end[0], unit)}, ${formatLength(wall.end[1], unit)}`} />
        <ReadOnly label="Doors & windows" value={String(openings.length)} />
      </Section>
      <MoveBy unit={unit} onMove={(d) => run({ type: 'moveWalls', ids: [wall.id], delta: d })} />
      <TransferSection doc={doc} from={wall.level} elements={{ walls: [wall.id] }} note="Doors and windows go with the wall." />
      <DeleteButton label="Delete wall" onClick={() => { void run({ type: 'deleteElements', walls: [wall.id] }); select(null); }} />
    </>
  );
}

function OpeningProps({ o, doc, unit }: { o: Opening; doc: Document; unit: LengthUnit }) {
  const run = useProject((s) => s.run);
  const select = useEditor((s) => s.select);
  const wall = doc.walls[o.wall];
  const length = wall ? Math.hypot(wall.end[0] - wall.start[0], wall.end[1] - wall.start[1]) : 0;
  const title = OPENING_LABEL[o.kind];
  const patch = (p: OpeningPatch) => run({ type: 'updateOpening', id: o.id, patch: p });
  return (
    <>
      <Section title={title}>
        <SelectField label="Type" value={o.kind} options={(['door', 'window', 'garageDoor', 'opening'] as const).map((k) => ({ value: k, label: OPENING_LABEL[k] }))}
          onChange={(v) => patch({ kind: v })} />
        <LengthField label="Width" value={o.width} unit={unit} onCommit={(v) => patch({ width: v })} />
        <LengthField label="Height" value={o.height} unit={unit} onCommit={(v) => patch({ height: v })} />
        <LengthField label="Sill height" value={o.sill} unit={unit} hint="Distance from the floor to the bottom edge." onCommit={(v) => patch({ sill: v })} />
        <LengthField label="From wall start" value={o.offset - o.width / 2} unit={unit} hint="Distance from the wall start to the edge of the opening."
          onCommit={(v) => patch({ offset: v + o.width / 2 })} />
        <ReadOnly label="To wall end" value={formatLength(length - o.offset - o.width / 2, unit)} />
        {o.kind === 'door' && <Toggle label="Flip swing" value={o.flip} onChange={(v) => patch({ flip: v })} />}
      </Section>
      <DeleteButton label={`Delete ${title.toLowerCase()}`} onClick={() => { void run({ type: 'deleteElements', openings: [o.id] }); select(null); }} />
    </>
  );
}

function RoomProps({ room, doc, unit }: { room: Room; doc: Document; unit: LengthUnit }) {
  const run = useProject((s) => s.run);
  const select = useEditor((s) => s.select);
  const tag = room.tag ? doc.roomTags[room.tag] : null;
  const setTag = (p: { name?: string; kind?: Room['kind']; floorMaterial?: string | null }) => {
    const kind = p.kind ?? room.kind;
    const kindLabel = ROOM_KINDS.find((k) => k.kind === kind)?.label ?? 'Room';
    // Choosing a template renames untouched rooms to the template name.
    const autoNamed = !tag || ROOM_KINDS.some((k) => k.label === room.name) || /^Room \d+$/.test(room.name);
    const name = p.name ?? (p.kind && autoNamed ? kindLabel : room.name);
    void run({
      type: 'setRoomTag', id: tag?.id ?? null, level: room.level, anchor: tag?.anchor ?? room.interiorPoint,
      name, kind, floorMaterial: p.floorMaterial !== undefined ? p.floorMaterial : tag?.floorMaterial ?? null,
    }).then((ok) => ok && !tag && select(null));
  };
  return (
    <>
      <Section title="Room">
        <TextField label="Name" value={room.name} onCommit={(v) => setTag({ name: v })} />
        <SelectField label="Room type" value={room.kind} options={ROOM_KINDS.map((k) => ({ value: k.kind, label: k.label }))} onChange={(v) => setTag({ kind: v })} />
        <SelectField label="Floor finish" value={room.floorMaterial} options={materialOptions(doc, ['wood', 'ceramic', 'marble', 'granite', 'stone', 'concrete'])}
          onChange={(v) => setTag({ floorMaterial: v })} />
      </Section>
      <Section title="Measurements">
        <ReadOnly label="Floor area" value={formatArea(room.netArea)} />
        <ReadOnly label="Area (to wall centre)" value={formatArea(room.grossArea)} />
        <ReadOnly label="Perimeter" value={formatLength(room.perimeter, unit)} />
        <ReadOnly label="Length (x)" value={formatLength(room.size[0], unit)} />
        <ReadOnly label="Width (y)" value={formatLength(room.size[1], unit)} />
        <ReadOnly label="Floor" value={doc.levels.find((l) => l.id === room.level)?.name ?? ''} />
      </Section>
      <p className="px-4 pb-4 text-xs text-[var(--muted)]">Rooms are detected automatically from enclosing walls. Move or delete walls to change the room shape.</p>
    </>
  );
}

function LevelAndProject({ doc, unit }: { doc: Document; unit: LengthUnit }) {
  const run = useProject((s) => s.run);
  const level = useCurrentLevel();
  const rooms = useProject((s) => s.snapshot?.rooms);
  const stats = useMemo(() => {
    const lr = (rooms ?? []).filter((r) => r.level === level?.id);
    return { count: lr.length, area: lr.reduce((a, r) => a + r.netArea, 0), walls: Object.values(doc.walls).filter((w) => w.level === level?.id).length };
  }, [rooms, level, doc.walls]);
  if (!level) return null;
  const s = doc.settings;
  return (
    <>
      <Section title="Floor">
        <TextField label="Name" value={level.name} onCommit={(v) => run({ type: 'updateLevel', id: level.id, patch: { name: v } })} />
        <LengthField label="Floor height" value={level.height} unit={unit} hint="Floor to ceiling. Floors above move up or down."
          onCommit={(v) => run({ type: 'updateLevel', id: level.id, patch: { height: v } })} />
        <LengthField label="Elevation" value={level.elevation} unit={unit} onCommit={(v) => run({ type: 'updateLevel', id: level.id, patch: { elevation: v } })} />
        <LengthField label="Slab thickness" value={level.slabThickness} unit={unit} onCommit={(v) => run({ type: 'updateLevel', id: level.id, patch: { slabThickness: v } })} />
        <Toggle label="Visible in 3D" value={level.visible} onChange={(v) => run({ type: 'updateLevel', id: level.id, patch: { visible: v } })} />
        <ReadOnly label="Rooms" value={String(stats.count)} />
        <ReadOnly label="Total floor area" value={formatArea(stats.area)} />
        <ReadOnly label="Walls" value={String(stats.walls)} />
      </Section>
      <TransferSection doc={doc} from={level.id} title="Copy whole floor plan" copyOnly
        elements={{
          walls: Object.values(doc.walls).filter((w) => w.level === level.id).map((w) => w.id),
          columns: Object.values(doc.columns).filter((c) => c.level === level.id).map((c) => c.id),
          balconies: Object.values(doc.balconies).filter((b) => b.level === level.id).map((b) => b.id),
          furniture: Object.values(doc.furniture).filter((f) => f.level === level.id).map((f) => f.id),
        }}
        note="Copies all walls, doors, windows, columns, balconies and furniture onto another floor." />
      <AutoRoofSection levelId={level.id} levelName={level.name} />
      <FacadeStyleSection doc={doc} />
      <Section title="Project">
        <TextField label="Name" value={doc.meta.name} onCommit={(v) => run({ type: 'updateMeta', name: v, description: null })} />
        <SelectField label="Units" value={s.displayUnit}
          options={[{ value: 'meters', label: 'Metres' }, { value: 'centimeters', label: 'Centimetres' }, { value: 'millimeters', label: 'Millimetres' }]}
          onChange={(v) => run({ type: 'updateSettings', patch: { displayUnit: v } })} />
        <LengthField label="Exterior walls" value={s.exteriorWallThickness} unit={unit} hint="Default thickness for new exterior walls."
          onCommit={(v) => run({ type: 'updateSettings', patch: { exteriorWallThickness: v } })} />
        <LengthField label="Interior walls" value={s.interiorWallThickness} unit={unit} hint="Default thickness for new interior walls."
          onCommit={(v) => run({ type: 'updateSettings', patch: { interiorWallThickness: v } })} />
        <SelectField label="Outside walls" value={s.defaultExteriorMaterial} options={materialOptions(doc, WALL_CATS)}
          onChange={(v) => run({ type: 'updateSettings', patch: { defaultExteriorMaterial: v } })} />
        <SelectField label="Window frames" value={s.windowFrameMaterial} options={materialOptions(doc, ['metal', 'wood', 'paint'])}
          onChange={(v) => run({ type: 'updateSettings', patch: { windowFrameMaterial: v } })} />
        <SelectField label="Doors" value={s.doorMaterial} options={materialOptions(doc, ['wood', 'metal', 'paint'])}
          onChange={(v) => run({ type: 'updateSettings', patch: { doorMaterial: v } })} />
        <LengthField label="Grid size" value={s.gridSize} unit={unit} onCommit={(v) => run({ type: 'updateSettings', patch: { gridSize: v } })} />
      </Section>
      <p className="px-4 pb-4 text-xs text-[var(--muted)]">Select a wall, door, window or room to edit it.</p>
    </>
  );
}

/** Move by an exact distance; connected walls stretch to stay joined. */
function MoveBy({ unit, onMove }: { unit: LengthUnit; onMove: (d: [number, number]) => Promise<boolean> }) {
  const [dx, setDx] = useState(0);
  const [dy, setDy] = useState(0);
  return (
    <Section title="Move by" advanced>
      <LengthField label="X (right)" value={dx} unit={unit} onCommit={setDx} />
      <LengthField label="Y (down)" value={dy} unit={unit} onCommit={setDy} />
      <button className="btn w-full mt-1 mb-2" disabled={!dx && !dy}
        onClick={() => void onMove([dx, dy]).then((ok) => { if (ok) { setDx(0); setDy(0); } })}>
        Move
      </button>
    </Section>
  );
}

function ColumnProps({ c, doc, unit }: { c: Column; doc: Document; unit: LengthUnit }) {
  const run = useProject((s) => s.run);
  const select = useEditor((s) => s.select);
  const level = doc.levels.find((l) => l.id === c.level)!;
  const patch = (p: ColumnPatch) => run({ type: 'updateColumn', id: c.id, patch: p });
  const round = c.shape === 'round';
  return (
    <>
      <Section title="Column">
        <SelectField label="Shape" value={c.shape} options={[{ value: 'rectangular', label: 'Rectangular' }, { value: 'round', label: 'Round' }]}
          onChange={(v) => patch(v === 'round' ? { shape: v, size: [c.size[0], c.size[0]] } : { shape: v })} />
        {round ? (
          <LengthField label="Diameter" value={c.size[0]} unit={unit} onCommit={(v) => patch({ size: [v, v] })} />
        ) : (
          <>
            <LengthField label="Width" value={c.size[0]} unit={unit} onCommit={(v) => patch({ size: [v, c.size[1]] })} />
            <LengthField label="Depth" value={c.size[1]} unit={unit} onCommit={(v) => patch({ size: [c.size[0], v] })} />
            <NumberField label="Rotation" value={c.rotation} suffix="°" onCommit={(v) => patch({ rotation: v })} />
          </>
        )}
        <LengthField label="Height" value={c.height ?? level.height} unit={unit} onCommit={(v) => patch({ height: v })} />
        <Toggle label="Follow floor height" value={c.height === null} onChange={(v) => patch(v ? { followLevelHeight: true } : { height: level.height })} />
        <Toggle label="Structural" value={c.structural} onChange={(v) => patch({ structural: v })} />
        <SelectField label="Material" value={c.material} options={materialOptions(doc, ['concrete', 'brick', 'stone', 'wood', 'marble', 'granite', 'metal', 'paint'])}
          onChange={(v) => patch({ material: v })} />
      </Section>
      <Section title="Position" advanced>
        <LengthField label="X" value={c.position[0]} unit={unit} onCommit={(v) => patch({ position: [v, c.position[1]] })} />
        <LengthField label="Y" value={c.position[1]} unit={unit} onCommit={(v) => patch({ position: [c.position[0], v] })} />
      </Section>
      <TransferSection doc={doc} from={c.level} elements={{ columns: [c.id] }} />
      <DeleteButton label="Delete column" onClick={() => { void run({ type: 'deleteElements', columns: [c.id] }); select(null); }} />
    </>
  );
}

function AnnotationProps({ a, doc, unit }: { a: Annotation; doc: Document; unit: LengthUnit }) {
  const run = useProject((s) => s.run);
  const select = useEditor((s) => s.select);
  const update = (next: Annotation) => {
    const { id: _id, level: _level, ...kind } = next;
    return run({ type: 'updateAnnotation', id: a.id, kind: kind as AnnotationKind });
  };
  return (
    <>
      {a.type === 'text' ? (
        <Section title="Text">
          <TextField label="Text" value={a.text} autoFocus onCommit={(v) => update({ ...a, text: v })} />
          <LengthField label="Text height" value={a.size} unit={unit} onCommit={(v) => update({ ...a, size: v })} />
        </Section>
      ) : (
        <Section title="Dimension">
          <ReadOnly label="Measured" value={formatLength(Math.hypot(a.end[0] - a.start[0], a.end[1] - a.start[1]), unit)} />
          <LengthField label="Offset" value={a.offset} unit={unit} hint="Distance of the dimension line from the measured points. Negative flips the side."
            onCommit={(v) => update({ ...a, offset: v })} />
        </Section>
      )}
      <TransferSection doc={doc} from={a.level} elements={{ annotations: [a.id] }} />
      <DeleteButton label="Delete" onClick={() => { void run({ type: 'deleteElements', annotations: [a.id] }); select(null); }} />
    </>
  );
}

/** Slider that commits once when the user releases it (one undo step). */
function Slider({ label, value, onCommit }: { label: string; value: number; onCommit: (v: number) => void }) {
  const [v, setV] = useState(value);
  useEffect(() => setV(value), [value]);
  const commit = () => Math.abs(v - value) > 1e-9 && onCommit(v);
  return (
    <label className="prop-row">
      <span className="prop-label">{label}</span>
      <div className="flex items-center gap-2">
        <input type="range" className="slider" min={0} max={1} step={0.01} value={v}
          onChange={(e) => setV(parseFloat(e.target.value))} onPointerUp={commit} onKeyUp={commit} onBlur={commit} />
        <span className="w-8 text-right text-xs tabular-nums">{v.toFixed(2)}</span>
      </div>
    </label>
  );
}

function MaterialProps({ m, doc, unit }: { m: Material; doc: Document; unit: LengthUnit }) {
  const run = useProject((s) => s.run);
  const select = useEditor((s) => s.select);
  const upsert = (p: Partial<Material>) => run({ type: 'upsertMaterial', material: { ...m, ...p } });
  const pattern = parsePattern(m.texture);
  const picture = !!m.texture?.startsWith('image:');
  const own = m.id.startsWith('custom-');
  const usage = useMemo(() => {
    const walls = Object.values(doc.walls).filter((w) => w.material === m.id || (w.exteriorMaterial ?? doc.settings.defaultExteriorMaterial) === m.id).length;
    const cols = Object.values(doc.columns).filter((c) => c.material === m.id).length;
    const rooms = Object.values(doc.roomTags).filter((t) => t.floorMaterial === m.id).length;
    const items = Object.values(doc.furniture).filter((f) => f.material === m.id || f.accentMaterial === m.id).length
      + Object.values(doc.fences).filter((f) => f.material === m.id).length
      + Object.values(doc.structures).filter((s) => s.material === m.id || s.coverMaterial === m.id).length;
    return `${walls} walls, ${cols} columns, ${rooms} rooms, ${items} furniture & outdoor items`;
  }, [doc, m.id]);
  const duplicate = async () => {
    const id = `custom-${Date.now().toString(36)}`;
    if (await run({ type: 'upsertMaterial', material: { ...m, id, name: `${m.name} copy` } })) select({ type: 'material', id });
  };
  return (
    <>
      <div className="px-4 pt-4">
        <MaterialSwatch m={m} className="h-24 w-full rounded-lg border border-[var(--border)] object-cover" />
      </div>
      <Section title="Material">
        <TextField label="Name" value={m.name} onCommit={(v) => upsert({ name: v })} />
        {own && (
          <SelectField label="Category" value={m.category} options={MATERIAL_CATEGORIES} onChange={(v) => upsert({ category: v })} />
        )}
        <label className="prop-row">
          <span className="prop-label">Colour</span>
          <input type="color" className="color" value={m.color} onChange={(e) => upsert({ color: e.target.value })} />
        </label>
        <Slider label="Roughness" value={m.roughness} onCommit={(v) => upsert({ roughness: v })} />
        <Slider label="Metallic" value={m.metalness} onCommit={(v) => upsert({ metalness: v })} />
        <Slider label="Opacity" value={m.opacity} onCommit={(v) => upsert({ opacity: v })} />
      </Section>
      <Section title="Texture">
        <SelectField label="Pattern" value={picture ? 'picture' : pattern ?? ''}
          options={[...(picture ? [{ value: 'picture', label: 'Own picture' }] : []), { value: '', label: 'None (plain colour)' }, ...PATTERNS.map((p) => ({ value: p, label: PATTERN_LABELS[p] }))]}
          onChange={(v) => v !== 'picture' && upsert({ texture: v ? `procedural:${v}` : null })} />
        {(pattern || picture) && (
          <>
            <LengthField label="Tile size" value={m.textureScale} unit={unit} hint="Real-world size of one texture repeat." onCommit={(v) => upsert({ textureScale: v })} />
            <NumberField label="Rotation" value={m.textureRotation} suffix="°" onCommit={(v) => upsert({ textureRotation: v })} />
            <LengthField label="Shift across" value={m.textureOffset[0]} unit={unit} hint="Slide the texture along its width, to line up tiles or boards." onCommit={(v) => upsert({ textureOffset: [v, m.textureOffset[1]] })} />
            <LengthField label="Shift up" value={m.textureOffset[1]} unit={unit} onCommit={(v) => upsert({ textureOffset: [m.textureOffset[0], v] })} />
          </>
        )}
      </Section>
      <Section title="Usage" advanced>
        <ReadOnly label="Used by" value={usage} />
      </Section>
      <div className="flex flex-col gap-2 px-4 pb-4">
        <button className="btn w-full" onClick={duplicate}>Duplicate as new material</button>
        {own && (
          <button className="btn btn-danger w-full" data-testid="delete-material"
            onClick={() => void run({ type: 'deleteMaterial', id: m.id }).then((ok) => ok && select(null))}>Delete material</button>
        )}
      </div>
    </>
  );
}

/** Move or copy elements to another floor, keeping plan positions. */
function TransferSection({ doc, from, elements, note, title = 'Other floor', copyOnly }: {
  doc: Document; from: string; elements: ElementSet; note?: string; title?: string; copyOnly?: boolean;
}) {
  const run = useProject((s) => s.run);
  const { select, setLevel } = useEditor();
  const targets = doc.levels.filter((l) => l.id !== from);
  const [target, setTarget] = useState(targets[0]?.id ?? '');
  useEffect(() => {
    if (!targets.some((t) => t.id === target)) setTarget(targets[0]?.id ?? '');
  }, [targets, target]);
  if (targets.length === 0) return null;
  const empty = !Object.values(elements).some((v) => v && v.length);
  const go = async (copy: boolean) => {
    if (await run({ type: 'transferToLevel', elements, target, copy })) {
      if (!copy) select(null);
      setLevel(target);
    }
  };
  return (
    <Section title={title} advanced>
      <Row label="Floor">
        <select className="select" value={target} onChange={(e) => setTarget(e.target.value)}>
          {targets.map((l) => <option key={l.id} value={l.id}>{l.name}</option>)}
        </select>
      </Row>
      <div className="flex gap-2 py-1">
        {!copyOnly && <button className="btn flex-1" disabled={empty} onClick={() => go(false)}>Move</button>}
        <button className="btn flex-1" disabled={empty} onClick={() => go(true)}>Copy</button>
      </div>
      {note && <p className="pb-1 text-[11px] text-[var(--muted)]">{note}</p>}
    </Section>
  );
}

function StairProps({ s, info, doc, unit }: { s: Stair; info: StairInfo; doc: Document; unit: LengthUnit }) {
  const run = useProject((st) => st.run);
  const select = useEditor((st) => st.select);
  const patch = (p: StairPatch) => run({ type: 'updateStair', id: s.id, patch: p });
  const levelName = (id: string | null) => doc.levels.find((l) => l.id === id)?.name ?? '—';
  return (
    <>
      <Section title="Stair">
        <SelectField label="Shape" value={s.shape} options={[{ value: 'straight', label: 'Straight' }, { value: 'lShape', label: 'L-shape (landing)' }]}
          onChange={(v) => patch({ shape: v })} />
        <LengthField label="Width" value={s.width} unit={unit} onCommit={(v) => patch({ width: v })} />
        <LengthField label={s.shape === 'lShape' ? 'First flight' : 'Length'} value={s.run} unit={unit} onCommit={(v) => patch({ run: v })} />
        {s.shape === 'lShape' && (
          <>
            <LengthField label="Second flight" value={s.secondRun} unit={unit} onCommit={(v) => patch({ secondRun: v })} />
            <SelectField label="Turn" value={s.turn} options={[{ value: 'left', label: 'Left' }, { value: 'right', label: 'Right' }]} onChange={(v) => patch({ turn: v })} />
          </>
        )}
        <NumberField label="Direction" value={s.direction} suffix="°" onCommit={(v) => patch({ direction: v })} />
        <div className="flex gap-2 pb-2">
          <button className="btn flex-1" onClick={() => patch({ direction: s.direction - 90 })}>⟲ 90°</button>
          <button className="btn flex-1" onClick={() => patch({ direction: s.direction + 90 })}>⟳ 90°</button>
        </div>
        <SelectField label="Material" value={s.material} options={materialOptions(doc, ['wood', 'concrete', 'stone', 'marble', 'granite', 'ceramic', 'metal'])}
          onChange={(v) => patch({ material: v })} />
        <Toggle label="Handrails" value={s.railing} onChange={(v) => patch({ railing: v })} />
      </Section>
      <Section title="Calculated" advanced>
        <ReadOnly label="Connects" value={`${levelName(s.level)} → ${levelName(info.topLevel)}`} />
        <ReadOnly label="Total rise" value={formatLength(info.rise, unit)} />
        <ReadOnly label="Risers" value={`${info.risers} × ${formatLength(info.riserHeight, unit)}`} />
        <ReadOnly label="Tread depth" value={formatLength(info.treadDepth, unit) + (info.secondTreadDepth ? ` / ${formatLength(info.secondTreadDepth, unit)}` : '')} />
        {info.warnings.map((w, i) => <p key={i} className="my-1 rounded-md bg-[#fbf1df] p-2 text-[12px] text-[#7a5212]">{w}</p>)}
      </Section>
      <Section title="Position" advanced>
        <LengthField label="X" value={s.position[0]} unit={unit} onCommit={(v) => patch({ position: [v, s.position[1]] })} />
        <LengthField label="Y" value={s.position[1]} unit={unit} onCommit={(v) => patch({ position: [s.position[0], v] })} />
      </Section>
      <TransferSection doc={doc} from={s.level} elements={{ stairs: [s.id] }} />
      <DeleteButton label="Delete stair" onClick={() => { void run({ type: 'deleteElements', stairs: [s.id] }); select(null); }} />
    </>
  );
}

function AutoRoofSection({ levelId, levelName }: { levelId: string; levelName: string }) {
  const run = useProject((s) => s.run);
  const select = useEditor((s) => s.select);
  const [shape, setShape] = useState<RoofShape>('gable');
  const go = async () => {
    const before = new Set(Object.keys(useProject.getState().snapshot?.document.roofs ?? {}));
    if (await run({ type: 'autoRoof', level: levelId, shape })) {
      const added = Object.keys(useProject.getState().snapshot!.document.roofs).find((id) => !before.has(id));
      if (added) select({ type: 'roof', id: added });
    }
  };
  return (
    <Section title="Roof">
      <SelectField label="Shape" value={shape} options={ROOF_SHAPES.map((s) => ({ value: s.shape, label: s.label }))} onChange={setShape} />
      <button className="btn mb-2 mt-1 w-full" onClick={go} data-testid="level-auto-roof">Add roof over {levelName}</button>
      <p className="pb-1 text-[11px] text-[var(--muted)]">Fits the roof to the outer faces of this floor's exterior walls, aligned with the longest wall.</p>
    </Section>
  );
}

export function FacadeStyleSection({ doc }: { doc: Document }) {
  const run = useProject((s) => s.run);
  const [style, setStyle] = useState<FacadeStyle>(doc.settings.facadeStyle ?? 'modernMinimalist');
  const [roofs, setRoofs] = useState(true);
  const info = FACADE_STYLES.find((s) => s.style === style)!;
  const hasRoofs = Object.keys(doc.roofs).length > 0;
  return (
    <Section title="Facade style">
      <SelectField label="Style" value={style} options={FACADE_STYLES.map((s) => ({ value: s.style, label: s.label }))} onChange={setStyle} />
      <p className="pb-1 text-[11px] text-[var(--muted)]">{info.summary}.</p>
      {hasRoofs && <Toggle label="Restyle roofs" value={roofs} onChange={setRoofs} />}
      <button className="btn mb-2 mt-1 w-full" onClick={() => run({ type: 'applyFacadeStyle', style, roofs: roofs && hasRoofs })} data-testid="apply-facade-style">
        Apply style
      </button>
      {doc.settings.facadeStyle && (
        <ReadOnly label="Current" value={FACADE_STYLES.find((s) => s.style === doc.settings.facadeStyle)?.label ?? ''} />
      )}
      <p className="pb-1 text-[11px] text-[var(--muted)]">Sets the outside wall finish, window frames, doors and (optionally) roof shape, pitch and covering. Walls with their own outside finish keep it. Undo restores everything in one step.</p>
    </Section>
  );
}

function RoofProps({ r, doc, unit }: { r: Roof; doc: Document; unit: LengthUnit }) {
  const run = useProject((s) => s.run);
  const select = useEditor((s) => s.select);
  const patch = (p: RoofPatch) => run({ type: 'updateRoof', id: r.id, patch: p });
  const level = doc.levels.find((l) => l.id === r.level);
  const sloped = r.shape !== 'flat';
  // Computed by the roof generator (exact for L/T/U outlines too).
  const info = useProject((s) => s.snapshot?.roofs.find((x) => x.id === r.id));
  const polygon = r.outline !== null;
  return (
    <>
      <Section title="Roof">
        <SelectField label="Shape" value={r.shape} options={ROOF_SHAPES.map((s) => ({ value: s.shape, label: s.label }))} onChange={(v) => patch({ shape: v })} />
        {sloped && <NumberField label="Pitch" value={r.pitch} suffix="°" onCommit={(v) => patch({ pitch: v })} />}
        <LengthField label="Overhang" value={r.overhang} unit={unit} hint="How far the roof sticks out past the walls." onCommit={(v) => patch({ overhang: v })} />
        <LengthField label="Thickness" value={r.thickness} unit={unit} onCommit={(v) => patch({ thickness: v })} />
        <SelectField label="Covering" value={r.material} options={materialOptions(doc, ['roofTile', 'metal', 'concrete', 'wood', 'stone', 'grass'])}
          onChange={(v) => patch({ material: v })} />
        <Row label="Colour" hint="Tints the covering of this roof only.">
          <div className="flex items-center gap-2">
            <input type="color" className="color" value={r.color ?? doc.materials[r.material]?.color ?? '#888888'} data-testid="roof-color"
              onChange={(e) => patch({ color: e.target.value })} />
            {r.color && <button className="link" onClick={() => patch({ color: '' })}>Reset</button>}
          </div>
        </Row>
        {info && <ReadOnly label="Top above walls" value={formatLength(info.ridgeHeight, unit)} />}
      </Section>
      <Section title="Size & position" advanced>
        <Toggle label="Follow walls" value={r.followWalls} onChange={(v) => patch({ followWalls: v })} />
        <p className="pb-1 text-[11px] text-[var(--muted)]" data-testid="roof-follow-note">
          {r.followWalls
            ? `Refits to the walls of this floor whenever they change${polygon ? ', following the outline of the house' : ''}. Moving or resizing the roof by hand turns this off.`
            : polygon ? 'Keeps its own outline; changing the size scales it. Turn on Follow walls to fit it to the walls again.' : 'Placed by hand. Turn on Follow walls to fit it to the walls of this floor.'}
        </p>
        <LengthField label="Length" value={r.size[0]} unit={unit} hint="Along the ridge, to the outer wall face." onCommit={(v) => patch({ size: [v, r.size[1]] })} />
        <LengthField label="Width" value={r.size[1]} unit={unit} onCommit={(v) => patch({ size: [r.size[0], v] })} />
        <NumberField label="Rotation" value={r.rotation} suffix="°" onCommit={(v) => patch({ rotation: v })} />
        <div className="flex gap-2 pb-2">
          <button className="btn flex-1" onClick={() => patch({ turnRidge: true })} title="Turn the ridge (or a shed's slope) 90° while covering the same area">
            {r.shape === 'shed' ? 'Turn slope 90°' : 'Turn ridge 90°'}
          </button>
        </div>
        <LengthField label="Centre X" value={r.center[0]} unit={unit} onCommit={(v) => patch({ center: [v, r.center[1]] })} />
        <LengthField label="Centre Y" value={r.center[1]} unit={unit} onCommit={(v) => patch({ center: [r.center[0], v] })} />
        <LengthField label="Raise" value={r.baseOffset} unit={unit} hint="Lift the roof above (or lower it below) the top of the walls." onCommit={(v) => patch({ baseOffset: v })} />
        <ReadOnly label="Sits on" value={level?.name ?? ''} />
      </Section>
      <TransferSection doc={doc} from={r.level} elements={{ roofs: [r.id] }} note="The roof sits on top of the walls of the chosen floor." />
      <DeleteButton label="Delete roof" onClick={() => { void run({ type: 'deleteElements', roofs: [r.id] }); select(null); }} />
    </>
  );
}

function BalconyProps({ b, doc, unit }: { b: Balcony; doc: Document; unit: LengthUnit }) {
  const run = useProject((s) => s.run);
  const select = useEditor((s) => s.select);
  const patch = (p: BalconyPatch) => run({ type: 'updateBalcony', id: b.id, patch: p });
  const title = b.kind === 'terrace' ? 'Terrace' : 'Balcony';
  return (
    <>
      <Section title={title}>
        <SelectField label="Type" value={b.kind} options={[{ value: 'balcony', label: 'Balcony' }, { value: 'terrace', label: 'Terrace' }]} onChange={(v) => patch({ kind: v })} />
        <LengthField label="Length" value={b.size[0]} unit={unit} onCommit={(v) => patch({ size: [v, b.size[1]] })} />
        <LengthField label="Depth" value={b.size[1]} unit={unit} onCommit={(v) => patch({ size: [b.size[0], v] })} />
        <LengthField label="Thickness" value={b.thickness} unit={unit} onCommit={(v) => patch({ thickness: v })} />
        <NumberField label="Rotation" value={b.rotation} suffix="°" onCommit={(v) => patch({ rotation: v })} />
        <SelectField label="Floor finish" value={b.material} options={materialOptions(doc, ['ceramic', 'stone', 'wood', 'concrete', 'marble', 'granite', 'grass', 'water'])}
          onChange={(v) => patch({ material: v })} />
      </Section>
      <Section title="Railing">
        <Toggle label="Railings" value={b.railing} onChange={(v) => patch({ railing: v })} />
        {b.railing && <LengthField label="Height" value={b.railingHeight} unit={unit} onCommit={(v) => patch({ railingHeight: v })} />}
        <p className="pb-1 text-[11px] text-[var(--muted)]">Railings run along every edge that is not against a wall of this floor.</p>
      </Section>
      <Section title="Position" advanced>
        <LengthField label="Centre X" value={b.center[0]} unit={unit} onCommit={(v) => patch({ center: [v, b.center[1]] })} />
        <LengthField label="Centre Y" value={b.center[1]} unit={unit} onCommit={(v) => patch({ center: [b.center[0], v] })} />
      </Section>
      <TransferSection doc={doc} from={b.level} elements={{ balconies: [b.id] }} />
      <DeleteButton label={`Delete ${title.toLowerCase()}`} onClick={() => { void run({ type: 'deleteElements', balconies: [b.id] }); select(null); }} />
    </>
  );
}

/** Several elements selected: move, copy, show and delete them together. */
function MultiProps({ doc, unit }: { doc: Document; unit: LengthUnit }) {
  const run = useProject((s) => s.run);
  const { selection, extra } = useEditor();
  const els = allSelected({ selection, extra });
  const set = elementSet(els);
  const counts = new Map<string, number>();
  for (const e of els) counts.set(e.type, (counts.get(e.type) ?? 0) + 1);
  const level = els.map((e) => (e.type === 'opening' ? undefined : doc[COLL[e.type]][e.id]?.level)).find(Boolean);
  return (
    <>
      <Section title={`${els.length} objects selected`}>
        {[...counts].map(([type, n]) => <ReadOnly key={type} label={MULTI_LABEL[type] ?? type} value={String(n)} />)}
        <p className="py-1 text-[11px] text-[var(--muted)]">Drag any of them on the plan to move all. Shift-click adds or removes one.</p>
        <div className="flex gap-2 pb-2">
          <button className="btn flex-1" onClick={hideSelection}>Hide in 3D</button>
          <button className="btn flex-1" onClick={isolateSelection}>Isolate in 3D</button>
        </div>
      </Section>
      {Object.keys(set).length > 0 && (
        <MoveBy unit={unit} onMove={(delta) => run({ type: 'moveElements', elements: set, delta })} />
      )}
      {level && <TransferSection doc={doc} from={level} elements={set} />}
      <ItemActions what="all" />
    </>
  );
}

const MULTI_LABEL: Record<string, string> = {
  wall: 'Walls', opening: 'Doors & windows', column: 'Columns', stair: 'Stairs', annotation: 'Notes', roof: 'Roofs', balcony: 'Balconies',
  furniture: 'Furniture', fence: 'Fences', structure: 'Canopies & pergolas',
};

/** Duplicate (Ctrl/Cmd+D) and delete buttons for the selected element. */
function ItemActions({ what }: { what: string }) {
  return (
    <div className="flex gap-2 px-4 pb-4">
      <button className="btn flex-1" onClick={() => void duplicateSelection()} title="Ctrl/Cmd+D">Duplicate</button>
      <button className="btn btn-danger flex-1" onClick={() => deleteSelection()} title="Delete">Delete {what}</button>
    </div>
  );
}

/** Stable empty list for store selectors (a new [] each time would loop). */
const NO_CLASHES: string[] = [];

const MOUNT_ELEVATION = {
  floor: { label: 'Raised by', hint: 'Height of the bottom above the floor.' },
  wall: { label: 'Bottom above floor', hint: 'Height of the bottom edge above the floor.' },
  ceiling: { label: 'Gap below ceiling', hint: 'Distance between the top of the item and the ceiling.' },
} as const;

function ImportedProps({ f, doc, unit }: { f: Furniture; doc: Document; unit: LengthUnit }) {
  const run = useProject((s) => s.run);
  const patch = (p: FurniturePatch) => run({ type: 'updateFurniture', id: f.id, patch: p });
  const asset = f.asset ? doc.assets[f.asset] : undefined;
  const missing = useProject((s) => !!f.asset && !!s.snapshot?.missingAssets.includes(f.asset));
  const clashes = useProject((s) => s.snapshot?.items.find((i) => i.id === f.id)?.clashes ?? NO_CLASHES);
  const clashNames = clashes.map((id) => (id === 'wall' ? 'a wall' : id === 'column' ? 'a column' : doc.furniture[id]?.name ?? 'an item'));
  const native = asset?.nativeSize;
  const isNative = !!native && native.every((v, i) => Math.abs(v - f.size[i]) < 1e-6);
  return (
    <>
      <Section title="Imported model">
        <TextField label="Name" value={f.name} onCommit={(v) => patch({ name: v })} />
        {missing && (
          <p className="mb-2 rounded-md bg-[#fdecec] px-2 py-1.5 text-[12px] text-[#a12f2f]" data-testid="asset-missing">
            The model data is missing from this project file, so only its outline is shown.
          </p>
        )}
        {clashes.length > 0 && (
          <p className="mb-2 rounded-md bg-[#fdecec] px-2 py-1.5 text-[12px] text-[#a12f2f]" data-testid="clash-warning">
            Runs into {[...new Set(clashNames)].join(', ')}.
          </p>
        )}
        <SizeFields size={f.size} unit={unit} onCommit={(size) => patch({ size })} />
        {native && <button className="btn mb-2 w-full" disabled={isNative} onClick={() => patch({ size: native })}>Reset to model size</button>}
        <LengthField label="Raised by" value={f.elevation} unit={unit} hint="Height of the bottom above the floor." onCommit={(v) => patch({ elevation: v })} />
      </Section>
      {asset && (
        <Section title="Source">
          <ReadOnly label="Model" value={asset.name} />
          <ReadOnly label="File" value={asset.fileName} />
          <ReadOnly label="Licence" value={asset.license} />
          {asset.author && <ReadOnly label="Author" value={asset.author} />}
          {asset.sourceUrl && <button className="link mb-2 text-[12px]" onClick={() => openExternal(asset.sourceUrl!)}>Open the source page</button>}
          <ReadOnly label="Triangles" value={asset.triangles.toLocaleString()} />
        </Section>
      )}
      <Section title="Position" advanced>
        <LengthField label="X" value={f.position[0]} unit={unit} onCommit={(v) => patch({ position: [v, f.position[1]] })} />
        <LengthField label="Y" value={f.position[1]} unit={unit} onCommit={(v) => patch({ position: [f.position[0], v] })} />
        <NumberField label="Rotation" value={f.rotation} suffix="°" onCommit={(v) => patch({ rotation: v })} />
        <div className="flex gap-2 pb-2">
          <button className="btn flex-1" onClick={() => patch({ rotation: (f.rotation + 270) % 360 })} title="[">↺ 90°</button>
          <button className="btn flex-1" onClick={() => patch({ rotation: (f.rotation + 90) % 360 })} title="]">↻ 90°</button>
        </div>
      </Section>
      <TransferSection doc={doc} from={f.level} elements={{ furniture: [f.id] }} />
      <ItemActions what="item" />
    </>
  );
}

function FurnitureProps({ f, doc, unit }: { f: Furniture; doc: Document; unit: LengthUnit }) {
  if (f.kind === 'imported') return <ImportedProps f={f} doc={doc} unit={unit} />;
  return <CatalogFurnitureProps f={f} doc={doc} unit={unit} />;
}

function CatalogFurnitureProps({ f, doc, unit }: { f: Furniture; doc: Document; unit: LengthUnit }) {
  const run = useProject((s) => s.run);
  const patch = (p: FurniturePatch) => run({ type: 'updateFurniture', id: f.id, patch: p });
  const c = catalogItem(f.kind);
  const clashes = useProject((s) => s.snapshot?.items.find((i) => i.id === f.id)?.clashes ?? NO_CLASHES);
  const clashNames = clashes.map((id) => (id === 'wall' ? 'a wall' : id === 'column' ? 'a column' : doc.furniture[id]?.name ?? 'an item'));
  const [w, d, h] = f.size;
  const isDefault = c.size.every((v, i) => Math.abs(v - f.size[i]) < 1e-6);
  const elev = MOUNT_ELEVATION[c.mount];
  const mats = materialOptions(doc);
  return (
    <>
      <Section title={c.name}>
        <TextField label="Name" value={f.name} onCommit={(v) => patch({ name: v })} />
        {clashes.length > 0 && (
          <p className="mb-2 rounded-md bg-[#fdecec] px-2 py-1.5 text-[12px] text-[#a12f2f]" data-testid="clash-warning">
            Runs into {[...new Set(clashNames)].join(', ')}.
          </p>
        )}
        {c.round ? (
          <LengthField label="Diameter" value={w} unit={unit} onCommit={(v) => patch({ size: [v, v, h] })} />
        ) : (
          <>
            <LengthField label="Width" value={w} unit={unit} onCommit={(v) => patch({ size: [v, d, h] })} />
            <LengthField label="Depth" value={d} unit={unit} onCommit={(v) => patch({ size: [w, v, h] })} />
          </>
        )}
        <LengthField label="Height" value={h} unit={unit} onCommit={(v) => patch({ size: [w, d, v] })} />
        <button className="btn mb-2 w-full" disabled={isDefault} onClick={() => patch({ size: c.size })}>Reset to standard size</button>
        <LengthField label={elev.label} value={f.elevation} unit={unit} hint={elev.hint} onCommit={(v) => patch({ elevation: v })} />
      </Section>
      <Section title="Finish">
        <SelectField label="Material" value={f.material} options={mats} onChange={(v) => patch({ material: v })} />
        <SelectField label="Accent" value={f.accentMaterial} options={mats} onChange={(v) => patch({ accentMaterial: v })} />
        <Row label="Colour" hint="Tints the main material of this item only.">
          <div className="flex items-center gap-2">
            <input type="color" className="color" value={f.color ?? doc.materials[f.material]?.color ?? '#ffffff'} data-testid="furniture-color"
              onChange={(e) => patch({ color: e.target.value })} />
            {f.color && <button className="link" onClick={() => patch({ color: '' })}>Reset</button>}
          </div>
        </Row>
      </Section>
      {f.light && (
        <Section title="Light">
          <Toggle label="Switched on" value={f.light.on} onChange={(v) => patch({ lightOn: v })} />
          <Row label="Light colour">
            <input type="color" className="color" value={f.light.color} onChange={(e) => patch({ lightColor: e.target.value })} />
          </Row>
          <NumberField label="Brightness" value={f.light.intensity} suffix="cd" onCommit={(v) => patch({ lightIntensity: v })} />
          <LengthField label="Reach" value={f.light.range} unit={unit} hint="Distance where the light fades out." onCommit={(v) => patch({ lightRange: v })} />
          {catalogItem(f.kind).light?.beam != null && (
            <NumberField label="Beam angle" value={f.light.beam ?? catalogItem(f.kind).light!.beam!} suffix="°" onCommit={(v) => patch({ lightBeam: v })} />
          )}
          <p className="pb-1 text-[11px] text-[var(--muted)]">Switch the 3D view to night (or set the time under Lighting) to judge the lighting.</p>
        </Section>
      )}
      <Section title="Position" advanced>
        <LengthField label="X" value={f.position[0]} unit={unit} onCommit={(v) => patch({ position: [v, f.position[1]] })} />
        <LengthField label="Y" value={f.position[1]} unit={unit} onCommit={(v) => patch({ position: [f.position[0], v] })} />
        <NumberField label="Rotation" value={f.rotation} suffix="°" onCommit={(v) => patch({ rotation: v })} />
        <div className="flex gap-2 pb-2">
          <button className="btn flex-1" onClick={() => patch({ rotation: (f.rotation + 270) % 360 })} title="[">↺ 90°</button>
          <button className="btn flex-1" onClick={() => patch({ rotation: (f.rotation + 90) % 360 })} title="]">↻ 90°</button>
        </div>
      </Section>
      <TransferSection doc={doc} from={f.level} elements={{ furniture: [f.id] }} />
      <ItemActions what="item" />
    </>
  );
}

const FENCE_CATS = ['wood', 'metal', 'paint', 'concrete', 'stone', 'brick'];

function FenceProps({ f, doc, unit }: { f: Fence; doc: Document; unit: LengthUnit }) {
  const run = useProject((s) => s.run);
  const patch = (p: FencePatch) => run({ type: 'updateFence', id: f.id, patch: p });
  const length = f.points.reduce((acc, q, i) => (i ? acc + Math.hypot(q[0] - f.points[i - 1][0], q[1] - f.points[i - 1][1]) : 0), 0);
  return (
    <>
      <Section title="Fence">
        <SelectField label="Style" value={f.style} options={FENCE_STYLES.map((s) => ({ value: s.style, label: s.label }))} onChange={(v) => patch({ style: v })} />
        <LengthField label="Height" value={f.height} unit={unit} onCommit={(v) => patch({ height: v })} />
        <LengthField label="Post spacing" value={f.postSpacing} unit={unit} hint="Largest distance between posts (pillars for a garden wall)." onCommit={(v) => patch({ postSpacing: v })} />
        <SelectField label="Material" value={f.material} options={materialOptions(doc, FENCE_CATS)} onChange={(v) => patch({ material: v })} />
        <ReadOnly label="Length" value={formatLength(length, unit)} />
        <ReadOnly label="Corners" value={String(f.points.length)} />
      </Section>
      <TransferSection doc={doc} from={f.level} elements={{ fences: [f.id] }} />
      <ItemActions what="fence" />
    </>
  );
}

function StructureProps({ s, doc, unit }: { s: Structure; doc: Document; unit: LengthUnit }) {
  const run = useProject((st) => st.run);
  const patch = (p: StructurePatch) => run({ type: 'updateStructure', id: s.id, patch: p });
  const canopy = s.kind === 'canopy';
  const frameCats = ['metal', 'wood', 'concrete', 'paint'];
  return (
    <>
      <Section title={canopy ? 'Canopy' : 'Pergola'}>
        <LengthField label="Width" value={s.size[0]} unit={unit} hint={canopy ? 'Along the wall.' : undefined} onCommit={(v) => patch({ size: [v, s.size[1]] })} />
        <LengthField label="Depth" value={s.size[1]} unit={unit} hint={canopy ? 'How far it sticks out from the wall.' : undefined} onCommit={(v) => patch({ size: [s.size[0], v] })} />
        <LengthField label={canopy ? 'Height at wall' : 'Height'} value={s.height} unit={unit} onCommit={(v) => patch({ height: v })} />
        {canopy ? (
          <>
            <NumberField label="Slope" value={s.pitch} suffix="°" onCommit={(v) => patch({ pitch: v })} />
            <LengthField label="Thickness" value={s.thickness} unit={unit} onCommit={(v) => patch({ thickness: v })} />
            <Toggle label="Front posts" value={s.posts} onChange={(v) => patch({ posts: v })} />
          </>
        ) : (
          <LengthField label="Rafter spacing" value={s.spacing} unit={unit} onCommit={(v) => patch({ spacing: v })} />
        )}
        <SelectField label="Frame" value={s.material} options={materialOptions(doc, frameCats)} onChange={(v) => patch({ material: v })} />
        {canopy && (
          <SelectField label="Cover" value={s.coverMaterial} options={materialOptions(doc, ['metal', 'glass', 'roofTile', 'wood', 'concrete'])}
            onChange={(v) => patch({ coverMaterial: v })} />
        )}
      </Section>
      <Section title="Position" advanced>
        <LengthField label="Centre X" value={s.center[0]} unit={unit} onCommit={(v) => patch({ center: [v, s.center[1]] })} />
        <LengthField label="Centre Y" value={s.center[1]} unit={unit} onCommit={(v) => patch({ center: [s.center[0], v] })} />
        <NumberField label="Rotation" value={s.rotation} suffix="°" onCommit={(v) => patch({ rotation: v })} />
        <div className="flex gap-2 pb-2">
          <button className="btn flex-1" onClick={() => patch({ rotation: (s.rotation + 270) % 360 })}>↺ 90°</button>
          <button className="btn flex-1" onClick={() => patch({ rotation: (s.rotation + 90) % 360 })}>↻ 90°</button>
        </div>
      </Section>
      <TransferSection doc={doc} from={s.level} elements={{ structures: [s.id] }} />
      <ItemActions what={canopy ? 'canopy' : 'pergola'} />
    </>
  );
}
