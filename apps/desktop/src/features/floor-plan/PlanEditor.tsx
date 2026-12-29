/**
 * 2D floor plan editor. Renders the current level of the shared model and
 * turns pointer input into backend commands. Holds only transient interaction
 * state (previews); all committed geometry comes from the Rust engine.
 */
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import type { Annotation, AnnotationKind, Opening, OpeningKind, PlanItem, Room, Vec2, Wall } from '../../types/model';
import { catalogItem, FURNITURE_MIME, placeableItem, placementPose as poseAt, placePoint, snapToWall, type PlaceKey, type Pose } from '../../lib/furniture';
import { placeFurniture } from '../project/selection';
import { columnOutline, dimensionLine, rectOutline } from '../../lib/shapes';
import { allSelected, elementSet, elementsInBox, isElement, sameSel, type ElementSel } from '../../lib/multiselect';
import { useEditor } from '../../stores/editor';
import { useProject } from '../../stores/project';
import { useCurrentLevel, useLevelRooms, useLevelWalls } from '../../stores/selectors';
import { add, dist, distToSegment, eq, lerp, normalize, pointInPolygon, polygonArea, scale, sub } from '../../lib/vec';
import { nearestWall, snapPoint, snapToGrid, type SnapResult } from '../../lib/snap';
import { formatArea, formatLength } from '../../lib/units';

interface View { x: number; y: number; s: number }

type Drag =
  | { kind: 'pan'; sx: number; sy: number; view: View }
  | { kind: 'node'; from: Vec2; to: Vec2 }
  | { kind: 'moveWalls'; ids: string[]; origin: Vec2; delta: Vec2 }
  | { kind: 'room'; a: Vec2; b: Vec2 }
  | { kind: 'moveItem'; item: { type: 'column' | 'annotation' | 'stair' | 'roof' | 'balcony' | 'structure' | 'fence'; id: string }; origin: Vec2; delta: Vec2 }
  | { kind: 'moveFurniture'; id: string; origin: Vec2; start: Vec2; rot0: number; size: [number, number]; pos: Vec2; rot: number }
  | { kind: 'area'; what: 'roof' | 'balcony' | 'canopy' | 'pergola'; a: Vec2; b: Vec2 }
  | { kind: 'stair'; a: Vec2; b: Vec2 }
  /** Everything selected, moved together. */
  | { kind: 'moveGroup'; els: ElementSel[]; origin: Vec2; delta: Vec2 }
  /** Box selection. */
  | { kind: 'marquee'; a: Vec2; b: Vec2; add: boolean };

export const OPENING_WIDTH: Record<OpeningKind, number> = { door: 0.9, window: 1.2, opening: 1.0, garageDoor: 2.5 };

const AREA_COLOR: Record<string, string> = { roof: '#b4552f', balcony: 'var(--accent)', canopy: '#5b6066', pergola: '#8a6a45' };

const ROOM_FILL: Record<string, string> = {
  generic: '#efe9df', livingRoom: '#f3e6cf', bedroom: '#e3e9f3', bathroom: '#dcefee', kitchen: '#f4e1d6',
  diningRoom: '#f1e8d3', garage: '#e6e6e6', laundry: '#e0ecf0', office: '#e9e4f1', storage: '#ebe7e1', balcony: '#e4efdc',
};

