/**
 * Beginner mode: eight steps from an empty plan to a finished design. Every
 * step uses the same commands and tools as advanced mode; a tick shows what
 * the project already contains.
 */
import { useState, type ReactNode } from 'react';
import { useEditor, type Tool } from '../../stores/editor';
import { useProject } from '../../stores/project';
import { useCurrentLevel } from '../../stores/selectors';
import { Icon } from '../../components/Icon';
import { LengthField } from '../../components/fields';
import { ROOF_SHAPES, ROOM_KINDS, type Document, type Room, type RoofShape, type Vec2 } from '../../types/model';
import { FurnitureLibrary } from '../furniture/FurnitureLibrary';
import { MaterialLibrary } from '../materials/MaterialLibrary';
import { FacadeStyleSection } from '../properties/PropertiesPanel';
import { saveProject } from '../project/actions';

interface Step { title: string; text: string; done: (doc: Document) => boolean; body: () => ReactNode }

const some = (o: object) => Object.keys(o).length > 0;

export const STEPS: Step[] = [
  { title: 'House size', text: 'Start with the outside measurements of the house.', done: (d) => some(d.walls), body: () => <SizeStep /> },
  { title: 'Rooms', text: 'Divide the house with inside walls, then say what each room is.', done: (d) => some(d.roomTags), body: () => <RoomsStep /> },
  { title: 'Doors & windows', text: 'Pick one, then click on a wall in the plan.', done: (d) => some(d.openings), body: () => <OpeningsStep /> },
  { title: 'Roof & 3D view', text: 'Put a roof on the top floor and look at the house in 3D.', done: (d) => some(d.roofs), body: () => <RoofStep /> },
  { title: 'Facade style', text: 'Give the outside a style. You can change it as often as you like.', done: (d) => !!d.settings.facadeStyle, body: () => <FacadeStep /> },
  { title: 'Furniture', text: 'Drag furniture into the rooms, or click an item and then the plan.', done: (d) => some(d.furniture), body: () => <FurnitureLibrary /> },
  { title: 'Materials', text: 'Select a wall or room to change its finish on the right, or click a material here to adjust it.', done: () => false, body: () => <MaterialLibrary /> },
  { title: 'Save & export', text: 'Keep your design and make drawings or pictures of it.', done: () => false, body: () => <FinishStep /> },
];

export function Guide() {
  const { guideStep, set, setTool } = useEditor();
  const doc = useProject((s) => s.snapshot?.document);
  if (!doc) return null;
  const at = Math.min(guideStep, STEPS.length - 1);
  const step = STEPS[at];
  const go = (n: number) => {
    setTool('select');
    set({ guideStep: n });
  };
  return (
    <aside className="sidebar-left" data-testid="guide">
      <ol className="guide-steps">
        {STEPS.map((s, i) => (
          <li key={s.title}>
            <button className={`guide-step ${i === at ? 'on' : ''}`} onClick={() => go(i)} aria-current={i === at ? 'step' : undefined}>
              <span className={`guide-dot ${s.done(doc) ? 'done' : ''}`} aria-label={s.done(doc) ? 'done' : undefined}>{s.done(doc) ? '✓' : i + 1}</span>
              {s.title}
            </button>
          </li>
        ))}
      </ol>
      <p className="help" data-testid="guide-text">{step.text}</p>
      <div className="guide-body">{step.body()}</div>
      <div className="guide-nav">
        <button className="btn flex-1" disabled={at === 0} onClick={() => go(at - 1)}>Back</button>
        <button className="btn btn-primary flex-1" disabled={at === STEPS.length - 1} onClick={() => go(at + 1)} data-testid="guide-next">Next</button>
      </div>
    </aside>
  );
}

/** Tool buttons for one step; clicking the active one returns to selecting. */
function Tools({ tools }: { tools: { tool: Tool; label: string; hint: string }[] }) {
  const { tool, setTool } = useEditor();
  const current = tools.find((t) => t.tool === tool);
  return (
    <>
      <div className="tool-grid !px-0">
        {tools.map((t) => (
          <button key={t.tool} className={`tool ${tool === t.tool ? 'tool-on' : ''}`} onClick={() => setTool(tool === t.tool ? 'select' : t.tool)} data-testid={`guide-${t.tool}`}>
            <Icon name={t.tool} size={20} />
            <span>{t.label}</span>
          </button>
        ))}
      </div>
      {current && <p className="guide-note">{current.hint}</p>}
    </>
  );
}

