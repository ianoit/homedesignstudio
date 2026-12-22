/**
 * Exterior elevation editor (front / back / left / right).
 *
 * Walls and openings come from the document, so they stay editable here:
 * drag a window/door to move it along the wall (and windows up/down), click a
 * wall with an opening tool to insert one at that spot. Roofs, balconies,
 * railings and columns are drawn from the generated 3D meshes, so the
 * elevation always matches the 3D model exactly. Floor slab edges show
 * between storeys.
 */
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import type { Document, Opening, OpeningKind, Vec2, Wall } from '../../types/model';
import { useEditor, type PlanView } from '../../stores/editor';
import { useProject } from '../../stores/project';
import { formatLength } from '../../lib/units';
import { OPENING_WIDTH } from './PlanEditor';

type ElevView = Exclude<PlanView, 'plan'>;

/** Plan direction pointing from the building towards the viewer. */
const VIEW_DIR: Record<ElevView, Vec2> = { front: [0, 1], back: [0, -1], left: [-1, 0], right: [1, 0] };

/** Horizontal elevation coordinate (left → right as seen by the viewer). */
function horiz(view: ElevView, p: Vec2): number {
  switch (view) {
    case 'front': return p[0];
    case 'back': return -p[0];
    case 'left': return p[1];
    case 'right': return -p[1];
  }
}
const depthOf = (view: ElevView, p: Vec2) => p[0] * VIEW_DIR[view][0] + p[1] * VIEW_DIR[view][1];

interface WallFace {
  wall: Wall; u0: number; u1: number; base: number; top: number; depth: number; fill: string; openings: Opening[];
}
interface Tri { pts: [number, number][]; depth: number; fill: string }
type Prim = { t: 'wall'; f: WallFace } | { t: 'tri'; tri: Tri };

interface ViewState { x: number; y: number; s: number }

type Drag =
  | { kind: 'pan'; sx: number; sy: number; view: ViewState }
  | { kind: 'opening'; o: Opening; face: WallFace; origin: Vec2; offset: number; sill: number };

const OPENING_TOOLS: Partial<Record<string, OpeningKind>> = { door: 'door', window: 'window', opening: 'opening', garageDoor: 'garageDoor' };

function shade(hex: string, f: number): string {
  const m = /^#?([0-9a-f]{6})$/i.exec(hex);
  if (!m) return hex;
  const n = parseInt(m[1], 16);
  const c = (v: number) => Math.max(0, Math.min(255, Math.round(v * f)));
  return `rgb(${c((n >> 16) & 255)} ${c((n >> 8) & 255)} ${c(n & 255)})`;
}

function matColor(doc: Document, id: string | undefined, fallback = '#cccccc') {
  return (id && doc.materials[id]?.color) || fallback;
}