export function PlanEditor() {
  const doc = useProject((s) => s.snapshot?.document);
  const run = useProject((s) => s.run);
  const level = useCurrentLevel();
  const walls = useLevelWalls(level?.id);
  const rooms = useLevelRooms(level?.id);
  const setTool = useEditor((s) => s.setTool);
  const { tool, selection, extra, select, wallKind, snapGrid, snapEndpoints, snapAngle, roofDraw, roofShape, set } = useEditor();
  const unit = doc?.settings.displayUnit ?? 'meters';
  const gridSize = doc?.settings.gridSize ?? 0.1;

  const columns = useMemo(() => (doc && level ? Object.values(doc.columns).filter((c) => c.level === level.id) : []), [doc, level]);
  const annotations = useMemo(() => (doc && level ? Object.values(doc.annotations).filter((a) => a.level === level.id) : []), [doc, level]);
  const roofInfos = useProject((s) => s.snapshot?.roofs);
  const roofs = useMemo(() => (roofInfos ?? []).filter((r) => r.level === level?.id), [roofInfos, level]);
  const balconies = useMemo(() => (doc && level ? Object.values(doc.balconies).filter((b) => b.level === level.id) : []), [doc, level]);
  const balconyKind = useEditor((s) => s.balconyKind);
  const [dimStart, setDimStart] = useState<Vec2 | null>(null);
  const stairInfos = useProject((s) => s.snapshot?.stairs);
  const stairsHere = useMemo(() => (stairInfos ?? []).filter((s) => s.level === level?.id), [stairInfos, level]);
  const stairsArriving = useMemo(() => (stairInfos ?? []).filter((s) => s.topLevel === level?.id), [stairInfos, level]);
  const snapBelow = useEditor((s) => s.snapBelow);
  const itemInfos = useProject((s) => s.snapshot?.items);
  const items = useMemo(() => (itemInfos ?? []).filter((i) => i.level === level?.id), [itemInfos, level]);
  const furnitureKind = useEditor((s) => s.furnitureKind);
  const dragFurniture = useEditor((s) => s.dragFurniture);
  const fenceStyle = useEditor((s) => s.fenceStyle);
  const [fenceChain, setFenceChain] = useState<Vec2[]>([]);
  /** Ghost of the item being dropped from the library. */
  const [dropPose, setDropPose] = useState<Pose | null>(null);

  const below = useMemo(() => {
    if (!doc || !level) return [] as Wall[];
    const idx = doc.levels.findIndex((l) => l.id === level.id);
    if (idx <= 0) return [];
    const lid = doc.levels[idx - 1].id;
    return Object.values(doc.walls).filter((w) => w.level === lid);
  }, [doc, level]);

  const openingsByWall = useMemo(() => {
    const m = new Map<string, Opening[]>();
    if (!doc) return m;
    for (const o of Object.values(doc.openings)) {
      const arr = m.get(o.wall) ?? [];
      arr.push(o);
      m.set(o.wall, arr);
    }
    return m;
  }, [doc]);

  const svgRef = useRef<SVGSVGElement>(null);
  const [size, setSize] = useState({ w: 0, h: 0 }) // until measured; fitting waits for the real size;
  const [view, setView] = useState<View>({ x: 5, y: 4, s: 60 });
  const [chain, setChain] = useState<Vec2[]>([]);
  const [hover, setHover] = useState<SnapResult | null>(null);
  const [drag, setDrag] = useState<Drag | null>(null);
  const [space, setSpace] = useState(false);
  const fitted = useRef(false);

  useLayoutEffect(() => {
    const el = svgRef.current;
    if (!el) return;
    const ro = new ResizeObserver(([e]) => setSize({ w: e.contentRect.width, h: e.contentRect.height }));
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  const toWorld = useCallback(
    (cx: number, cy: number): Vec2 => {
      const r = svgRef.current!.getBoundingClientRect();
      return [(cx - r.left - size.w / 2) / view.s + view.x, (cy - r.top - size.h / 2) / view.s + view.y];
    },
    [size, view],
  );
  const toScreen = useCallback((p: Vec2): Vec2 => [(p[0] - view.x) * view.s + size.w / 2, (p[1] - view.y) * view.s + size.h / 2], [size, view]);

  const fit = useCallback(() => {
    const pts = walls.flatMap((w) => [w.start, w.end]);
    if (pts.length === 0) {
      setView({ x: 5, y: 4, s: Math.min(size.w / 14, size.h / 11) || 60 });
      return;
    }
    const xs = pts.map((p) => p[0]);
    const ys = pts.map((p) => p[1]);
    const [x0, x1, y0, y1] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
    const s = Math.min(size.w / Math.max(x1 - x0 + 3, 4), size.h / Math.max(y1 - y0 + 3, 4));
    setView({ x: (x0 + x1) / 2, y: (y0 + y1) / 2, s: Math.max(8, Math.min(400, s)) });
  }, [walls, size]);

  // Fit once after the first real layout, and when the level changes.
  useEffect(() => {
    if (size.w > 100 && !fitted.current) {
      fitted.current = true;
      fit();
    }
  }, [size, fit]);
  useEffect(() => {
    fitted.current = false;
  }, [level?.id]);
  useEffect(() => {
    const onFit = () => fit();
    window.addEventListener('hds:fit-plan', onFit);
    return () => window.removeEventListener('hds:fit-plan', onFit);
  }, [fit]);

  // Reset transient state when the tool changes.
  useEffect(() => {
    setChain([]);
    setFenceChain([]);
    setDropPose(null);
    setDrag(null);
    setDimStart(null);
    set({ measure: null });
  }, [tool, level?.id, roofDraw, set]);

  // Walls used for snapping: this floor, plus the floor below as an alignment guide.
  const snapWalls = useMemo(() => (snapBelow ? [...walls, ...below] : walls), [walls, below, snapBelow]);
  const snapOpts = { grid: snapGrid, endpoints: snapEndpoints, angle: snapAngle, gridSize, pxPerM: view.s };

  const finishChain = useCallback(() => {
    setChain([]);
    set({ measure: null });
  }, [set]);

  const finishFence = useCallback(
    (pts: Vec2[]) => {
      setFenceChain([]);
      set({ measure: null });
      if (!level || pts.length < 2) return;
      const before = new Set(Object.keys(useProject.getState().snapshot?.document.fences ?? {}));
      void run({ type: 'addFence', level: level.id, points: pts, style: fenceStyle }).then((ok) => {
        const added = ok && Object.keys(useProject.getState().snapshot!.document.fences).find((id) => !before.has(id));
        if (added) select({ type: 'fence', id: added });
      });
    },
    [level, run, fenceStyle, select, set],
  );

  /** Clicking corners of a free roof outline uses the same chain as fences. */
  const outlining = tool === 'roof' && roofDraw === 'outline';
  const finishRoof = useCallback(
    (pts: Vec2[]) => {
      if (!level || pts.length < 3) {
        useProject.getState().notify('A roof outline needs at least three corners.', 'info');
        return;
      }
      setFenceChain([]);
      set({ measure: null });
      const before = new Set(Object.keys(useProject.getState().snapshot?.document.roofs ?? {}));
      void run({ type: 'addRoofOutline', level: level.id, points: pts, shape: roofShape }).then((ok) => {
        const added = ok && Object.keys(useProject.getState().snapshot!.document.roofs).find((id) => !before.has(id));
        if (added) select({ type: 'roof', id: added });
      });
    },
    [level, run, roofShape, select, set],
  );

  /** Where a catalog item goes when dropped at `raw` (snapped to a wall unless Alt is held). */
  const placementPose = useCallback(
    (kind: PlaceKey, raw: Vec2, free: boolean): Pose =>
      poseAt(kind, raw, walls, { free, gridSize: snapGrid ? gridSize : null, minTolerance: 12 / view.s }),
    [walls, snapGrid, gridSize, view.s],
  );

  const place = useCallback((pose: Pose) => level && void placeFurniture(level.id, pose), [level]);

  useEffect(() => {
    const down = (e: KeyboardEvent) => {
      if (e.target instanceof Element && e.target.closest('input,textarea,select')) return;
      if (e.code === 'Space') setSpace(true);
      if (e.key === 'Escape' || e.key === 'Enter') {
        if (dimStart) setDimStart(null);
        else if (fenceChain.length) {
          if (e.key === 'Enter') (outlining ? finishRoof : finishFence)(fenceChain);
          else setFenceChain([]);
        } else if (chain.length) finishChain();
        else if (tool === 'furniture' && e.key === 'Escape') setTool('select');
        else if (drag) setDrag(null);
        else if (e.key === 'Escape') select(null);
      }
    };
    const up = (e: KeyboardEvent) => e.code === 'Space' && setSpace(false);
    window.addEventListener('keydown', down);
    window.addEventListener('keyup', up);
    return () => {
      window.removeEventListener('keydown', down);
      window.removeEventListener('keyup', up);
    };
  }, [chain.length, drag, finishChain, select, dimStart, fenceChain, finishFence, finishRoof, outlining, tool, setTool]);

  const openingTool: OpeningKind | null =
    tool === 'door' ? 'door' : tool === 'window' ? 'window' : tool === 'opening' ? 'opening' : tool === 'garageDoor' ? 'garageDoor' : null;

  const openingPreview = useMemo(() => {
    if (!openingTool || !hover || !doc) return null;
    const hit = nearestWall(hover.point, walls, 18 / view.s);
    if (!hit) return null;
    const w = hit.wall;
    const L = dist(w.start, w.end);
    const width = OPENING_WIDTH[openingTool];
    if (width > L) return null;
    let offset = hit.t * L;
    if (snapGrid) offset = Math.round(offset / gridSize) * gridSize;
    offset = Math.min(Math.max(offset, width / 2), L - width / 2);
    return { wall: w, offset, width };
  }, [openingTool, hover, walls, view.s, doc, snapGrid, gridSize]);

  // ---- Hit testing (select tool) ----
  const hitTest = useCallback(
    (p: Vec2) => {
      const tol = 6 / view.s;
      for (const a of annotations) {
        if (a.type === 'text') {
          const halfW = (a.text.length * a.size * 0.3) + tol;
          if (Math.abs(p[0] - a.position[0]) < halfW && Math.abs(p[1] - a.position[1]) < a.size * 0.6 + tol) return { type: 'annotation' as const, id: a.id };
        } else {
          const [s, e] = dimensionLine(a.start, a.end, a.offset);
          if (distToSegment(p, s, e) < tol * 1.5) return { type: 'annotation' as const, id: a.id };
        }
      }
      for (const s of stairsHere) {
        if (pointInPolygon(p, s.outline)) return { type: 'stair' as const, id: s.id };
      }
      for (const c of columns) {
        if (pointInPolygon(p, columnOutline(c)) || dist(p, c.position) < tol) return { type: 'column' as const, id: c.id };
      }
      // Furniture: the smallest footprint under the cursor wins (a chair over a rug).
      const furn = items
        .filter((i) => i.kind === 'furniture' && pointInPolygon(p, i.outline))
        .sort((a, b) => polygonArea(a.outline) - polygonArea(b.outline))[0];
      if (furn) return { type: 'furniture' as const, id: furn.id };
      for (const f of items) {
        if (f.kind !== 'fence') continue;
        const line = f.lines[0] ?? [];
        if (line.some((q, i) => i > 0 && distToSegment(p, line[i - 1], q) < tol + 0.06)) return { type: 'fence' as const, id: f.id };
      }
      for (const w of walls) {
        for (const o of openingsByWall.get(w.id) ?? []) {
          const d = normalize(sub(w.end, w.start));
          const c = add(w.start, scale(d, o.offset));
          const a = sub(c, scale(d, o.width / 2));
          const b = add(c, scale(d, o.width / 2));
          if (distToSegment(p, a, b) < w.thickness / 2 + tol) return { type: 'opening' as const, id: o.id };
        }
      }
      let best: { w: Wall; d: number } | null = null;
      for (const w of walls) {
        const d = distToSegment(p, w.start, w.end);
        if (d < w.thickness / 2 + tol && (!best || d < best.d)) best = { w, d };
      }
      if (best) return { type: 'wall' as const, id: best.w.id };
      for (const b of balconies) {
        if (pointInPolygon(p, rectOutline(b.center, b.size, b.rotation))) return { type: 'balcony' as const, id: b.id };
      }
      for (const s of items) {
        if ((s.kind === 'canopy' || s.kind === 'pergola') && pointInPolygon(p, s.outline)) return { type: 'structure' as const, id: s.id };
      }
      for (const r of roofs) {
        // Roofs cover the whole plan, so they are picked on their outline,
        // ridge/hip lines or overhang band — clicks inside rooms still select rooms.
        const ring = r.eave.map((q, i) => [q, r.eave[(i + 1) % r.eave.length]] as [Vec2, Vec2]);
        const nearLine = [...ring, ...r.lines].some(([a, b]) => distToSegment(p, a, b) < tol * 1.5);
        const inBand = pointInPolygon(p, r.eave) && !pointInPolygon(p, r.walls);
        if (nearLine || inBand) return { type: 'roof' as const, id: r.id };
      }
      // Smallest room first so islands (closets) win over their host room.
      const room = [...rooms]
        .sort((a, b) => a.grossArea - b.grossArea)
        .find((r) => pointInPolygon(p, r.inner) && !r.innerHoles.some((h) => pointInPolygon(p, h)));
      if (room) return { type: 'room' as const, key: room.key };
      return null;
    },
    [walls, rooms, openingsByWall, view.s, columns, annotations, stairsHere, balconies, roofs, items],
  );

  /** Whether an element is part of the selection. */
  const isSel = (type: ElementSel['type'], id: string) => allSelected({ selection, extra }).some((x) => x.type === type && x.id === id);
  /** How far an element is shown from its place while it is dragged. */
  const shiftOf = (id: string): Vec2 =>
    (drag?.kind === 'moveItem' && drag.item.id === id) || (drag?.kind === 'moveGroup' && drag.els.some((x) => x.id === id)) ? drag.delta : [0, 0];

  const selectedWall = selection?.type === 'wall' && !extra.length ? walls.find((w) => w.id === selection.id) : undefined;

  // ---- Pointer handlers ----
  const onPointerDown = (e: React.PointerEvent) => {
    if (!level) return;
    (e.target as Element).setPointerCapture?.(e.pointerId);
    const raw = toWorld(e.clientX, e.clientY);
    if (e.button === 1 || (e.button === 0 && (space || tool === 'pan')) || (e.button === 2 && tool === 'select')) {
      setDrag({ kind: 'pan', sx: e.clientX, sy: e.clientY, view });
      return;
    }
    if (e.button === 2) {
      if (tool === 'wall') finishChain();
      if (tool === 'fence') finishFence(fenceChain);
      if (outlining && fenceChain.length) finishRoof(fenceChain);
      return;
    }
    if (e.button !== 0) return;
    switch (tool) {
      case 'select': {
        if (selectedWall) {
          const handleTol = 9 / view.s;
          for (const p of [selectedWall.start, selectedWall.end]) {
            if (dist(raw, p) < handleTol) {
              setDrag({ kind: 'node', from: p, to: p });
              return;
            }
          }
        }
        const hit = hitTest(raw);
        if (e.shiftKey && isElement(hit)) {
          useEditor.getState().toggleSelect(hit);
          return;
        }
        const group = allSelected({ selection, extra });
        if (group.length > 1 && isElement(hit) && group.some((x) => sameSel(x, hit))) {
          setDrag({ kind: 'moveGroup', els: group, origin: raw, delta: [0, 0] });
          return;
        }
        if (!e.shiftKey) select(hit);
        // Dragging over empty floor draws a selection box.
        if (!hit || hit.type === 'room') setDrag({ kind: 'marquee', a: raw, b: raw, add: e.shiftKey });
        if (hit?.type === 'wall') {
          setDrag({ kind: 'moveWalls', ids: [hit.id], origin: raw, delta: [0, 0] });
        } else if (hit?.type === 'furniture') {
          const f = doc?.furniture[hit.id];
          if (f) setDrag({ kind: 'moveFurniture', id: f.id, origin: raw, start: f.position, rot0: f.rotation, size: [f.size[0], f.size[1]], pos: f.position, rot: f.rotation });
        } else if (hit?.type === 'column' || hit?.type === 'annotation' || hit?.type === 'stair' || hit?.type === 'roof' || hit?.type === 'balcony' || hit?.type === 'structure' || hit?.type === 'fence') {
          setDrag({ kind: 'moveItem', item: hit, origin: raw, delta: [0, 0] });
        }
        return;
      }
      case 'wall': {
        const s = snapPoint(raw, snapWalls, snapOpts, chain[chain.length - 1]);
        const p = s.point;
        if (chain.length === 0) {
          setChain([p]);
          return;
        }
        const last = chain[chain.length - 1];
        if (dist(last, p) < 0.05) {
          finishChain(); // double click / click on the same point ends the chain
          return;
        }
        const closes = chain.length >= 2 && eq(p, chain[0], 1e-6);
        void run({ type: 'addWalls', level: level.id, points: [last, p], closed: false, kind: wallKind, thickness: null }).then((ok) => {
          if (!ok) return;
          if (closes) finishChain();
          else setChain((c) => [...c, p]);
        });
        return;
      }
      case 'column': {
        const p = snapPoint(raw, snapWalls, { ...snapOpts, angle: false }).point;
        const before = new Set(columns.map((c) => c.id));
        void run({ type: 'addColumn', level: level.id, position: p, size: null, shape: 'rectangular' }).then((ok) => {
          const added = ok && Object.values(useProject.getState().snapshot!.document.columns).find((c) => !before.has(c.id));
          if (added) select({ type: 'column', id: added.id });
        });
        return;
      }
      case 'stair': {
        const p = snapPoint(raw, snapWalls, { ...snapOpts, angle: false }).point;
        setDrag({ kind: 'stair', a: p, b: p });
        return;
      }
      case 'text': {
        const p = snapPoint(raw, [], { ...snapOpts, angle: false, endpoints: false }).point;
        const before = new Set(annotations.map((a) => a.id));
        void run({ type: 'addAnnotation', level: level.id, kind: { type: 'text', position: p, text: 'Label', size: 0.3 } }).then((ok) => {
          const added = ok && Object.values(useProject.getState().snapshot!.document.annotations).find((a) => !before.has(a.id));
          if (added) {
            select({ type: 'annotation', id: added.id });
            setTool('select');
            setTimeout(() => document.querySelector<HTMLInputElement>('[data-autofocus]')?.select(), 50);
          }
        });
        return;
      }
      case 'dimension': {
        const p = snapPoint(raw, snapWalls, snapOpts, dimStart ?? undefined).point;
        if (!dimStart) {
          setDimStart(p);
        } else if (dist(dimStart, p) >= 0.01) {
          void run({ type: 'addAnnotation', level: level.id, kind: { type: 'dimension', start: dimStart, end: p, offset: 0.4 } });
          setDimStart(null);
          set({ measure: null });
        }
        return;
      }
      case 'room': {
        const p = snapPoint(raw, snapWalls, { ...snapOpts, angle: false }).point;
        setDrag({ kind: 'room', a: p, b: p });
        return;
      }
      case 'furniture': {
        if (furnitureKind) place(placementPose(furnitureKind, raw, e.altKey));
        return;
      }
      case 'roof': {
        if (!outlining) {
          const p = snapPoint(raw, snapWalls, { ...snapOpts, angle: false }).point;
          setDrag({ kind: 'area', what: 'roof', a: p, b: p });
          return;
        }
        const last = fenceChain[fenceChain.length - 1];
        const p = snapPoint(raw, snapWalls, snapOpts, last).point;
        // Back on the first corner, or a double click, closes the outline.
        if (fenceChain.length >= 3 && (dist(fenceChain[0], p) < 0.05 || dist(last, p) < 0.05)) finishRoof(fenceChain);
        else if (!last || dist(last, p) >= 0.05) setFenceChain([...fenceChain, p]);
        return;
      }
      case 'fence': {
        const s = snapPoint(raw, snapWalls, snapOpts, fenceChain[fenceChain.length - 1]);
        const last = fenceChain[fenceChain.length - 1];
        if (last && dist(last, s.point) < 0.05) finishFence(fenceChain); // double click ends the fence
        else if (fenceChain.length >= 2 && dist(fenceChain[0], s.point) < 0.05) finishFence([...fenceChain, fenceChain[0]]);
        else setFenceChain([...fenceChain, s.point]);
        return;
      }
      case 'canopy':
      case 'pergola':
      case 'balcony': {
        const p = snapPoint(raw, snapWalls, { ...snapOpts, angle: false }).point;
        setDrag({ kind: 'area', what: tool, a: p, b: p });
        return;
      }
      case 'door':
      case 'window':
      case 'garageDoor':
      case 'opening': {
        if (openingPreview && openingTool) {
          void run({ type: 'addOpening', wall: openingPreview.wall.id, kind: openingTool, offset: openingPreview.offset, width: null, height: null, sill: null });
        }
        return;
      }
    }
  };

  const onPointerMove = (e: React.PointerEvent) => {
    if (!svgRef.current) return;
    const raw = toWorld(e.clientX, e.clientY);
    set({ cursor: raw });
    if (drag?.kind === 'pan') {
      setView({ ...drag.view, x: drag.view.x - (e.clientX - drag.sx) / view.s, y: drag.view.y - (e.clientY - drag.sy) / view.s });
      return;
    }
    if (drag?.kind === 'node') {
      const others = walls.filter((w) => !eq(w.start, drag.from, 0.005) && !eq(w.end, drag.from, 0.005));
      const to = snapPoint(raw, others, { ...snapOpts, angle: false }).point;
      setDrag({ ...drag, to });
      set({ measure: `Corner → ${formatLength(to[0], unit)}, ${formatLength(to[1], unit)}` });
      return;
    }
    if (drag?.kind === 'marquee') {
      setDrag({ ...drag, b: raw });
      return;
    }
    if (drag?.kind === 'moveWalls' || drag?.kind === 'moveGroup') {
      let delta = sub(raw, drag.origin);
      if (snapGrid) delta = snapToGrid(delta, gridSize);
      setDrag({ ...drag, delta });
      set({ measure: `Move ${formatLength(Math.hypot(delta[0], delta[1]), unit)}` });
      return;
    }
    if (drag?.kind === 'moveItem') {
      let delta = sub(raw, drag.origin);
      if (snapGrid) delta = snapToGrid(delta, gridSize);
      setDrag({ ...drag, delta });
      return;
    }
    if (drag?.kind === 'moveFurniture') {
      let delta = sub(raw, drag.origin);
      if (snapGrid && !e.altKey) delta = snapToGrid(delta, gridSize);
      let pos = add(drag.start, delta);
      let rot = drag.rot0;
      const f = doc?.furniture[drag.id];
      const c = f && catalogItem(f.kind);
      if (c && !e.altKey && c.mount !== 'ceiling') {
        const tolerance = Math.max(c.mount === 'wall' ? 0.4 : 0.2, 10 / view.s);
        const s = snapToWall(pos, drag.rot0, drag.size, walls, { tolerance, orient: 'keep' });
        if (s) ({ position: pos, rotation: rot } = s);
      }
      setDrag({ ...drag, pos, rot });
      set({ measure: `Move ${formatLength(dist(drag.start, pos), unit)}${rot !== drag.rot0 ? ` · ${Math.round(rot)}°` : ''}` });
      return;
    }
    if (drag?.kind === 'stair') {
      const b = snapPoint(raw, [], { ...snapOpts, endpoints: false }, drag.a).point;
      setDrag({ ...drag, b });
      set({ measure: `Stair length ${formatLength(dist(drag.a, b), unit)}` });
      return;
    }
    if (drag?.kind === 'room' || drag?.kind === 'area') {
      const b = snapPoint(raw, snapWalls, { ...snapOpts, angle: false }).point;
      setDrag({ ...drag, b });
      set({ measure: `${formatLength(Math.abs(b[0] - drag.a[0]), unit)} × ${formatLength(Math.abs(b[1] - drag.a[1]), unit)}` });
      return;
    }
    if (tool === 'furniture' && furnitureKind) {
      setDropPose(placementPose(furnitureKind, raw, e.altKey));
      setHover(null);
      return;
    }
    const anchor = tool === 'wall' ? chain[chain.length - 1] : tool === 'fence' || outlining ? fenceChain[fenceChain.length - 1] : tool === 'dimension' ? dimStart ?? undefined : undefined;
    const s = snapPoint(raw, snapWalls, snapOpts, anchor);
    setHover(s);
    if (tool === 'fence' && fenceChain.length) {
      const total = [...fenceChain, s.point].reduce((acc, q, i, arr) => (i ? acc + dist(arr[i - 1], q) : 0), 0);
      set({ measure: `Fence ${formatLength(total, unit)}` });
    }
    if (tool === 'dimension' && dimStart) set({ measure: `Distance ${formatLength(dist(dimStart, s.point), unit)}` });
    if (tool === 'wall' && chain.length) {
      const last = chain[chain.length - 1];
      const d = sub(s.point, last);
      const ang = ((Math.atan2(-d[1], d[0]) * 180) / Math.PI + 360) % 360;
      set({ measure: `Length ${formatLength(Math.hypot(d[0], d[1]), unit)} · ${ang.toFixed(0)}°` });
    }
  };

  const onPointerUp = () => {
    const d = drag;
    if (!d || !level) return;
    setDrag(null);
    set({ measure: null });
    if (d.kind === 'marquee') {
      // A plain click keeps what pointer-down selected.
      const snap = useProject.getState().snapshot;
      if (!snap || dist(d.a, d.b) * view.s < 5) return;
      const found = elementsInBox(snap, level.id, d.a, d.b);
      const kept = d.add ? allSelected({ selection, extra }) : [];
      useEditor.getState().selectMany([...kept, ...found.filter((f) => !kept.some((x) => sameSel(x, f)))]);
      return;
    }
    if (d.kind === 'moveGroup') {
      const els = elementSet(d.els);
      if (Math.hypot(d.delta[0], d.delta[1]) > 1e-6 && Object.keys(els).length) void run({ type: 'moveElements', elements: els, delta: d.delta });
      return;
    }
    if (d.kind === 'node' && !eq(d.from, d.to, 1e-6)) {
      void run({ type: 'moveNode', level: level.id, from: d.from, to: d.to });
    } else if (d.kind === 'moveWalls' && Math.hypot(d.delta[0], d.delta[1]) > 1e-6) {
      void run({ type: 'moveWalls', ids: d.ids, delta: d.delta });
    } else if (d.kind === 'moveFurniture') {
      if (dist(d.pos, d.start) > 1e-6 || d.rot !== d.rot0) {
        void run({ type: 'updateFurniture', id: d.id, patch: d.rot !== d.rot0 ? { position: d.pos, rotation: d.rot } : { position: d.pos } });
      }
    } else if (d.kind === 'moveItem' && Math.hypot(d.delta[0], d.delta[1]) > 1e-6) {
      if (d.item.type === 'structure') {
        const s = doc?.structures[d.item.id];
        if (s) void run({ type: 'updateStructure', id: s.id, patch: { center: add(s.center, d.delta) } });
      } else if (d.item.type === 'fence') {
        const f = doc?.fences[d.item.id];
        if (f) void run({ type: 'updateFence', id: f.id, patch: { points: f.points.map((q) => add(q, d.delta)) } });
      } else if (d.item.type === 'roof') {
        const r = doc?.roofs[d.item.id];
        if (r) void run({ type: 'updateRoof', id: r.id, patch: { center: add(r.center, d.delta) } });
      } else if (d.item.type === 'balcony') {
        const b = doc?.balconies[d.item.id];
        if (b) void run({ type: 'updateBalcony', id: b.id, patch: { center: add(b.center, d.delta) } });
      } else if (d.item.type === 'stair') {
        const st = doc?.stairs[d.item.id];
        if (st) void run({ type: 'updateStair', id: st.id, patch: { position: add(st.position, d.delta) } });
      } else if (d.item.type === 'column') {
        const c = doc?.columns[d.item.id];
        if (c) void run({ type: 'updateColumn', id: c.id, patch: { position: add(c.position, d.delta) } });
      } else {
        const a = doc?.annotations[d.item.id];
        if (a) void run({ type: 'updateAnnotation', id: a.id, kind: moveAnnotation(a, d.delta) });
      }
    } else if (d.kind === 'stair') {
      const L = dist(d.a, d.b);
      if (L >= 0.5) {
        const dir = (Math.atan2(d.b[1] - d.a[1], d.b[0] - d.a[0]) * 180) / Math.PI;
        const before = new Set(Object.keys(doc?.stairs ?? {}));
        void run({ type: 'addStair', level: level.id, position: d.a, direction: dir, run: L, width: null }).then((ok) => {
          const added = ok && Object.keys(useProject.getState().snapshot!.document.stairs).find((id) => !before.has(id));
          if (added) select({ type: 'stair', id: added });
        });
      }
    } else if (d.kind === 'area') {
      const [a, b] = [d.a, d.b];
      const size: Vec2 = [Math.abs(b[0] - a[0]), Math.abs(b[1] - a[1])];
      const center: Vec2 = [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];
      const min = d.what === 'roof' ? 0.5 : 0.3;
      if ((d.what === 'canopy' || d.what === 'pergola') && size[0] >= 0.5 && size[1] >= 0.5) {
        const before = new Set(Object.keys(doc?.structures ?? {}));
        void run({ type: 'addStructure', level: level.id, kind: d.what, center, size, rotation: 0 }).then((ok) => {
          const added = ok && Object.keys(useProject.getState().snapshot!.document.structures).find((id) => !before.has(id));
          if (added) select({ type: 'structure', id: added });
        });
      } else if ((d.what === 'roof' || d.what === 'balcony') && size[0] >= min && size[1] >= min) {
        const coll = d.what === 'roof' ? 'roofs' : 'balconies';
        const before = new Set(Object.keys(doc?.[coll] ?? {}));
        const cmd = d.what === 'roof'
          ? { type: 'addRoof' as const, level: level.id, center, size, rotation: 0, shape: 'gable' as const }
          : { type: 'addBalcony' as const, level: level.id, kind: balconyKind, center, size, rotation: 0 };
        void run(cmd).then((ok) => {
          const added = ok && Object.keys(useProject.getState().snapshot!.document[coll]).find((id) => !before.has(id));
          if (added) select({ type: d.what as 'roof' | 'balcony', id: added });
        });
      }
    } else if (d.kind === 'room') {
      const [a, b] = [d.a, d.b];
      if (Math.abs(b[0] - a[0]) >= 0.3 && Math.abs(b[1] - a[1]) >= 0.3) {
        void run({
          type: 'addWalls', level: level.id, closed: true, kind: wallKind, thickness: null,
          points: [a, [b[0], a[1]], b, [a[0], b[1]]],
        });
      }
    }
  };

  const onWheel = (e: React.WheelEvent) => {
    const r = svgRef.current!.getBoundingClientRect();
    const before = toWorld(e.clientX, e.clientY);
    const factor = Math.exp(-e.deltaY * (e.ctrlKey ? 0.01 : 0.0015));
    const s = Math.max(5, Math.min(800, view.s * factor));
    const mx = e.clientX - r.left - size.w / 2;
    const my = e.clientY - r.top - size.h / 2;
    setView({ s, x: before[0] - mx / s, y: before[1] - my / s });
  };

  // ---- Derived drawing data ----
  const displayWalls = useMemo(() => {
    if (drag?.kind === 'node') {
      return walls.map((w) => ({
        ...w,
        start: eq(w.start, drag.from, 0.005) ? drag.to : w.start,
        end: eq(w.end, drag.from, 0.005) ? drag.to : w.end,
      }));
    }
    if ((drag?.kind === 'moveWalls' || drag?.kind === 'moveGroup') && (drag.delta[0] || drag.delta[1])) {
      const ids = drag.kind === 'moveWalls' ? drag.ids : drag.els.filter((x) => x.type === 'wall').map((x) => x.id);
      const nodes = walls.filter((w) => ids.includes(w.id)).flatMap((w) => [w.start, w.end]);
      const moved = (p: Vec2) => (nodes.some((n) => eq(n, p, 0.005)) ? add(p, drag.delta) : p);
      return walls.map((w) => ({ ...w, start: moved(w.start), end: moved(w.end) }));
    }
    return walls;
  }, [walls, drag]);

  const grid = useMemo(() => {
    const minorPx = 14;
    const steps = [0.01, 0.05, 0.1, 0.25, 0.5, 1, 2, 5, 10, 25, 50, 100];
    const step = steps.find((st) => st >= gridSize - 1e-9 && st * view.s >= minorPx) ?? 100;
    const major = step < 1 ? 1 : step * 5;
    const x0 = view.x - size.w / 2 / view.s, x1 = view.x + size.w / 2 / view.s;
    const y0 = view.y - size.h / 2 / view.s, y1 = view.y + size.h / 2 / view.s;
    const lines: { x?: number; y?: number; major: boolean }[] = [];
    for (let x = Math.floor(x0 / step) * step; x <= x1; x += step) lines.push({ x, major: Math.abs(x / major - Math.round(x / major)) < 1e-6 });
    for (let y = Math.floor(y0 / step) * step; y <= y1; y += step) lines.push({ y, major: Math.abs(y / major - Math.round(y / major)) < 1e-6 });
    return { lines, x0, x1, y0, y1 };
  }, [view, size, gridSize]);

  const cursorStyle = drag?.kind === 'pan' || space || tool === 'pan' ? 'grab' : tool === 'select' ? 'default' : tool === 'furniture' ? 'copy' : 'crosshair';

  /** Where an item is drawn while it is being dragged. */
  const itemTransform = (it: PlanItem): ((q: Vec2) => Vec2) | null => {
    const off = shiftOf(it.id);
    if (off[0] || off[1]) return (q) => add(q, off);
    if (drag?.kind === 'moveFurniture' && drag.id === it.id) {
      const f = doc?.furniture[it.id];
      if (!f) return null;
      return (q) => placePoint(placePoint(sub(q, f.position), [0, 0], -f.rotation), drag.pos, drag.rot);
    }
    return null;
  };
  const isSelected = (it: PlanItem) => isSel(it.kind === 'furniture' ? 'furniture' : it.kind === 'fence' ? 'fence' : 'structure', it.id);
  const renderItem = (it: PlanItem) => (
    <ItemShape key={it.id} item={it} px={px} selected={isSelected(it)} map={itemTransform(it)} />
  );
  const ghostKind = tool === 'furniture' ? furnitureKind : dragFurniture;
  const ghost = dropPose && ghostKind === dropPose.kind ? dropPose : null;

  const onDragOver = (e: React.DragEvent) => {
    if (!e.dataTransfer.types.includes(FURNITURE_MIME)) return;
    e.preventDefault();
    e.dataTransfer.dropEffect = 'copy';
    const kind = useEditor.getState().dragFurniture;
    if (kind) setDropPose(placementPose(kind, toWorld(e.clientX, e.clientY), e.altKey));
  };
  const onDrop = (e: React.DragEvent) => {
    const kind = e.dataTransfer.getData(FURNITURE_MIME) as PlaceKey;
    if (!kind) return;
    e.preventDefault();
    setDropPose(null);
    set({ dragFurniture: null });
    place(placementPose(kind, toWorld(e.clientX, e.clientY), e.altKey));
  };
  const px = 1 / view.s;
  const preview = tool === 'wall' && chain.length && hover ? hover.point : null;

  if (!level || !doc) return null;

  return (
    <svg
      ref={svgRef}
      data-testid="plan-editor"
      className="h-full w-full select-none bg-[var(--canvas)] touch-none"
      style={{ cursor: cursorStyle }}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={onPointerUp}
      onPointerLeave={() => {
        setHover(null);
        if (tool === 'furniture') setDropPose(null);
      }}
      onDragOver={onDragOver}
      onDragLeave={() => setDropPose(null)}
      onDrop={onDrop}
      onWheel={onWheel}
      onContextMenu={(e) => e.preventDefault()}
    >
      <g transform={`translate(${size.w / 2} ${size.h / 2}) scale(${view.s}) translate(${-view.x} ${-view.y})`}>
        {grid.lines.map((l, i) =>
          l.x !== undefined ? (
            <line key={i} x1={l.x} x2={l.x} y1={grid.y0} y2={grid.y1} stroke={l.major ? 'var(--grid-major)' : 'var(--grid-minor)'} strokeWidth={px} />
          ) : (
            <line key={i} y1={l.y} y2={l.y} x1={grid.x0} x2={grid.x1} stroke={l.major ? 'var(--grid-major)' : 'var(--grid-minor)'} strokeWidth={px} />
          ),
        )}
        <line x1={-0.5} x2={0.5} y1={0} y2={0} stroke="#c0392b" strokeWidth={1.5 * px} />
        <line y1={-0.5} y2={0.5} x1={0} x2={0} stroke="#27ae60" strokeWidth={1.5 * px} />

        {below.map((w) => (
          <line key={w.id} x1={w.start[0]} y1={w.start[1]} x2={w.end[0]} y2={w.end[1]} stroke="var(--ghost)" strokeWidth={w.thickness} strokeLinecap="square" opacity={0.5} />
        ))}

        {rooms.map((r) => (
          <RoomShape key={r.key} room={r} selected={selection?.type === 'room' && selection.key === r.key} px={px} />
        ))}


        {balconies.map((b) => {
          const off = shiftOf(b.id);
          const sel = isSel('balcony', b.id);
          const pts = rectOutline(add(b.center, off), b.size, b.rotation);
          return (
            <polygon key={b.id} points={pts.map((q) => q.join(',')).join(' ')} fill={b.kind === 'terrace' ? '#e8e2d6' : '#dfe6ea'}
              stroke={sel ? 'var(--accent)' : 'var(--symbol)'} strokeWidth={(sel ? 2.5 : 1.5) * px} strokeDasharray={b.railing ? undefined : `${5 * px} ${3 * px}`} />
          );
        })}
        {/* After the terraces, so that furniture standing on them shows. */}
        {items.filter((it) => it.kind === 'furniture' && !it.overhead).map(renderItem)}

        {displayWalls.map((w) => (
          <line key={`o${w.id}`} x1={w.start[0]} y1={w.start[1]} x2={w.end[0]} y2={w.end[1]} stroke="var(--wall-outline)" strokeWidth={w.thickness + 2 * px} strokeLinecap="square" />
        ))}
        {displayWalls.map((w) => {
          const sel = isSel('wall', w.id);
          return (
            <line key={w.id} x1={w.start[0]} y1={w.start[1]} x2={w.end[0]} y2={w.end[1]}
              stroke={sel ? 'var(--accent)' : w.kind === 'exterior' ? 'var(--wall-ext)' : 'var(--wall-int)'}
              strokeWidth={w.thickness} strokeLinecap="square" />
          );
        })}
        {displayWalls.map((w) =>
          (openingsByWall.get(w.id) ?? []).map((o) => (
            <OpeningSymbol key={o.id} wall={w} o={o} px={px} selected={isSel('opening', o.id)} rooms={rooms} />
          )),
        )}
        {openingPreview && (
          <OpeningSymbol
            wall={openingPreview.wall}
            o={{ id: 'preview', wall: openingPreview.wall.id, kind: openingTool!, offset: openingPreview.offset, width: openingPreview.width, height: 2, sill: 0, flip: false }}
            px={px} selected preview
          />
        )}

        {stairsArriving.map((s) => (
          <g key={`arr${s.id}`}>
            <polygon points={s.outline.map((q) => q.join(',')).join(' ')} fill="var(--canvas)" stroke="var(--dim)" strokeWidth={1.5 * px} strokeDasharray={`${6 * px} ${4 * px}`} />
            <line x1={s.outline[0][0]} y1={s.outline[0][1]} x2={s.outline[2][0]} y2={s.outline[2][1]} stroke="var(--dim)" strokeWidth={px} />
          </g>
        ))}
        {stairsHere.map((s) => {
          const off = shiftOf(s.id);
          const mv = (q: Vec2) => add(q, off).join(',');
          const sel = isSel('stair', s.id);
          const color = sel ? 'var(--accent)' : 'var(--symbol)';
          const end = s.path[s.path.length - 1];
          const prev = s.path[s.path.length - 2];
          const dd = normalize(sub(end, prev));
          const nn: Vec2 = [-dd[1], dd[0]];
          const head = [add(sub(end, scale(dd, 0.25)), scale(nn, 0.12)), end, sub(sub(end, scale(dd, 0.25)), scale(nn, 0.12))];
          return (
            <g key={s.id}>
              <polygon points={s.outline.map(mv).join(' ')} fill="white" stroke={color} strokeWidth={2 * px} />
              {s.steps.map((st, i) => <polygon key={i} points={st.poly.map(mv).join(' ')} fill="none" stroke={color} strokeWidth={px} />)}
              <polyline points={s.path.map(mv).join(' ')} fill="none" stroke={color} strokeWidth={1.5 * px} />
              <polyline points={head.map(mv).join(' ')} fill="none" stroke={color} strokeWidth={1.5 * px} />
              <circle cx={s.path[0][0] + off[0]} cy={s.path[0][1] + off[1]} r={4 * px} fill={color} />
            </g>
          );
        })}
        {drag?.kind === 'stair' && dist(drag.a, drag.b) > 0.01 && (() => {
          const dd = normalize(sub(drag.b, drag.a));
          const nn: Vec2 = [-dd[1], dd[0]];
          const corners = [add(drag.a, scale(nn, 0.5)), add(drag.b, scale(nn, 0.5)), sub(drag.b, scale(nn, 0.5)), sub(drag.a, scale(nn, 0.5))];
          return <polygon points={corners.map((q) => q.join(',')).join(' ')} fill="var(--accent)" fillOpacity={0.1} stroke="var(--accent)" strokeWidth={2 * px} strokeDasharray={`${6 * px} ${4 * px}`} />;
        })()}
        {columns.map((c) => {
          const moved = { ...c, position: add(c.position, shiftOf(c.id)) };
          const sel = isSel('column', c.id);
          return (
            <polygon key={c.id} points={columnOutline(moved).map((p) => p.join(',')).join(' ')}
              fill={sel ? 'var(--accent)' : 'var(--wall-ext)'} stroke="var(--wall-outline)" strokeWidth={px} />
          );
        })}
        {items.filter((it) => it.kind === 'fence').map(renderItem)}
        {items.filter((it) => it.kind === 'canopy' || it.kind === 'pergola' || it.overhead).map(renderItem)}
        {ghost && (() => {
          const c = placeableItem(ghost.kind);
          return (
            <g pointerEvents="none" data-testid="furniture-ghost">
              {c.symbol.map((poly, i) => (
                <polygon key={i} points={poly.map((q) => placePoint(q, ghost.position, ghost.rotation).join(',')).join(' ')}
                  fill={i === 0 ? 'var(--accent)' : 'none'} fillOpacity={0.12} stroke="var(--accent)" strokeWidth={1.5 * px}
                  strokeDasharray={c.mount === 'floor' ? undefined : `${5 * px} ${3 * px}`} />
              ))}
            </g>
          );
        })()}
        {drag?.kind === 'marquee' && (
          <rect data-testid="marquee" x={Math.min(drag.a[0], drag.b[0])} y={Math.min(drag.a[1], drag.b[1])} width={Math.abs(drag.b[0] - drag.a[0])} height={Math.abs(drag.b[1] - drag.a[1])}
            fill="var(--accent)" fillOpacity={0.07} stroke="var(--accent)" strokeWidth={px} strokeDasharray={`${4 * px} ${3 * px}`} />
        )}
        {outlining && fenceChain.length > 0 && (
          <polygon points={[...fenceChain, ...(hover ? [hover.point] : [])].map((q) => q.join(',')).join(' ')} fill="#b4552f" fillOpacity={0.08}
            stroke="#b4552f" strokeWidth={2 * px} strokeDasharray={`${8 * px} ${4 * px}`} />
        )}
        {tool === 'fence' && fenceChain.length > 0 && (
          <polyline points={[...fenceChain, ...(hover ? [hover.point] : [])].map((q) => q.join(',')).join(' ')} fill="none"
            stroke="#8a6a45" strokeWidth={Math.max(3 * px, 0.06)} strokeDasharray={`${8 * px} ${4 * px}`} />
        )}
        {annotations.map((a) => {
          const moved = { ...a, ...moveAnnotation(a, shiftOf(a.id)) } as Annotation;
          return <AnnotationShape key={a.id} a={moved} px={px} unit={unit} selected={isSel('annotation', a.id)} />;
        })}
        {tool === 'dimension' && dimStart && hover && (
          <AnnotationShape a={{ id: 'p', level: level.id, type: 'dimension', start: dimStart, end: hover.point, offset: 0.4 }} px={px} unit={unit} selected />
        )}

        {roofs.map((r) => {
          const off = shiftOf(r.id);
          const sel = isSel('roof', r.id);
          const color = sel ? 'var(--accent)' : '#b4552f';
          const arrow = r.arrow;
          return (
            <g key={r.id} stroke={color} fill="none" strokeWidth={(sel ? 2.5 : 1.5) * px} pointerEvents="none" transform={`translate(${off[0]} ${off[1]})`}>
              <polygon points={r.eave.map((q) => q.join(',')).join(' ')} strokeDasharray={`${8 * px} ${4 * px}`} fill={sel ? 'var(--accent)' : 'none'} fillOpacity={0.06} />
              {r.lines.map(([a, b], i) => <line key={i} x1={a[0]} y1={a[1]} x2={b[0]} y2={b[1]} strokeDasharray={`${3 * px} ${3 * px}`} />)}
              {arrow && <ArrowLine a={arrow[0]} b={arrow[1]} px={px} />}
            </g>
          );
        })}
        {drag?.kind === 'area' && (
          <rect x={Math.min(drag.a[0], drag.b[0])} y={Math.min(drag.a[1], drag.b[1])} width={Math.abs(drag.b[0] - drag.a[0])} height={Math.abs(drag.b[1] - drag.a[1])}
            fill={AREA_COLOR[drag.what]} fillOpacity={0.08} stroke={AREA_COLOR[drag.what]} strokeWidth={2 * px} strokeDasharray={`${6 * px} ${4 * px}`} />
        )}

        {selectedWall && drag?.kind !== 'moveWalls' &&
          [selectedWall.start, selectedWall.end].map((p, i) => (
            <circle key={i} cx={p[0]} cy={p[1]} r={5 * px} fill="white" stroke="var(--accent)" strokeWidth={2 * px} style={{ cursor: 'move' }} />
          ))}

        {chain.length > 0 && (
          <polyline points={chain.map((p) => p.join(',')).join(' ')} fill="none" stroke="var(--accent)" strokeWidth={2 * px} />
        )}
        {preview && (
          <line x1={chain[chain.length - 1][0]} y1={chain[chain.length - 1][1]} x2={preview[0]} y2={preview[1]}
            stroke="var(--accent)" strokeOpacity={0.6}
            strokeWidth={wallKind === 'exterior' ? doc.settings.exteriorWallThickness : doc.settings.interiorWallThickness} />
        )}
        {drag?.kind === 'room' && (
          <rect x={Math.min(drag.a[0], drag.b[0])} y={Math.min(drag.a[1], drag.b[1])} width={Math.abs(drag.b[0] - drag.a[0])} height={Math.abs(drag.b[1] - drag.a[1])}
            fill="var(--accent)" fillOpacity={0.08} stroke="var(--accent)" strokeWidth={2 * px} strokeDasharray={`${6 * px} ${4 * px}`} />
        )}
        {hover && tool !== 'select' && tool !== 'pan' && !drag && <SnapMarker s={hover} px={px} />}
      </g>

      {/* Screen-space labels keep a constant size. */}
      <g className="pointer-events-none" fontFamily="var(--font)" fontSize={11}>
        {rooms.map((r) => {
          const [x, y] = toScreen(r.interiorPoint);
          return (
            <g key={r.key} transform={`translate(${x} ${y})`} textAnchor="middle">
              <text y={-2} fontWeight={600} fill="var(--text)">{r.name}</text>
              <text y={12} fill="var(--muted)">{formatArea(r.netArea)}</text>
            </g>
          );
        })}
        {stairsHere.map((s) => {
          const [x, y] = toScreen(s.path[0]);
          return <text key={s.id} x={x} y={y + 16} textAnchor="middle" fontWeight={700} fontSize={10} fill="var(--symbol)">UP</text>;
        })}
        {stairsArriving.map((s) => {
          const [x, y] = toScreen(s.path[s.path.length - 1]);
          return <text key={s.id} x={x} y={y} textAnchor="middle" fontWeight={700} fontSize={10} fill="var(--dim)">DN</text>;
        })}
        {view.s > 25 && displayWalls.map((w) => <WallDimension key={w.id} w={w} toScreen={toScreen} unit={unit} s={view.s} />)}
        {preview && (() => {
          const a = chain[chain.length - 1];
          const [x, y] = toScreen(lerp(a, preview, 0.5));
          return (
            <text x={x} y={y - 10} textAnchor="middle" fontWeight={600} fill="var(--accent)" stroke="var(--canvas)" strokeWidth={3} paintOrder="stroke">
              {formatLength(dist(a, preview), unit)}
            </text>
          );
        })()}
      </g>
    </svg>
  );
}

function ItemShape({ item, px, selected, map }: { item: PlanItem; px: number; selected: boolean; map: ((q: Vec2) => Vec2) | null }) {
  const pts = (poly: Vec2[]) => poly.map((q) => (map ? map(q) : q).join(',')).join(' ');
  const clash = item.clashes.length > 0;
  const structure = item.kind === 'canopy' || item.kind === 'pergola';
  const color = selected ? 'var(--accent)' : clash ? '#d64545' : structure ? '#8a6a45' : 'var(--symbol)';
  const dash = item.overhead || structure ? `${5 * px} ${3 * px}` : undefined;
  const fill = item.overhead || structure ? 'none' : item.kind === 'fence' ? color : '#fbfaf7';
  return (
    <g pointerEvents="none" data-testid={`item-${item.id}`} data-clash={clash || undefined}>
      {structure && <polygon points={pts(item.outline)} fill={selected ? 'var(--accent)' : '#8a6a45'} fillOpacity={0.06} stroke="none" />}
      {item.shapes.map((s, i) => (
        <polygon key={i} points={pts(s)} fill={fill} stroke={color} strokeWidth={(selected ? 2 : 1.2) * px} strokeDasharray={dash} strokeLinejoin="round" />
      ))}
      {item.lines.map((l, i) => (
        <polyline key={`l${i}`} points={pts(l)} fill="none" stroke={color}
          strokeWidth={(item.kind === 'fence' && i === 0 ? (selected ? 3.5 : 2.5) : 1) * px} strokeDasharray={item.kind === 'fence' ? undefined : `${3 * px} ${2 * px}`} />
      ))}
    </g>
  );
}

function RoomShape({ room, selected, px }: { room: Room; selected: boolean; px: number }) {
  const ring = (pts: Vec2[]) => `M ${pts.map((p) => p.join(' ')).join(' L ')} Z`;
  return (
    <path
      d={[room.inner, ...room.innerHoles].map(ring).join(' ')}
      fillRule="evenodd"
      fill={ROOM_FILL[room.kind] ?? ROOM_FILL.generic}
      stroke={selected ? 'var(--accent)' : 'none'}
      strokeWidth={2 * px}
      fillOpacity={selected ? 1 : 0.85}
    />
  );
}

function OpeningSymbol({ wall, o, px, selected, preview, rooms }: { wall: Wall; o: Opening; px: number; selected: boolean; preview?: boolean; rooms?: Room[] }) {
  const d = normalize(sub(wall.end, wall.start));
  const n: Vec2 = [-d[1], d[0]];
  const t = wall.thickness;
  const c = add(wall.start, scale(d, o.offset));
  const a = sub(c, scale(d, o.width / 2));
  const b = add(c, scale(d, o.width / 2));
  const color = selected ? 'var(--accent)' : 'var(--symbol)';
  const corners = [add(a, scale(n, t / 2)), add(b, scale(n, t / 2)), sub(b, scale(n, t / 2)), sub(a, scale(n, t / 2))];
  const sw = 1.5 * px;
  let symbol: React.ReactNode = null;
  if (o.kind === 'door') {
    const side = o.flip ? -1 : 1;
    const hinge = add(a, scale(n, (side * t) / 2));
    const leafEnd = add(hinge, scale(n, side * o.width));
    const closeEnd = add(b, scale(n, (side * t) / 2));
    const sweep = side > 0 ? 0 : 1;
    symbol = (
      <>
        <line x1={hinge[0]} y1={hinge[1]} x2={leafEnd[0]} y2={leafEnd[1]} stroke={color} strokeWidth={2 * sw} />
        <path d={`M ${leafEnd[0]} ${leafEnd[1]} A ${o.width} ${o.width} 0 0 ${sweep} ${closeEnd[0]} ${closeEnd[1]}`} fill="none" stroke={color} strokeWidth={sw} strokeDasharray={`${4 * px} ${3 * px}`} />
      </>
    );
  } else if (o.kind === 'garageDoor') {
    // Overhead door: dashed outline of the raised door on the room side.
    const probe = add(c, scale(n, t / 2 + 0.3));
    const s = rooms?.some((r) => pointInPolygon(probe, r.inner)) ? 1 : -1;
    const ia = add(a, scale(n, s * (t / 2 + 0.6))), ib = add(b, scale(n, s * (t / 2 + 0.6)));
    symbol = (
      <>
        <line x1={a[0]} y1={a[1]} x2={b[0]} y2={b[1]} stroke={color} strokeWidth={2 * sw} />
        <polyline points={[add(a, scale(n, (s * t) / 2)), ia, ib, add(b, scale(n, (s * t) / 2))].map((q) => q.join(',')).join(' ')} fill="none" stroke={color} strokeWidth={sw} strokeDasharray={`${4 * px} ${3 * px}`} />
      </>
    );
  } else if (o.kind === 'window') {
    const l1a = add(a, scale(n, t / 6)), l1b = add(b, scale(n, t / 6));
    const l2a = sub(a, scale(n, t / 6)), l2b = sub(b, scale(n, t / 6));
    symbol = (
      <>
        <line x1={l1a[0]} y1={l1a[1]} x2={l1b[0]} y2={l1b[1]} stroke={color} strokeWidth={sw} />
        <line x1={l2a[0]} y1={l2a[1]} x2={l2b[0]} y2={l2b[1]} stroke={color} strokeWidth={sw} />
      </>
    );
  }
  return (
    <g opacity={preview ? 0.7 : 1}>
      <polygon points={corners.map((p) => p.join(',')).join(' ')} fill="var(--canvas)" stroke={color} strokeWidth={sw} />
      {symbol}
    </g>
  );
}

/** Up-slope arrow of a shed roof. */
function ArrowLine({ a, b, px }: { a: Vec2; b: Vec2; px: number }) {
  const d = normalize(sub(b, a));
  const n: Vec2 = [-d[1], d[0]];
  const s = 10 * px;
  const l = add(sub(b, scale(d, s)), scale(n, s * 0.6));
  const r = sub(sub(b, scale(d, s)), scale(n, s * 0.6));
  return <polyline points={[a, b, l, b, r].map((q) => q.join(',')).join(' ')} />;
}

function WallDimension({ w, toScreen, unit, s }: { w: Wall; toScreen: (p: Vec2) => Vec2; unit: Parameters<typeof formatLength>[1]; s: number }) {
  const L = dist(w.start, w.end);
  if (L * s < 50) return null;
  const d = normalize(sub(w.end, w.start));
  const n: Vec2 = [-d[1], d[0]];
  const mid = lerp(w.start, w.end, 0.5);
  const p = toScreen(add(mid, scale(n, w.thickness / 2 + 12 / s)));
  let ang = (Math.atan2(d[1], d[0]) * 180) / Math.PI;
  if (ang > 90) ang -= 180;
  if (ang <= -90) ang += 180;
  return (
    <text transform={`translate(${p[0]} ${p[1]}) rotate(${ang})`} textAnchor="middle" dominantBaseline="middle" fill="var(--dim)" fontSize={10}>
      {formatLength(L, unit)}
    </text>
  );
}

function SnapMarker({ s, px }: { s: SnapResult; px: number }) {
  const [x, y] = s.point;
  const r = 5 * px;
  const color = s.kind === 'endpoint' || s.kind === 'midpoint' ? '#e67e22' : s.kind === 'wall' ? '#8e44ad' : 'var(--accent)';
  if (s.kind === 'endpoint') return <rect x={x - r} y={y - r} width={2 * r} height={2 * r} fill="none" stroke={color} strokeWidth={2 * px} />;
  if (s.kind === 'midpoint') return <polygon points={`${x},${y - r} ${x + r},${y + r} ${x - r},${y + r}`} fill="none" stroke={color} strokeWidth={2 * px} />;
  return (
    <g stroke={color} strokeWidth={1.5 * px}>
      <line x1={x - r} x2={x + r} y1={y} y2={y} />
      <line y1={y - r} y2={y + r} x1={x} x2={x} />
    </g>
  );
}

function moveAnnotation(a: Annotation, d: Vec2): AnnotationKind {
  if (a.type === 'text') return { type: 'text', position: add(a.position, d), text: a.text, size: a.size };
  return { type: 'dimension', start: add(a.start, d), end: add(a.end, d), offset: a.offset };
}

function AnnotationShape({ a, px, unit, selected }: { a: Annotation; px: number; unit: Parameters<typeof formatLength>[1]; selected: boolean }) {
  const color = selected ? 'var(--accent)' : 'var(--dim)';
  if (a.type === 'text') {
    return (
      <text x={a.position[0]} y={a.position[1]} fontSize={a.size} textAnchor="middle" dominantBaseline="middle"
        fill={selected ? 'var(--accent)' : 'var(--text)'} fontFamily="var(--font)">{a.text}</text>
    );
  }
  const [s, e] = dimensionLine(a.start, a.end, a.offset);
  const d = normalize(sub(e, s));
  const n: Vec2 = [-d[1], d[0]];
  const tick = 6 * px;
  const mid = lerp(s, e, 0.5);
  let ang = (Math.atan2(d[1], d[0]) * 180) / Math.PI;
  if (ang > 90) ang -= 180;
  if (ang <= -90) ang += 180;
  const label = add(mid, scale(n, Math.sign(a.offset || 1) * 9 * px));
  return (
    <g stroke={color} strokeWidth={1.2 * px}>
      <line x1={a.start[0]} y1={a.start[1]} x2={s[0]} y2={s[1]} strokeDasharray={`${3 * px} ${2 * px}`} />
      <line x1={a.end[0]} y1={a.end[1]} x2={e[0]} y2={e[1]} strokeDasharray={`${3 * px} ${2 * px}`} />
      <line x1={s[0]} y1={s[1]} x2={e[0]} y2={e[1]} />
      {[s, e].map((p, i) => (
        <line key={i} x1={p[0] - (d[0] + n[0]) * tick} y1={p[1] - (d[1] + n[1]) * tick} x2={p[0] + (d[0] + n[0]) * tick} y2={p[1] + (d[1] + n[1]) * tick} />
      ))}
      <text transform={`translate(${label[0]} ${label[1]}) rotate(${ang})`} fontSize={11 * px} textAnchor="middle" dominantBaseline="middle"
        fill={color} stroke="var(--canvas)" strokeWidth={3 * px} paintOrder="stroke" fontFamily="var(--font)">
        {formatLength(dist(a.start, a.end), unit)}
      </text>
    </g>
  );
}
