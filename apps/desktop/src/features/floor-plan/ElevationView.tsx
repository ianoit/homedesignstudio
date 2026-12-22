/**
 * Exterior elevation editor (front / back / left / right).
 *
 * The drawing is the real generated 3D model seen through an orthographic
 * camera, so hidden parts are resolved exactly by the GPU depth buffer (no
 * painter's-algorithm artefacts) and everything (walls, openings, roofs,
 * balconies, railings, columns, slabs) matches the 3D view.
 *
 * An SVG overlay with the same transform carries labels, dimensions and the
 * editing feedback. Picking is a raycast against the same meshes: drag a
 * window/door to move it along its wall (windows also up/down), click a wall
 * with an opening tool to insert one at that spot.
 */
import { memo, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { Canvas, useThree } from '@react-three/fiber';
import * as THREE from 'three';
import type { Document, Opening, OpeningKind, Vec2, Wall } from '../../types/model';
import { useEditor, type PlanView } from '../../stores/editor';
import { useProject, type SceneEntry } from '../../stores/project';
import { formatLength } from '../../lib/units';
import { MaterialPool, buildGeometry } from '../../lib/materials3d';
import { useAssetTextures } from '../../lib/assetTextures';
import { OPENING_WIDTH } from './PlanEditor';

type ElevView = Exclude<PlanView, 'plan'>;

/** 3D direction from the building towards the viewer (plan y = 3D z). */
const DIR3: Record<ElevView, [number, number, number]> = { front: [0, 0, 1], back: [0, 0, -1], left: [-1, 0, 0], right: [1, 0, 0] };
/** 3D direction of the elevation's horizontal axis (left → right on screen). */
const RIGHT3: Record<ElevView, [number, number, number]> = { front: [1, 0, 0], back: [-1, 0, 0], left: [0, 0, 1], right: [0, 0, -1] };

/** Horizontal elevation coordinate of a plan point. */
function horiz(view: ElevView, p: Vec2): number {
  const r = RIGHT3[view];
  return r[0] * p[0] + r[2] * p[1];
}

/** Element kinds that are inside the building and never seen in an elevation. */
const HIDDEN_KINDS = new Set(['ceiling']);

interface WallFace { wall: Wall; u0: number; u1: number; base: number; top: number; openings: Opening[] }
interface ViewState { x: number; y: number; s: number }
interface Bounds { u0: number; u1: number; v0: number; v1: number }

type Drag =
  | { kind: 'pan'; sx: number; sy: number; view: ViewState }
  | { kind: 'opening'; o: Opening; face: WallFace; origin: Vec2; offset: number; sill: number };

const OPENING_TOOLS: Partial<Record<string, OpeningKind>> = { door: 'door', window: 'window', opening: 'opening', garageDoor: 'garageDoor' };

const NO_EDGES = new Set(['glass', 'wall', 'floor']);
const EDGE_MATERIAL = new THREE.LineBasicMaterial({ color: '#1d1d1b', transparent: true, opacity: 0.45 });

function matColor(doc: Document, id: string | undefined, fallback = '#cccccc') {
  return (id && doc.materials[id]?.color) || fallback;
}

/** Opening rectangle on a wall face, in elevation coordinates. */
function openingRect(f: WallFace, o: { offset: number; width: number; sill: number; height: number }) {
  const L = Math.hypot(f.wall.end[0] - f.wall.start[0], f.wall.end[1] - f.wall.start[1]);
  const k = (f.u1 - f.u0) / L; // elevation units per metre along the wall (±1 or less)
  const uc = f.u0 + o.offset * k;
  const hw = (o.width / 2) * Math.abs(k);
  return { x0: uc - hw, x1: uc + hw, y0: f.base + o.sill, y1: f.base + o.sill + o.height, k, L };
}

const ElevMesh = memo(function ElevMesh({ entry, material }: { entry: SceneEntry; material: THREE.Material }) {
  const geometry = useMemo(() => buildGeometry(entry.element), [entry.rev]); // eslint-disable-line react-hooks/exhaustive-deps
  // Walls are built from pieces around each opening; their internal seams
  // would read as false lines, so walls rely on shading (frames, slabs and
  // roofs keep their outlines).
  const edges = useMemo(() => (NO_EDGES.has(entry.element.kind) ? null : new THREE.EdgesGeometry(geometry, 25)), [geometry, entry.element.kind]);
  useEffect(() => () => { geometry.dispose(); edges?.dispose(); }, [geometry, edges]);
  return (
    <group>
      <mesh geometry={geometry} material={material} userData={{ entry }} />
      {edges && <lineSegments geometry={edges} material={EDGE_MATERIAL} raycast={() => null} />}
    </group>
  );
});

interface ThreeRefs { camera: THREE.OrthographicCamera; scene: THREE.Scene }

/** Keeps the orthographic camera in sync with the pan/zoom state. */
function ElevationCamera({ view, vs, refs }: { view: ElevView; vs: ViewState; refs: React.RefObject<ThreeRefs | null> }) {
  const { camera, scene, size, invalidate } = useThree();
  useLayoutEffect(() => {
    const cam = camera as THREE.OrthographicCamera;
    const r = RIGHT3[view], d = DIR3[view];
    const D = 500; // far in front of anything a house could contain
    cam.left = -size.width / 2; cam.right = size.width / 2;
    cam.top = size.height / 2; cam.bottom = -size.height / 2;
    cam.zoom = vs.s; cam.near = 1; cam.far = 2 * D;
    cam.position.set(r[0] * vs.x + d[0] * D, vs.y, r[2] * vs.x + d[2] * D);
    cam.up.set(0, 1, 0);
    cam.lookAt(cam.position.x - d[0], vs.y, cam.position.z - d[2]);
    cam.updateProjectionMatrix();
    cam.updateMatrixWorld();
    refs.current = { camera: cam, scene };
    invalidate();
  });
  return null;
}

export function ElevationView({ view }: { view: ElevView }) {
  const doc = useProject((s) => s.snapshot?.document);
  const scene = useProject((s) => s.scene);
  const sceneVersion = useProject((s) => s.sceneVersion);
  useAssetTextures((s) => s.version); // re-render when an imported texture has loaded
  const run = useProject((s) => s.run);
  const { tool, selection, select, snapGrid } = useEditor();
  const unit = doc?.settings.displayUnit ?? 'meters';
  const grid = doc?.settings.gridSize ?? 0.1;

  const boxRef = useRef<HTMLDivElement>(null);
  const three = useRef<ThreeRefs | null>(null);
  const [size, setSize] = useState({ w: 0, h: 0 }) // until measured; fitting waits for the real size;
  const [vs, setVs] = useState<ViewState>({ x: 0, y: 3, s: 40 });
  const [drag, setDrag] = useState<Drag | null>(null);
  const [hover, setHover] = useState<{ p: Vec2; cx: number; cy: number } | null>(null);
  const fitted = useRef<string | null>(null);
  const pool = useMemo(() => new MaterialPool(), []);
  useEffect(() => () => pool.dispose(), [pool]);
  // Free materials the last render no longer used (e.g. after recolouring).
  useEffect(() => pool.evictUnused());

  useLayoutEffect(() => {
    const el = boxRef.current;
    if (!el) return;
    const ro = new ResizeObserver(([e]) => setSize({ w: e.contentRect.width, h: e.contentRect.height }));
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  const visibleLevels = useMemo(() => new Set(doc ? doc.levels.filter((l) => l.visible).map((l) => l.id) : []), [doc]);
  const entries = useMemo(
    () => Array.from(scene.values()).filter((e) => visibleLevels.has(e.element.level) && !HIDDEN_KINDS.has(e.element.kind)),
    [scene, sceneVersion, visibleLevels], // eslint-disable-line react-hooks/exhaustive-deps
  );

  /** Wall faces (for opening placement and dragging), keyed by wall id. */
  const faces = useMemo(() => {
    const out = new Map<string, WallFace>();
    if (!doc) return out;
    const byWall = new Map<string, Opening[]>();
    for (const o of Object.values(doc.openings)) byWall.set(o.wall, [...(byWall.get(o.wall) ?? []), o]);
    for (const level of doc.levels) {
      if (!visibleLevels.has(level.id)) continue;
      for (const w of Object.values(doc.walls)) {
        if (w.level !== level.id) continue;
        const u0 = horiz(view, w.start), u1 = horiz(view, w.end);
        if (Math.abs(u1 - u0) < 0.02) continue; // seen edge-on
        out.set(w.id, { wall: w, u0, u1, base: level.elevation, top: level.elevation + (w.height ?? level.height), openings: byWall.get(w.id) ?? [] });
      }
    }
    return out;
  }, [doc, view, visibleLevels]);

  const bounds = useMemo((): Bounds | null => {
    const r = RIGHT3[view];
    let b: Bounds | null = null;
    for (const { element } of entries) {
      const P = element.mesh.positions;
      for (let i = 0; i < P.length; i += 3) {
        const u = r[0] * P[i] + r[2] * P[i + 2], v = P[i + 1];
        if (!b) b = { u0: u, u1: u, v0: v, v1: v };
        else {
          if (u < b.u0) b.u0 = u; else if (u > b.u1) b.u1 = u;
          if (v < b.v0) b.v0 = v; else if (v > b.v1) b.v1 = v;
        }
      }
    }
    return b;
  }, [entries, view]);

  const fit = useCallback(() => {
    if (!bounds) {
      setVs({ x: 0, y: 3, s: Math.min(size.w / 16, size.h / 10) || 40 });
      return;
    }
    const w = bounds.u1 - bounds.u0, h = bounds.v1 - Math.min(0, bounds.v0);
    const s = Math.min(size.w / Math.max(w + 3, 4), size.h / Math.max(h + 2.5, 4));
    setVs({ x: (bounds.u0 + bounds.u1) / 2, y: (Math.min(0, bounds.v0) + bounds.v1) / 2, s: Math.max(5, Math.min(400, s)) });
  }, [bounds, size]);

  useEffect(() => {
    if (size.w > 100 && fitted.current !== view) {
      fitted.current = view;
      fit();
    }
  }, [size, view, fit]);
  useEffect(() => {
    const onFit = () => fit();
    window.addEventListener('hds:fit-plan', onFit);
    return () => window.removeEventListener('hds:fit-plan', onFit);
  }, [fit]);

  const toWorld = (cx: number, cy: number): Vec2 => {
    const r = boxRef.current!.getBoundingClientRect();
    return [(cx - r.left - size.w / 2) / vs.s + vs.x, vs.y - (cy - r.top - size.h / 2) / vs.s];
  };
  const snap = (x: number) => (snapGrid ? Math.round(x / grid) * grid : x);

  /** Raycast: the front-most scene element under the cursor. */
  const rayHit = (cx: number, cy: number) => {
    const t = three.current, box = boxRef.current;
    if (!t || !box) return null;
    const r = box.getBoundingClientRect();
    const ndc = new THREE.Vector2(((cx - r.left) / r.width) * 2 - 1, -((cy - r.top) / r.height) * 2 + 1);
    const ray = new THREE.Raycaster();
    ray.setFromCamera(ndc, t.camera);
    const hit = ray.intersectObjects(t.scene.children, true).find((h) => h.object.userData.entry);
    return hit ? (hit.object.userData.entry as SceneEntry).element : null;
  };

  /** The front-most wall face under the cursor and the opening hit, if any. */
  const pick = (cx: number, cy: number, p: Vec2): { face: WallFace; opening: Opening | null } | null => {
    const el = rayHit(cx, cy);
    if (!el || !doc) return null;
    if (el.kind === 'wall') {
      const face = faces.get(el.entity);
      if (!face) return null;
      const o = face.openings.find((o) => {
        const q = openingRect(face, o);
        return p[0] >= q.x0 && p[0] <= q.x1 && p[1] >= q.y0 && p[1] <= q.y1;
      });
      return { face, opening: o ?? null };
    }
    if (el.kind === 'frame' || el.kind === 'glass' || el.kind === 'doorLeaf') {
      const o = doc.openings[el.entity];
      const face = o && faces.get(o.wall);
      return face ? { face, opening: o } : null;
    }
    return null; // a roof, railing or balcony is in front
  };

  const openingTool = OPENING_TOOLS[tool];

  /** Where a new opening would go for the current tool and cursor. */
  const placement = useMemo(() => {
    if (!openingTool || !hover || !doc || drag) return null;
    const hit = pick(hover.cx, hover.cy, hover.p);
    if (!hit || hit.opening) return null;
    const f = hit.face;
    const L = Math.hypot(f.wall.end[0] - f.wall.start[0], f.wall.end[1] - f.wall.start[1]);
    const width = OPENING_WIDTH[openingTool];
    if (width > L) return null;
    const k = (f.u1 - f.u0) / L;
    const offset = Math.min(Math.max(snap((hover.p[0] - f.u0) / k), width / 2), L - width / 2);
    const height = openingTool === 'window' ? 1.2 : openingTool === 'garageDoor' ? 2.2 : 2.1;
    const wallH = f.top - f.base;
    const sill = openingTool === 'window' ? Math.min(Math.max(snap(hover.p[1] - f.base - height / 2), 0.1), Math.max(0, wallH - height - 0.05)) : 0;
    return { face: f, offset, width, height, sill };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [openingTool, hover, faces, doc, drag, snapGrid, grid, vs]);

  const onPointerDown = (e: React.PointerEvent) => {
    (e.target as Element).setPointerCapture?.(e.pointerId);
    const p = toWorld(e.clientX, e.clientY);
    if (e.button === 1 || e.button === 2 || tool === 'pan') {
      setDrag({ kind: 'pan', sx: e.clientX, sy: e.clientY, view: vs });
      return;
    }
    if (e.button !== 0) return;
    if (openingTool) {
      if (placement) {
        void run({
          type: 'addOpening', wall: placement.face.wall.id, kind: openingTool, offset: placement.offset,
          width: null, height: null, sill: openingTool === 'window' ? placement.sill : null,
        });
      }
      return;
    }
    const front = rayHit(e.clientX, e.clientY);
    if (front && (front.kind === 'furniture' || front.kind === 'lampGlow' || front.kind === 'fence' || front.kind === 'structure')) {
      select({ type: front.kind === 'lampGlow' ? 'furniture' : front.kind, id: front.entity });
      return;
    }
    const hit = pick(e.clientX, e.clientY, p);
    if (hit?.opening) {
      select({ type: 'opening', id: hit.opening.id });
      setDrag({ kind: 'opening', o: hit.opening, face: hit.face, origin: p, offset: hit.opening.offset, sill: hit.opening.sill });
    } else if (hit) {
      select({ type: 'wall', id: hit.face.wall.id });
    } else {
      select(null);
      setDrag({ kind: 'pan', sx: e.clientX, sy: e.clientY, view: vs });
    }
  };

  const onPointerMove = (e: React.PointerEvent) => {
    if (!boxRef.current) return;
    const p = toWorld(e.clientX, e.clientY);
    setHover({ p, cx: e.clientX, cy: e.clientY });
    if (drag?.kind === 'pan') {
      setVs({ ...drag.view, x: drag.view.x - (e.clientX - drag.sx) / vs.s, y: drag.view.y + (e.clientY - drag.sy) / vs.s });
    } else if (drag?.kind === 'opening') {
      const r = openingRect(drag.face, drag.o);
      const offset = Math.min(Math.max(snap(drag.o.offset + (p[0] - drag.origin[0]) / r.k), drag.o.width / 2), r.L - drag.o.width / 2);
      const movable = drag.o.kind === 'window';
      const maxSill = Math.max(0, drag.face.top - drag.face.base - drag.o.height);
      const sill = movable ? Math.min(Math.max(snap(drag.o.sill + p[1] - drag.origin[1]), 0), maxSill) : drag.o.sill;
      setDrag({ ...drag, offset, sill });
      useEditor.getState().set({ measure: `Offset ${formatLength(offset, unit)}${movable ? ` · sill ${formatLength(sill, unit)}` : ''}` });
    }
  };

  const onPointerUp = () => {
    const d = drag;
    setDrag(null);
    if (d?.kind === 'opening') {
      useEditor.getState().set({ measure: null });
      const patch: { offset?: number; sill?: number } = {};
      if (Math.abs(d.offset - d.o.offset) > 1e-6) patch.offset = d.offset;
      if (Math.abs(d.sill - d.o.sill) > 1e-6) patch.sill = d.sill;
      if (Object.keys(patch).length) void run({ type: 'updateOpening', id: d.o.id, patch });
    }
  };

  const onWheel = (e: React.WheelEvent) => {
    const before = toWorld(e.clientX, e.clientY);
    const r = boxRef.current!.getBoundingClientRect();
    const s = Math.max(5, Math.min(800, vs.s * Math.exp(-e.deltaY * (e.ctrlKey ? 0.01 : 0.0015))));
    const mx = e.clientX - r.left - size.w / 2, my = e.clientY - r.top - size.h / 2;
    setVs({ s, x: before[0] - mx / s, y: before[1] + my / s });
  };

  const isSelected = (el: SceneEntry['element']) => !!selection && selection.type !== 'room' && selection.id === el.entity;

  if (!doc) return null;
  const px = 1 / vs.s;
  const frameColor = matColor(doc, doc.settings.windowFrameMaterial, '#333333');
  const doorColor = matColor(doc, doc.settings.doorMaterial, '#7a5230');
  const x0 = vs.x - size.w / 2 / vs.s, x1 = vs.x + size.w / 2 / vs.s;
  const toScreen = (u: number, v: number): Vec2 => [(u - vs.x) * vs.s + size.w / 2, size.h / 2 - (v - vs.y) * vs.s];

  /** Schematic opening (placement preview and drag ghost). */
  const ghostOpening = (f: WallFace, o: { kind: OpeningKind; offset: number; width: number; sill: number; height: number }, key: string) => {
    const r = openingRect(f, o);
    const w = r.x1 - r.x0, h = r.y1 - r.y0;
    const fr = Math.min(0.05, w / 4);
    return (
      <g key={key} opacity={0.75}>
        {o.kind === 'window' && (
          <>
            <rect x={r.x0} y={r.y0} width={w} height={h} fill={frameColor} />
            <rect x={r.x0 + fr} y={r.y0 + fr} width={w - 2 * fr} height={h - 2 * fr} fill="#a9c6d6" />
          </>
        )}
        {(o.kind === 'door' || o.kind === 'garageDoor') && <rect x={r.x0} y={r.y0} width={w} height={h} fill={doorColor} />}
        {o.kind === 'opening' && <rect x={r.x0} y={r.y0} width={w} height={h} fill="#3b3a38" />}
        <rect x={r.x0} y={r.y0} width={w} height={h} fill="none" stroke="var(--accent)" strokeWidth={2 * px} />
      </g>
    );
  };

  const selOpening = selection?.type === 'opening' ? doc.openings[selection.id] : undefined;
  const selFace = selOpening ? faces.get(selOpening.wall) : undefined;
  const selWall = selection?.type === 'wall' ? faces.get(selection.id) : undefined;
  const cursor = drag?.kind === 'pan' || tool === 'pan' ? 'grab' : openingTool ? 'crosshair' : 'default';
  // Level lines run beside the building, not across it.
  const levelSpans: [number, number][] = bounds ? [[x0, bounds.u0 - 0.4], [bounds.u1 + 0.4, x1]] : [[x0, x1]];

  return (
    <div ref={boxRef} className="relative h-full w-full select-none overflow-hidden" style={{ background: 'linear-gradient(#eef3f6, var(--canvas))' }}>
      <Canvas
        orthographic
        frameloop="demand"
        dpr={[1, 2]}
        camera={{ manual: true, position: [0, 3, 500], zoom: 40 }}
        gl={{ antialias: true, alpha: true, toneMapping: THREE.ACESFilmicToneMapping }}
        style={{ position: 'absolute', inset: 0, pointerEvents: 'none' }}
      >
        <ElevationCamera view={view} vs={vs} refs={three} />
        <hemisphereLight args={['#f4f7ff', '#9a8f80', 1.1]} />
        <directionalLight
          position={[DIR3[view][0] * 10 - RIGHT3[view][0] * 6, 12, DIR3[view][2] * 10 - RIGHT3[view][2] * 6]}
          intensity={1.8}
        />
        {entries.map((entry) => {
          const el = entry.element;
          const mat = pool.get(doc.materials[el.material], el.color, isSelected(el), el.kind === 'lampGlow');
          return <ElevMesh key={el.key} entry={entry} material={mat} />;
        })}
      </Canvas>
      <svg
        data-testid="elevation-view"
        className="absolute inset-0 h-full w-full touch-none"
        style={{ cursor }}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
        onPointerLeave={() => setHover(null)}
        onWheel={onWheel}
        onContextMenu={(e) => e.preventDefault()}
      >
        <g transform={`translate(${size.w / 2} ${size.h / 2}) scale(${vs.s} ${-vs.s}) translate(${-vs.x} ${-vs.y})`}>
          <rect x={x0} y={-50} width={x1 - x0} height={50} fill="#e5e0d6" />
          <line x1={x0} x2={x1} y1={0} y2={0} stroke="#8b857a" strokeWidth={2 * px} />
          {doc.levels.slice(1).map((l) => levelSpans.map(([a, b], i) => b > a && (
            <line key={`${l.id}${i}`} x1={a} x2={b} y1={l.elevation} y2={l.elevation} stroke="var(--dim)" strokeWidth={px} strokeDasharray={`${6 * px} ${4 * px}`} opacity={0.7} />
          )))}
          {selWall && (
            <rect x={Math.min(selWall.u0, selWall.u1)} y={selWall.base} width={Math.abs(selWall.u1 - selWall.u0)} height={selWall.top - selWall.base}
              fill="none" stroke="var(--accent)" strokeWidth={2.5 * px} />
          )}
          {selOpening && selFace && !(drag?.kind === 'opening') && (() => {
            const r = openingRect(selFace, selOpening);
            return <rect x={r.x0} y={r.y0} width={r.x1 - r.x0} height={r.y1 - r.y0} fill="none" stroke="var(--accent)" strokeWidth={2.5 * px} />;
          })()}
          {drag?.kind === 'opening' && ghostOpening(drag.face, { ...drag.o, offset: drag.offset, sill: drag.sill }, 'drag')}
          {placement && ghostOpening(placement.face, { kind: openingTool!, ...placement }, 'preview')}
        </g>
        {/* Screen-space labels. */}
        <g fontFamily="var(--font)" fontSize={11} className="pointer-events-none">
          {doc.levels.map((l) => {
            const [, y] = toScreen(0, l.elevation);
            return (
              <text key={l.id} x={10} y={y - 4} fill="var(--muted)">
                {l.name} · {formatLength(l.elevation, unit)}
              </text>
            );
          })}
          {bounds && (() => {
            const [ax, ay] = toScreen(bounds.u0, 0);
            const [bx] = toScreen(bounds.u1, 0);
            const [, ty] = toScreen(0, bounds.v1);
            const y = ay + 22;
            return (
              <g stroke="var(--dim)" fill="var(--dim)">
                <line x1={ax} x2={bx} y1={y} y2={y} />
                <line x1={ax} x2={ax} y1={y - 5} y2={y + 5} />
                <line x1={bx} x2={bx} y1={y - 5} y2={y + 5} />
                <text x={(ax + bx) / 2} y={y + 15} textAnchor="middle" stroke="none">{formatLength(bounds.u1 - bounds.u0, unit)}</text>
                <line x1={bx + 18} x2={bx + 18} y1={ay} y2={ty} />
                <line x1={bx + 13} x2={bx + 23} y1={ty} y2={ty} />
                <line x1={bx + 13} x2={bx + 23} y1={ay} y2={ay} />
                <text x={bx + 26} y={(ay + ty) / 2} stroke="none" dominantBaseline="middle">{formatLength(bounds.v1, unit)}</text>
              </g>
            );
          })()}
          {!bounds && (
            <text x={size.w / 2} y={size.h / 2} textAnchor="middle" fill="var(--muted)" fontSize={13}>
              Draw walls in the plan view to see the {view} elevation.
            </text>
          )}
        </g>
      </svg>
    </div>
  );
}
