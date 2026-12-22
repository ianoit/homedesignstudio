/**
 * Real-time 3D view of the generated building. Geometry arrives from Rust as
 * flat buffers; each element owns one BufferGeometry, rebuilt only when that
 * element's revision changes (incremental updates).
 */
import { memo, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { Canvas, useFrame, useThree, type ThreeEvent } from '@react-three/fiber';
import { GizmoHelper, GizmoViewport, Grid, OrbitControls, TransformControls } from '@react-three/drei';
import * as THREE from 'three';
import type { OrbitControls as OrbitControlsImpl } from 'three-stdlib';
import { useProject, type SceneEntry } from '../../stores/project';
import { useEditor, type CameraPreset } from '../../stores/editor';
import { useCurrentLevel } from '../../stores/selectors';
import type { Document, LightInfo, Vec2 } from '../../types/model';
import { MaterialPool, buildGeometry } from '../../lib/materials3d';
import { useAssetTextures } from '../../lib/assetTextures';
import { FURNITURE_MIME, placementPose } from '../../lib/furniture';
import { gizmoResult, itemBase, pickLamps, screenToPlan, selectionForElement } from '../../lib/scene3d';
import { placeFurniture } from '../project/selection';

/**
 * Point lights are costly per pixel, and changing their number recompiles
 * every shader. The viewport keeps a fixed pool and gives it to the lamps
 * nearest to where the camera looks; at night the nearest few cast shadows.
 */
const LAMP_POOL = 16;
const LAMP_SHADOWS = 4;

// One material pool for this view (see lib/materials3d.ts).
const pool = new MaterialPool();

const ElementMesh = memo(function ElementMesh({ entry, material, onPick, shadow }: {
  entry: SceneEntry;
  material: THREE.Material;
  onPick: (e: ThreeEvent<MouseEvent>, entry: SceneEntry) => void;
  /** Casts shadows (lamps do not: their housing would shade their own light). */
  shadow: boolean;
}) {
  // Rebuild geometry only when this element's revision changes.
  const geometry = useMemo(() => buildGeometry(entry.element), [entry.rev]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => () => geometry.dispose(), [geometry]);
  const kind = entry.element.kind;
  return (
    <mesh
      geometry={geometry}
      material={material}
      castShadow={shadow && kind !== 'glass' && kind !== 'ceiling' && kind !== 'lampGlow'}
      receiveShadow={kind !== 'glass'}
      onClick={(e) => onPick(e, entry)}
    />
  );
});

function CameraRig({ center, radius }: { center: THREE.Vector3; radius: number }) {
  const req = useEditor((s) => s.cameraRequest);
  const { camera, controls } = useThree();
  const first = useRef(true);
  useEffect(() => {
    const ctl = controls as unknown as OrbitControlsImpl | null;
    const r = Math.max(radius, 6) * 1.9;
    const dirs: Record<CameraPreset, [number, number, number]> = {
      perspective: [0.9, 0.75, 1.1],
      top: [0, 1, 0.0001],
      front: [0, 0.15, 1],
      back: [0, 0.15, -1],
      left: [-1, 0.15, 0],
      right: [1, 0.15, 0],
    };
    const d = new THREE.Vector3(...dirs[req.preset]).normalize().multiplyScalar(r);
    camera.position.copy(center.clone().add(d));
    camera.lookAt(center);
    if (ctl) {
      ctl.target.copy(center);
      ctl.update();
    }
    first.current = false;
    // Only react to explicit requests (and the first frame).
  }, [req.n, controls]); // eslint-disable-line react-hooks/exhaustive-deps
  return null;
}

/** Turns screen points into plan points on a horizontal plane (for drops). */
function DropProjector({ target, height }: { target: React.MutableRefObject<((x: number, y: number) => Vec2 | null) | null>; height: number }) {
  const { camera, gl } = useThree();
  useEffect(() => {
    target.current = (x, y) => screenToPlan(camera, gl.domElement.getBoundingClientRect(), x, y, height);
    return () => { target.current = null; };
  }, [camera, gl, height, target]);
  return null;
}

/** Fixed pool of point lights handed to the lamps nearest the orbit target. */
function Lamps({ lights, night }: { lights: LightInfo[]; night: boolean }) {
  const controls = useThree((s) => s.controls) as unknown as OrbitControlsImpl | null;
  const [chosen, setChosen] = useState<LightInfo[]>(() => lights.slice(0, LAMP_POOL));
  const last = useRef({ at: new THREE.Vector3(Infinity, 0, 0), key: '' });
  const choose = (focus: [number, number, number]) => {
    const next = pickLamps(lights, focus, LAMP_POOL);
    const key = next.map((l) => `${l.id}:${l.color}:${l.intensity}:${l.range}:${l.position.join(',')}`).join('|');
    if (key !== last.current.key) {
      last.current.key = key;
      setChosen(next);
    }
  };
  // Re-pick when lamps change, and when the orbit target has moved 25 cm.
  useEffect(() => {
    const t = controls?.target;
    choose(t ? [t.x, t.y, t.z] : [0, 0, 0]);
  }, [lights]); // eslint-disable-line react-hooks/exhaustive-deps
  useFrame(() => {
    if (lights.length <= 1 || !controls) return;
    const t = controls.target;
    if (t.distanceTo(last.current.at) < 0.25) return;
    last.current.at.copy(t);
    choose([t.x, t.y, t.z]);
  });
  return (
    <>
      {Array.from({ length: LAMP_POOL }, (_, i) => {
        const l = chosen[i];
        return (
          <pointLight
            key={i}
            position={l ? l.position : [0, -100, 0]}
            color={l ? l.color : '#000000'}
            intensity={l ? l.intensity * (night ? 1 : 0.35) : 0}
            distance={l ? l.range : 1}
            decay={2}
            castShadow={night && i < LAMP_SHADOWS && !!l}
            shadow-mapSize={[512, 512]}
            shadow-bias={-0.002}
            shadow-camera-near={0.05}
          />
        );
      })}
    </>
  );
}

type GizmoItem = { kind: 'furniture'; f: NonNullable<Document['furniture'][string]> } | { kind: 'structure'; s: NonNullable<Document['structures'][string]> };

/**
 * Move/turn gizmo for the selected furniture or structure. The item's meshes
 * are drawn inside a group placed at its centre; the gizmo drives the group,
 * and on release the new centre and turn are sent as one command.
 */
function ItemGizmo({ item, doc, mode, children, onBusy }: {
  item: GizmoItem;
  doc: Document;
  mode: 'translate' | 'rotate';
  children: React.ReactNode;
  onBusy: () => void;
}) {
  const outer = useRef<THREE.Group>(null);
  const [target, setTarget] = useState<THREE.Group | null>(null);
  // Stable ref callback: an inline one would set state on every render.
  const attach = useCallback((g: THREE.Group | null) => {
    outer.current = g;
    setTarget(g);
  }, []);
  const alt = useRef(false);
  const pos = item.kind === 'furniture' ? item.f.position : item.s.center;
  const base = itemBase(doc, item);
  const pivot = useMemo(() => new THREE.Vector3(pos[0], base, pos[1]), [pos[0], pos[1], base]); // eslint-disable-line react-hooks/exhaustive-deps
  const rot = item.kind === 'furniture' ? item.f.rotation : item.s.rotation;
  // A new position or turn from the model: put the group back on it.
  useLayoutEffect(() => {
    const g = outer.current;
    if (!g) return;
    g.position.copy(pivot);
    g.rotation.set(0, 0, 0);
  }, [pivot, rot]);
  useEffect(() => {
    const k = (e: KeyboardEvent) => { alt.current = e.altKey; };
    window.addEventListener('keydown', k);
    window.addEventListener('keyup', k);
    return () => { window.removeEventListener('keydown', k); window.removeEventListener('keyup', k); };
  }, []);
  const commit = () => {
    const g = outer.current;
    if (!g) return;
    if (g.position.distanceTo(pivot) < 1e-6 && Math.abs(g.rotation.y) < 1e-9) return;
    const lvl = item.kind === 'furniture' ? item.f.level : item.s.level;
    const walls = Object.values(doc.walls).filter((w) => w.level === lvl);
    const r = gizmoResult(item, { x: g.position.x, z: g.position.z, rotY: g.rotation.y }, walls, alt.current);
    const run = useProject.getState().run;
    const done = item.kind === 'furniture'
      ? run({ type: 'updateFurniture', id: item.f.id, patch: { position: r.position, rotation: r.rotation } })
      : run({ type: 'updateStructure', id: item.s.id, patch: { center: r.position, rotation: r.rotation } });
    // Rejected (e.g. invalid): snap the preview back.
    void done.then((ok) => {
      if (!ok && outer.current) {
        outer.current.position.copy(pivot);
        outer.current.rotation.set(0, 0, 0);
      }
    });
  };
  const grid = doc.settings.gridSize;
  return (
    <>
      <group ref={attach}>
        <group position={[-pivot.x, -pivot.y, -pivot.z]}>{children}</group>
      </group>
      {target && (
        <TransformControls
          object={target}
          mode={mode}
          space="world"
          showY={mode === 'rotate'}
          showX={mode === 'translate'}
          showZ={mode === 'translate'}
          translationSnap={grid > 0 ? grid : null}
          rotationSnap={THREE.MathUtils.degToRad(15)}
          size={0.8}
          onMouseDown={onBusy}
          onMouseUp={() => { onBusy(); commit(); }}
        />
      )}
    </>
  );
}

function Sun({ center, radius, night }: { center: THREE.Vector3; radius: number; night: boolean }) {
  const light = useRef<THREE.DirectionalLight>(null);
  const r = Math.max(radius, 8) * 1.5;
  useEffect(() => {
    const l = light.current;
    if (!l) return;
    l.target.position.copy(center);
    l.target.updateMatrixWorld();
    const cam = l.shadow.camera;
    cam.left = -r; cam.right = r; cam.top = r; cam.bottom = -r; cam.near = 0.5; cam.far = r * 6;
    cam.updateProjectionMatrix();
  }, [center, r]);
  return (
    <directionalLight
      ref={light}
      position={[center.x + r * 0.8, r * 1.6, center.z + r * 1.1]}
      intensity={night ? 0.06 : 2.2}
      color={night ? '#9fb3d9' : '#ffffff'}
      castShadow={!night}
      shadow-mapSize={[2048, 2048]}
      shadow-bias={-0.0004}
      shadow-normalBias={0.02}
    />
  );
}

export function Viewport3D() {
  const scene = useProject((s) => s.scene);
  const sceneVersion = useProject((s) => s.sceneVersion);
  useAssetTextures((s) => s.version); // re-render when an imported texture has loaded
  const doc = useProject((s) => s.snapshot?.document);
  const rooms = useProject((s) => s.snapshot?.rooms);
  const { selection, select, showCeilings, cutAbove, night } = useEditor();
  const level = useCurrentLevel();
  const lightInfos = useProject((s) => s.snapshot?.lights);
  const project = useRef<((x: number, y: number) => Vec2 | null) | null>(null);

  const entries = useMemo(() => Array.from(scene.values()), [scene, sceneVersion]); // eslint-disable-line react-hooks/exhaustive-deps

  const visibleLevels = useMemo(() => {
    const set = new Set<string>();
    if (!doc) return set;
    const curIdx = doc.levels.findIndex((l) => l.id === level?.id);
    doc.levels.forEach((l, i) => {
      if (!l.visible) return;
      if (cutAbove && curIdx >= 0 && i > curIdx) return;
      set.add(l.id);
    });
    return set;
  }, [doc, level, cutAbove]);

  const { center, radius } = useMemo(() => {
    const box = new THREE.Box3();
    for (const e of entries) {
      const p = e.element.mesh.positions;
      for (let i = 0; i < p.length; i += 3) box.expandByPoint(new THREE.Vector3(p[i], p[i + 1], p[i + 2]));
    }
    if (box.isEmpty()) return { center: new THREE.Vector3(5, 0, 4), radius: 8 };
    const c = box.getCenter(new THREE.Vector3());
    c.y = Math.min(c.y, 1.5);
    return { center: c, radius: box.getSize(new THREE.Vector3()).length() / 2 };
    // Recompute framing on structural changes only (not every edit).
  }, [entries.length > 0, doc?.levels.length]); // eslint-disable-line react-hooks/exhaustive-deps

  // After each commit, free GPU materials that are no longer referenced
  // (e.g. after editing a material's colour many times).
  useEffect(() => {
    pool.evictUnused();
  });

  const lamps = useMemo(() => (lightInfos ?? []).filter((l) => visibleLevels.has(l.level)), [lightInfos, visibleLevels]);
  const lampIds = useMemo(() => new Set(Object.values(doc?.furniture ?? {}).filter((f) => f.light).map((f) => f.id)), [doc]);

  // Gizmo for the selected furniture item or canopy/pergola.
  const [gizmoMode, setGizmoMode] = useState<'translate' | 'rotate'>('translate');
  const gizmoBusy = useRef(0);
  const gizmoItem: GizmoItem | null = useMemo(() => {
    if (!doc || !selection || !('id' in selection)) return null;
    if (selection.type === 'furniture' && doc.furniture[selection.id]) return { kind: 'furniture', f: doc.furniture[selection.id] };
    if (selection.type === 'structure' && doc.structures[selection.id]) return { kind: 'structure', s: doc.structures[selection.id] };
    return null;
  }, [doc, selection]);
  const gizmoId = gizmoItem ? (gizmoItem.kind === 'furniture' ? gizmoItem.f.id : gizmoItem.s.id) : null;
  const gizmoVisible = !!gizmoItem && visibleLevels.has(gizmoItem.kind === 'furniture' ? gizmoItem.f.level : gizmoItem.s.level);

  const onDragOver = (e: React.DragEvent) => {
    if (!e.dataTransfer.types.includes(FURNITURE_MIME)) return;
    e.preventDefault();
    e.dataTransfer.dropEffect = 'copy';
  };
  const onDrop = (e: React.DragEvent) => {
    const kind = e.dataTransfer.getData(FURNITURE_MIME);
    if (!kind || !level || !doc) return;
    e.preventDefault();
    useEditor.getState().set({ dragFurniture: null });
    const p = project.current?.(e.clientX, e.clientY);
    if (!p) return;
    const walls = Object.values(doc.walls).filter((w) => w.level === level.id);
    void placeFurniture(level.id, placementPose(kind as Parameters<typeof placementPose>[0], p, walls, { free: e.altKey, gridSize: doc.settings.gridSize }));
  };

  const roomKeys = useMemo(() => new Set((rooms ?? []).map((r) => r.key)), [rooms]);

  const isSelected = (entry: SceneEntry) => {
    if (!selection) return false;
    const ent = entry.element.entity;
    if (selection.type === 'room') return selection.key === ent && entry.element.kind === 'floor';
    return selection.id === ent;
  };

  const onPick = (e: ThreeEvent<MouseEvent>, entry: SceneEntry) => {
    e.stopPropagation();
    if (e.delta > 4) return; // it was an orbit drag, not a click
    if (!doc) return;
    const sel = selectionForElement(entry.element, doc, roomKeys);
    if (sel) select(sel);
  };

  const renderEntry = (entry: SceneEntry) => {
    const el = entry.element;
    const mat = pool.get(doc?.materials[el.material], el.color, isSelected(entry), el.kind === 'lampGlow');
    return <ElementMesh key={el.key} entry={entry} material={mat} onPick={onPick} shadow={!lampIds.has(el.entity)} />;
  };
  const shown = entries.filter((entry) => {
    const el = entry.element;
    return visibleLevels.has(el.level) && !(el.kind === 'ceiling' && !showCeilings);
  });
  const onGizmoItem = (entry: SceneEntry) => gizmoVisible && entry.element.entity === gizmoId;

  return (
    <div className="relative h-full w-full" data-testid="viewport-3d" onDragOver={onDragOver} onDrop={onDrop}>
      <Canvas
        shadows
        // Render only when something changes (camera, model, gizmo): lamp
        // shadows are costly and an idle view should not use the GPU.
        frameloop="demand"
        dpr={[1, 2]}
        camera={{ fov: 45, near: 0.05, far: 2000, position: [14, 12, 16] }}
        gl={{ antialias: true, toneMapping: THREE.ACESFilmicToneMapping }}
        onPointerMissed={(e) => {
          // A click on the gizmo handles hits no model mesh: keep the selection.
          if (e.button === 0 && performance.now() - gizmoBusy.current > 400) select(null);
        }}
      >
        <color attach="background" args={[night ? '#141b26' : '#dfe7ec']} />
        <hemisphereLight args={night ? ['#33415c', '#1a1712', 0.12] : ['#eef4ff', '#8a7f70', 0.9]} />
        <Sun center={center} radius={radius} night={night} />
        <DropProjector target={project} height={level?.elevation ?? 0} />
        <Lamps lights={lamps} night={night} />
        <OrbitControls makeDefault enableDamping dampingFactor={0.12} maxPolarAngle={Math.PI * 0.495} />
        <CameraRig center={center} radius={radius} />
        <mesh rotation-x={-Math.PI / 2} position={[center.x, -0.13, center.z]} receiveShadow>
          <planeGeometry args={[400, 400]} />
          <meshStandardMaterial color="#9fb68a" roughness={1} />
        </mesh>
        <Grid position={[0, -0.125, 0]} args={[200, 200]} cellSize={1} sectionSize={5} cellColor={night ? '#1d2531' : '#8aa078'} sectionColor={night ? '#273141' : '#6f8a60'} fadeDistance={80} infiniteGrid />
        {shown.filter((e) => !onGizmoItem(e)).map(renderEntry)}
        {gizmoVisible && gizmoItem && doc && (
          <ItemGizmo key={gizmoId} item={gizmoItem} doc={doc} mode={gizmoMode} onBusy={() => { gizmoBusy.current = performance.now(); }}>
            {shown.filter(onGizmoItem).map(renderEntry)}
          </ItemGizmo>
        )}
        <GizmoHelper alignment="bottom-right" margin={[64, 64]}>
          <GizmoViewport axisColors={['#c0392b', '#27ae60', '#2c6fbb']} labelColor="white" />
        </GizmoHelper>
      </Canvas>
      <ViewButtons />
      {gizmoVisible && (
        <div className="absolute right-3 top-3 flex gap-1" data-testid="gizmo-modes">
          <button className={`chip ${gizmoMode === 'translate' ? 'chip-on' : ''}`} onClick={() => setGizmoMode('translate')} title="Drag the arrows to move (Alt: no wall snapping)">Move</button>
          <button className={`chip ${gizmoMode === 'rotate' ? 'chip-on' : ''}`} onClick={() => setGizmoMode('rotate')} title="Drag the ring to turn (15° steps)">Turn</button>
        </div>
      )}
    </div>
  );
}

function ViewButtons() {
  const { requestCamera, showCeilings, cutAbove, night, set } = useEditor();
  const views: { p: CameraPreset; label: string }[] = [
    { p: 'perspective', label: '3D' },
    { p: 'top', label: 'Top' },
    { p: 'front', label: 'Front' },
    { p: 'back', label: 'Back' },
    { p: 'left', label: 'Left' },
    { p: 'right', label: 'Right' },
  ];
  return (
    <div className="absolute left-3 top-3 flex flex-wrap gap-1">
      {views.map((v) => (
        <button key={v.p} className="chip" onClick={() => requestCamera(v.p)} title={`${v.label} view`}>
          {v.label}
        </button>
      ))}
      <button className={`chip ${showCeilings ? 'chip-on' : ''}`} onClick={() => set({ showCeilings: !showCeilings })} title="Show or hide ceilings">
        Ceilings
      </button>
      <button className={`chip ${cutAbove ? 'chip-on' : ''}`} onClick={() => set({ cutAbove: !cutAbove })} title="Hide floors above the current floor">
        Cut above
      </button>
      <button className={`chip ${night ? 'chip-on' : ''}`} onClick={() => set({ night: !night })} title="Night: sun down, lamps on" data-testid="night-toggle">
        Night
      </button>
    </div>
  );
}