export function ElevationView({ view }: { view: ElevView }) {
  const doc = useProject((s) => s.snapshot?.document);
  const scene = useProject((s) => s.scene);
  const sceneVersion = useProject((s) => s.sceneVersion);
  const run = useProject((s) => s.run);
  const { tool, selection, select, snapGrid } = useEditor();
  const unit = doc?.settings.displayUnit ?? 'meters';
  const grid = doc?.settings.gridSize ?? 0.1;

  const svgRef = useRef<SVGSVGElement>(null);
  const [size, setSize] = useState({ w: 800, h: 600 });
  const [vs, setVs] = useState<ViewState>({ x: 0, y: 3, s: 40 });
  const [drag, setDrag] = useState<Drag | null>(null);
  const [hover, setHover] = useState<Vec2 | null>(null);
  const fitted = useRef<string | null>(null);

  useLayoutEffect(() => {
    const el = svgRef.current;
    if (!el) return;
    const ro = new ResizeObserver(([e]) => setSize({ w: e.contentRect.width, h: e.contentRect.height }));
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  const visibleLevels = useMemo(() => (doc ? doc.levels.filter((l) => l.visible) : []), [doc]);

  // ---- Build painter-sorted primitives ----
  const { prims, bounds } = useMemo(() => {
    const prims: Prim[] = [];
    if (!doc) return { prims, bounds: null };
    const vd = VIEW_DIR[view];
    const levelIds = new Set(visibleLevels.map((l) => l.id));
    const byWall = new Map<string, Opening[]>();
    for (const o of Object.values(doc.openings)) byWall.set(o.wall, [...(byWall.get(o.wall) ?? []), o]);
    for (const level of visibleLevels) {
      for (const w of Object.values(doc.walls)) {
        if (w.level !== level.id) continue;
        const u0 = horiz(view, w.start), u1 = horiz(view, w.end);
        if (Math.abs(u1 - u0) < 0.02) continue; // seen edge-on
        const L = Math.hypot(w.end[0] - w.start[0], w.end[1] - w.start[1]);
        const d: Vec2 = [(w.end[0] - w.start[0]) / L, (w.end[1] - w.start[1]) / L];
        // Right face normal = perp(d) = (-dy, dx); the left face points the other way.
        const rightFaces = -d[1] * vd[0] + d[0] * vd[1] > 0;
        const faceKey = `wall:${w.id}:${rightFaces ? 'right' : 'left'}`;
        const mat = scene.get(faceKey)?.element.material ?? w.exteriorMaterial ?? doc.settings.defaultExteriorMaterial;
        prims.push({
          t: 'wall',
          f: {
            wall: w, u0, u1, base: level.elevation, top: level.elevation + (w.height ?? level.height),
            depth: depthOf(view, [(w.start[0] + w.end[0]) / 2, (w.start[1] + w.end[1]) / 2]),
            fill: matColor(doc, mat), openings: byWall.get(w.id) ?? [],
          },
        });
      }
    }
    // Mesh-derived parts (roofs, balconies, railings, columns).
    const v3: [number, number, number] = [vd[0], 0, vd[1]];
    for (const { element: el } of scene.values()) {
      if (!['roof', 'balcony', 'railing', 'column', 'slab'].includes(el.kind) || !levelIds.has(el.level)) continue;
      const P = el.mesh.positions, I = el.mesh.indices;
      const base = matColor(doc, el.material, '#888888');
      for (let i = 0; i < I.length; i += 3) {
        const a = I[i] * 3, b = I[i + 1] * 3, c = I[i + 2] * 3;
        const e1 = [P[b] - P[a], P[b + 1] - P[a + 1], P[b + 2] - P[a + 2]];
        const e2 = [P[c] - P[a], P[c + 1] - P[a + 1], P[c + 2] - P[a + 2]];
        const n = [e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]];
        const nl = Math.hypot(n[0], n[1], n[2]);
        if (nl < 1e-12) continue;
        const facing = (n[0] * v3[0] + n[1] * v3[1] + n[2] * v3[2]) / nl;
        if (facing <= 0.02) continue; // back-facing or edge-on
        const pts = [a, b, c].map((k) => [horiz(view, [P[k], P[k + 2]]), P[k + 1]] as [number, number]);
        const depth = Math.max(...[a, b, c].map((k) => depthOf(view, [P[k], P[k + 2]])));
        // Simple lighting: faces turned up read lighter, steep faces darker.
        const f = 0.72 + 0.28 * facing + 0.12 * (n[1] / nl);
        prims.push({ t: 'tri', tri: { pts, depth, fill: shade(base, f) } });
      }
    }
    prims.sort((p, q) => (p.t === 'wall' ? p.f.depth : p.tri.depth) - (q.t === 'wall' ? q.f.depth : q.tri.depth));
    let bounds: { u0: number; u1: number; v0: number; v1: number } | null = null;
    const grow = (u: number, v: number) => {
      bounds = bounds
        ? { u0: Math.min(bounds.u0, u), u1: Math.max(bounds.u1, u), v0: Math.min(bounds.v0, v), v1: Math.max(bounds.v1, v) }
        : { u0: u, u1: u, v0: v, v1: v };
    };
    for (const p of prims) {
      if (p.t === 'wall') { grow(p.f.u0, p.f.base); grow(p.f.u1, p.f.top); } else for (const [u, v] of p.tri.pts) grow(u, v);
    }
    return { prims, bounds: bounds as { u0: number; u1: number; v0: number; v1: number } | null };
    // sceneVersion: the scene map is mutated in place.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [doc, view, visibleLevels, scene, sceneVersion]);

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
    const r = svgRef.current!.getBoundingClientRect();
    return [(cx - r.left - size.w / 2) / vs.s + vs.x, vs.y - (cy - r.top - size.h / 2) / vs.s];
  };
  const snap = (x: number) => (snapGrid ? Math.round(x / grid) * grid : x);

  /** Opening geometry on a face, in elevation coordinates. */
  const openingRect = (f: WallFace, o: { offset: number; width: number; sill: number; height: number }) => {
    const L = Math.hypot(f.wall.end[0] - f.wall.start[0], f.wall.end[1] - f.wall.start[1]);
    const k = (f.u1 - f.u0) / L; // elevation units per metre along the wall
    const uc = f.u0 + o.offset * k;
    const hw = (o.width / 2) * Math.abs(k);
    return { x0: uc - hw, x1: uc + hw, y0: f.base + o.sill, y1: f.base + o.sill + o.height, k, L };
  };

  /** Front-most wall face under a point, and the opening hit on it (if any). */
  const pick = (p: Vec2) => {
    for (let i = prims.length - 1; i >= 0; i--) {
      const pr = prims[i];
      if (pr.t === 'tri') {
        if (pointInTri(p, pr.tri.pts)) return null; // something (roof, railing) is in front
        continue;
      }
      const f = pr.f;
      const [a, b] = f.u0 < f.u1 ? [f.u0, f.u1] : [f.u1, f.u0];
      if (p[0] < a || p[0] > b || p[1] < f.base || p[1] > f.top) continue;
      const o = f.openings.find((o) => {
        const r = openingRect(f, o);
        return p[0] >= r.x0 && p[0] <= r.x1 && p[1] >= r.y0 && p[1] <= r.y1;
      });
      return { face: f, opening: o ?? null };
    }
    return null;
  };

  const openingTool = OPENING_TOOLS[tool];

  /** Where a new opening would go for the current tool and cursor. */
  const placement = useMemo(() => {
    if (!openingTool || !hover || !doc || drag) return null;
    const hit = pick(hover);
    if (!hit) return null;
    const f = hit.face;
    const L = Math.hypot(f.wall.end[0] - f.wall.start[0], f.wall.end[1] - f.wall.start[1]);
    const width = OPENING_WIDTH[openingTool];
    if (width > L) return null;
    const k = (f.u1 - f.u0) / L;
    const offset = Math.min(Math.max(snap((hover[0] - f.u0) / k), width / 2), L - width / 2);
    const height = openingTool === 'window' ? 1.2 : openingTool === 'garageDoor' ? 2.2 : 2.1;
    const wallH = f.top - f.base;
    const sill = openingTool === 'window' ? Math.min(Math.max(snap(hover[1] - f.base - height / 2), 0.1), Math.max(0, wallH - height - 0.05)) : 0;
    return { face: f, offset, width, height, sill };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [openingTool, hover, prims, doc, drag, snapGrid, grid]);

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
    const hit = pick(p);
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
    if (!svgRef.current) return;
    const p = toWorld(e.clientX, e.clientY);
    setHover(p);
    if (drag?.kind === 'pan') {
      setVs({ ...drag.view, x: drag.view.x - (e.clientX - drag.sx) / vs.s, y: drag.view.y + (e.clientY - drag.sy) / vs.s });
    } else if (drag?.kind === 'opening') {
      const r = openingRect(drag.face, drag.o);
      const L = r.L;
      const offset = Math.min(Math.max(snap(drag.o.offset + (p[0] - drag.origin[0]) / r.k), drag.o.width / 2), L - drag.o.width / 2);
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
    const r = svgRef.current!.getBoundingClientRect();
    const s = Math.max(5, Math.min(800, vs.s * Math.exp(-e.deltaY * (e.ctrlKey ? 0.01 : 0.0015))));
    const mx = e.clientX - r.left - size.w / 2, my = e.clientY - r.top - size.h / 2;
    setVs({ s, x: before[0] - mx / s, y: before[1] + my / s });
  };

  if (!doc) return null;
  const px = 1 / vs.s;
  const frameColor = matColor(doc, doc.settings.windowFrameMaterial, '#333333');
  const doorColor = matColor(doc, doc.settings.doorMaterial, '#7a5230');
  const x0 = vs.x - size.w / 2 / vs.s, x1 = vs.x + size.w / 2 / vs.s;
  const toScreen = (u: number, v: number): Vec2 => [(u - vs.x) * vs.s + size.w / 2, size.h / 2 - (v - vs.y) * vs.s];

  const drawOpening = (f: WallFace, o: Opening, key: string, ghost = false) => {
    const moving = drag?.kind === 'opening' && drag.o.id === o.id ? drag : null;
    const r = openingRect(f, moving ? { ...o, offset: moving.offset, sill: moving.sill } : o);
    const sel = selection?.type === 'opening' && selection.id === o.id;
    const w = r.x1 - r.x0, h = r.y1 - r.y0;
    const fr = Math.min(0.05, w / 4);
    const stroke = sel || ghost ? 'var(--accent)' : frameColor;
    return (
      <g key={key} opacity={ghost ? 0.7 : 1}>
        {o.kind === 'window' && (
          <>
            <rect x={r.x0} y={r.y0} width={w} height={h} fill={frameColor} />
            <rect x={r.x0 + fr} y={r.y0 + fr} width={w - 2 * fr} height={h - 2 * fr} fill="#a9c6d6" />
            <line x1={r.x0 + fr} y1={r.y1 - fr} x2={r.x0 + w * 0.45} y2={r.y0 + fr} stroke="white" strokeOpacity={0.5} strokeWidth={2 * px} />
          </>
        )}
        {o.kind === 'door' && (
          <>
            <rect x={r.x0} y={r.y0} width={w} height={h} fill={doorColor} />
            <circle cx={r.x1 - 0.12} cy={r.y0 + 1.0} r={0.03} fill="#d9d9d9" />
          </>
        )}
        {o.kind === 'garageDoor' && (
          <>
            <rect x={r.x0} y={r.y0} width={w} height={h} fill={doorColor} />
            {Array.from({ length: Math.max(1, Math.round(h / 0.5)) - 1 }, (_, i) => {
              const y = r.y0 + (h / Math.max(1, Math.round(h / 0.5))) * (i + 1);
              return <line key={i} x1={r.x0 + fr} x2={r.x1 - fr} y1={y} y2={y} stroke="black" strokeOpacity={0.35} strokeWidth={1.5 * px} />;
            })}
          </>
        )}
        {o.kind === 'opening' && <rect x={r.x0} y={r.y0} width={w} height={h} fill="#3b3a38" />}
        <rect x={r.x0} y={r.y0} width={w} height={h} fill="none" stroke={stroke} strokeWidth={(sel ? 2.5 : 1) * px} />
      </g>
    );
  };

  const cursor = drag?.kind === 'pan' || tool === 'pan' ? 'grab' : openingTool ? 'crosshair' : 'default';
  const sel = selection?.type === 'wall' ? selection.id : null;

  return (
    <svg
      ref={svgRef}
      data-testid="elevation-view"
      className="h-full w-full select-none bg-[var(--canvas)] touch-none"
      style={{ cursor }}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={onPointerUp}
      onPointerLeave={() => setHover(null)}
      onWheel={onWheel}
      onContextMenu={(e) => e.preventDefault()}
    >
      <defs>
        <linearGradient id="elev-sky" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#eef3f6" />
          <stop offset="1" stopColor="var(--canvas)" />
        </linearGradient>
      </defs>
      <rect width={size.w} height={size.h} fill="url(#elev-sky)" />
      <g transform={`translate(${size.w / 2} ${size.h / 2}) scale(${vs.s} ${-vs.s}) translate(${-vs.x} ${-vs.y})`}>
        <rect x={x0} y={-50} width={x1 - x0} height={50} fill="#e5e0d6" />
        <line x1={x0} x2={x1} y1={0} y2={0} stroke="#8b857a" strokeWidth={2 * px} />
        {doc.levels.slice(1).map((l) => (
          <line key={l.id} x1={x0} x2={x1} y1={l.elevation} y2={l.elevation} stroke="var(--dim)" strokeWidth={px} strokeDasharray={`${6 * px} ${4 * px}`} opacity={0.6} />
        ))}
        {prims.map((p, i) => {
          if (p.t === 'tri') {
            const pts = p.tri.pts.map((q) => q.join(',')).join(' ');
            return <polygon key={i} points={pts} fill={p.tri.fill} stroke={p.tri.fill} strokeWidth={0.6 * px} strokeLinejoin="round" />;
          }
          const f = p.f;
          const [a, b] = f.u0 < f.u1 ? [f.u0, f.u1] : [f.u1, f.u0];
          return (
            <g key={i}>
              <rect x={a} y={f.base} width={b - a} height={f.top - f.base} fill={f.fill}
                stroke={sel === f.wall.id ? 'var(--accent)' : 'rgb(0 0 0 / 0.35)'} strokeWidth={(sel === f.wall.id ? 2.5 : 1) * px} />
              {f.openings.map((o) => drawOpening(f, o, o.id))}
            </g>
          );
        })}
        {placement && drawOpening(placement.face, {
          id: 'preview', wall: placement.face.wall.id, kind: openingTool!, offset: placement.offset, width: placement.width,
          height: placement.height, sill: placement.sill, flip: false,
        }, 'preview', true)}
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
  );
}

function pointInTri(p: Vec2, t: [number, number][]): boolean {
  const s = (a: [number, number], b: [number, number]) => (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
  const d1 = s(t[0], t[1]), d2 = s(t[1], t[2]), d3 = s(t[2], t[0]);
  const neg = d1 < 0 || d2 < 0 || d3 < 0, pos = d1 > 0 || d2 > 0 || d3 > 0;
  return !(neg && pos);
}
