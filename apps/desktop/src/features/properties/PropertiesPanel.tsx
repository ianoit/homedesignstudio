import { useMemo } from 'react';
import { useEditor } from '../../stores/editor';
import { useProject } from '../../stores/project';
import { useCurrentLevel } from '../../stores/selectors';
import { LengthField, ReadOnly, Section, SelectField, TextField, Toggle } from '../../components/fields';
import { formatArea, formatLength } from '../../lib/units';
import { ROOM_KINDS, type Document, type LengthUnit, type Opening, type OpeningPatch, type Room, type Wall } from '../../types/model';

export function PropertiesPanel() {
  const snapshot = useProject((s) => s.snapshot);
  const selection = useEditor((s) => s.selection);
  if (!snapshot) return null;
  const doc = snapshot.document;
  const unit = doc.settings.displayUnit;
  let body: React.ReactNode = <LevelAndProject doc={doc} unit={unit} />;
  if (selection?.type === 'wall' && doc.walls[selection.id]) body = <WallProps wall={doc.walls[selection.id]} doc={doc} unit={unit} />;
  else if (selection?.type === 'opening' && doc.openings[selection.id]) body = <OpeningProps o={doc.openings[selection.id]} doc={doc} unit={unit} />;
  else if (selection?.type === 'room') {
    const room = snapshot.rooms.find((r) => r.key === selection.key);
    if (room) body = <RoomProps room={room} doc={doc} unit={unit} />;
  }
  return <div className="flex h-full flex-col overflow-y-auto" data-testid="properties">{body}</div>;
}

function DeleteButton({ label, onClick }: { label: string; onClick: () => void }) {
  return (
    <div className="px-4 pb-4">
      <button className="btn btn-danger w-full" onClick={onClick}>{label}</button>
    </div>
  );
}

function materialOptions(doc: Document, categories?: string[]) {
  return Object.values(doc.materials)
    .filter((m) => !categories || categories.includes(m.category))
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
        <SelectField label="Material" value={wall.material} options={materialOptions(doc, ['paint', 'concrete', 'brick', 'stone', 'wood', 'ceramic', 'marble', 'granite'])}
          onChange={(v) => run({ type: 'updateWall', id: wall.id, patch: { material: v } })} />
        <label className="prop-row">
          <span className="prop-label">Colour</span>
          <div className="flex items-center gap-2">
            <input type="color" className="color" value={wall.color ?? doc.materials[wall.material]?.color ?? '#ffffff'}
              onChange={(e) => run({ type: 'updateWall', id: wall.id, patch: { color: e.target.value } })} />
            {wall.color && <button className="link" onClick={() => run({ type: 'updateWall', id: wall.id, patch: { color: '' } })}>Reset</button>}
          </div>
        </label>
      </Section>
      <Section title="Position">
        <ReadOnly label="Start" value={`${formatLength(wall.start[0], unit)}, ${formatLength(wall.start[1], unit)}`} />
        <ReadOnly label="End" value={`${formatLength(wall.end[0], unit)}, ${formatLength(wall.end[1], unit)}`} />
        <ReadOnly label="Doors & windows" value={String(openings.length)} />
      </Section>
      <DeleteButton label="Delete wall" onClick={() => { void run({ type: 'deleteElements', walls: [wall.id] }); select(null); }} />
    </>
  );
}

function OpeningProps({ o, doc, unit }: { o: Opening; doc: Document; unit: LengthUnit }) {
  const run = useProject((s) => s.run);
  const select = useEditor((s) => s.select);
  const wall = doc.walls[o.wall];
  const length = wall ? Math.hypot(wall.end[0] - wall.start[0], wall.end[1] - wall.start[1]) : 0;
  const title = o.kind === 'door' ? 'Door' : o.kind === 'window' ? 'Window' : 'Opening';
  const patch = (p: OpeningPatch) => run({ type: 'updateOpening', id: o.id, patch: p });
  return (
    <>
      <Section title={title}>
        <SelectField label="Type" value={o.kind} options={[{ value: 'door', label: 'Door' }, { value: 'window', label: 'Window' }, { value: 'opening', label: 'Opening' }]}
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
      <Section title="Project">
        <TextField label="Name" value={doc.meta.name} onCommit={(v) => run({ type: 'updateMeta', name: v, description: null })} />
        <SelectField label="Units" value={s.displayUnit}
          options={[{ value: 'meters', label: 'Metres' }, { value: 'centimeters', label: 'Centimetres' }, { value: 'millimeters', label: 'Millimetres' }]}
          onChange={(v) => run({ type: 'updateSettings', patch: { displayUnit: v } })} />
        <LengthField label="Exterior walls" value={s.exteriorWallThickness} unit={unit} hint="Default thickness for new exterior walls."
          onCommit={(v) => run({ type: 'updateSettings', patch: { exteriorWallThickness: v } })} />
        <LengthField label="Interior walls" value={s.interiorWallThickness} unit={unit} hint="Default thickness for new interior walls."
          onCommit={(v) => run({ type: 'updateSettings', patch: { interiorWallThickness: v } })} />
        <LengthField label="Grid size" value={s.gridSize} unit={unit} onCommit={(v) => run({ type: 'updateSettings', patch: { gridSize: v } })} />
      </Section>
      <p className="px-4 pb-4 text-xs text-[var(--muted)]">Select a wall, door, window or room to edit it.</p>
    </>
  );
}