function SizeStep() {
  const snapshot = useProject((s) => s.snapshot)!;
  const run = useProject((s) => s.run);
  const setLevel = useEditor((s) => s.setLevel);
  const doc = snapshot.document;
  const unit = doc.settings.displayUnit;
  const [w, setW] = useState(10);
  const [d, setD] = useState(8);
  const [floors, setFloors] = useState(1);
  const [busy, setBusy] = useState(false);

  if (some(doc.walls)) {
    return (
      <>
        <p className="guide-note">
          The house has {doc.levels.length} floor{doc.levels.length === 1 ? '' : 's'}. Drag the walls on the plan to change its shape; click a wall to type an exact length.
        </p>
        <button className="btn w-full" onClick={async () => {
          const top = doc.levels[doc.levels.length - 1];
          if (await run({ type: 'addLevel', name: null, copyFrom: top.id })) setLevel(useProject.getState().snapshot!.document.levels.at(-1)!.id);
        }}>Add a floor on top</button>
      </>
    );
  }
  const create = async () => {
    // The size is measured on the outside; walls are stored by their centre line.
    const t = doc.settings.exteriorWallThickness;
    const [x, y] = [w - t, d - t];
    if (x < 1 || y < 1) {
      useProject.getState().notify('The house must be larger than 1 metre on each side.', 'info');
      return;
    }
    setBusy(true);
    const ground = doc.levels[0].id;
    const points: Vec2[] = [[0, 0], [x, 0], [x, y], [0, y]];
    let ok = await run({ type: 'addWalls', level: ground, points, closed: true, kind: 'exterior', thickness: null });
    const have = doc.levels.length;
    for (let i = have; ok && i < floors; i++) ok = await run({ type: 'addLevel', name: null, copyFrom: ground });
    setBusy(false);
    setLevel(ground);
    window.dispatchEvent(new Event('hds:fit-plan'));
  };
  return (
    <>
      <LengthField label="Width" value={w} unit={unit} onCommit={setW} hint="Outside, left to right on the plan" />
      <LengthField label="Depth" value={d} unit={unit} onCommit={setD} hint="Outside, front to back" />
      <div className="prop-row">
        <span className="prop-label">Floors</span>
        <div className="segmented segmented-fill">
          {[1, 2, 3].map((n) => <button key={n} className={floors === n ? 'on' : ''} onClick={() => setFloors(n)} data-testid={`guide-floors-${n}`}>{n}</button>)}
        </div>
      </div>
      <button className="btn btn-primary mt-2 w-full" disabled={busy} onClick={() => void create()} data-testid="guide-create">Create the house</button>
      <p className="guide-note">For an L shape or another outline, draw the walls yourself instead:</p>
      <Tools tools={[{ tool: 'wall', label: 'Draw walls', hint: 'Click corner by corner, and the first corner again to close the outline.' }]} />
    </>
  );
}

function RoomsStep() {
  const snapshot = useProject((s) => s.snapshot)!;
  const run = useProject((s) => s.run);
  const { select, set } = useEditor();
  const level = useCurrentLevel();
  const rooms = snapshot.rooms.filter((r) => r.level === level?.id);
  const name = (room: Room, kind: Room['kind']) => {
    const tag = room.tag ? snapshot.document.roomTags[room.tag] : null;
    // A name typed by the user is kept; "Room 3" or a template name follows the type.
    const auto = !tag || ROOM_KINDS.some((k) => k.label === room.name) || /^Room \d+$/.test(room.name);
    void run({
      type: 'setRoomTag', id: tag?.id ?? null, level: room.level, anchor: tag?.anchor ?? room.interiorPoint, kind,
      name: auto ? ROOM_KINDS.find((k) => k.kind === kind)!.label : room.name, floorMaterial: tag?.floorMaterial ?? null,
    });
  };
  return (
    <>
      <div onClickCapture={() => set({ wallKind: 'interior' })}>
        <Tools tools={[
          { tool: 'wall', label: 'Inside wall', hint: 'Click where the wall starts and where it ends. Esc finishes.' },
          { tool: 'room', label: 'Room', hint: 'Drag a rectangle. Walls it shares with others are merged.' },
        ]} />
      </div>
      <div className="panel-title !px-0">Rooms on {level?.name}</div>
      {!rooms.length && <p className="guide-note">No closed rooms on this floor yet.</p>}
      {rooms.map((r) => (
        <div key={r.key} className="guide-room" onMouseEnter={() => select({ type: 'room', key: r.key })}>
          <span title={r.name}>{r.name}<small>{r.netArea.toFixed(1)} m²</small></span>
          <select className="select" value={r.kind} onChange={(e) => name(r, e.target.value as Room['kind'])} aria-label={`Type of ${r.name}`}>
            {ROOM_KINDS.map((k) => <option key={k.kind} value={k.kind}>{k.label}</option>)}
          </select>
        </div>
      ))}
    </>
  );
}

function OpeningsStep() {
  return (
    <>
      <Tools tools={[
        { tool: 'door', label: 'Door', hint: 'Click on a wall. Keep clicking to place more.' },
        { tool: 'window', label: 'Window', hint: 'Click on a wall. Keep clicking to place more.' },
        { tool: 'opening', label: 'Opening', hint: 'A passage without a door. Click on a wall.' },
        { tool: 'garageDoor', label: 'Garage door', hint: 'Click on a wall of at least 2.5 metres.' },
      ]} />
      <p className="guide-note">Click a placed door or window to change its size on the right, or drag it along the wall. A house with more floors also needs a stair:</p>
      <Tools tools={[{ tool: 'stair', label: 'Stair', hint: 'Drag on the plan in the direction you walk up.' }]} />
    </>
  );
}

function RoofStep() {
  const doc = useProject((s) => s.snapshot!.document);
  const run = useProject((s) => s.run);
  const { set, setViewMode, viewMode } = useEditor();
  const [shape, setShape] = useState<RoofShape>('gable');
  const top = [...doc.levels].reverse().find((l) => Object.values(doc.walls).some((w) => w.level === l.id));
  return (
    <>
      <select className="select w-full" value={shape} onChange={(e) => setShape(e.target.value as RoofShape)} aria-label="Roof shape">
        {ROOF_SHAPES.map((s) => <option key={s.shape} value={s.shape}>{s.label}</option>)}
      </select>
      <button className="btn btn-primary mt-2 w-full" disabled={!top} data-testid="guide-roof"
        onClick={() => top && void run({ type: 'autoRoof', level: top.id, shape }).then((ok) => ok && viewMode === '2d' && setViewMode('split'))}>
        Put a roof on {top?.name ?? 'the house'}
      </button>
      <div className="panel-title !px-0">Look around</div>
      <div className="flex gap-2">
        <button className={`btn flex-1 ${viewMode === 'split' ? 'btn-primary' : ''}`} onClick={() => setViewMode('split')}>Plan + 3D</button>
        <button className={`btn flex-1 ${viewMode === '3d' ? 'btn-primary' : ''}`} onClick={() => setViewMode('3d')}>3D only</button>
      </div>
      <button className="btn mt-2 w-full" disabled={!top} onClick={() => {
        if (viewMode === '2d') setViewMode('3d');
        set({ walk: { from: 'inside', n: Date.now() } });
      }}>Walk through the house</button>
      <p className="guide-note">Drag in the 3D view to turn the house, scroll to zoom.</p>
    </>
  );
}

function FacadeStep() {
  const doc = useProject((s) => s.snapshot!.document);
  return <div className="-mx-3"><FacadeStyleSection doc={doc} /></div>;
}

function FinishStep() {
  const set = useEditor((s) => s.set);
  return (
    <div className="flex flex-col gap-2">
      <button className="btn btn-primary" onClick={() => void saveProject()}>Save project</button>
      <button className="btn" onClick={() => set({ exportPage: 'plans' })}>Export floor plans…</button>
      <button className="btn" onClick={() => set({ exportPage: 'image' })}>Export a picture…</button>
      <button className="btn" onClick={() => set({ exportPage: 'presentation' })}>Export a presentation…</button>
      <p className="guide-note">Switch to Advanced at the top for every tool and measurement. Your design stays the same.</p>
    </div>
  );
}
