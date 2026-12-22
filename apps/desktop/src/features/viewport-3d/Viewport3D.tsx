/**
 * Real-time 3D view of the generated building. Geometry arrives from Rust as
 * flat buffers; each element owns one BufferGeometry, rebuilt only when that
 * element's revision changes (incremental updates).
 */
import { memo, useEffect, useMemo, useRef } from 'react';
import { Canvas, useThree, type ThreeEvent } from '@react-three/fiber';
import { GizmoHelper, GizmoViewport, Grid, OrbitControls } from '@react-three/drei';
import * as THREE from 'three';
import type { OrbitControls as OrbitControlsImpl } from 'three-stdlib';
import { useProject, type SceneEntry } from '../../stores/project';
import { useEditor, type CameraPreset } from '../../stores/editor';
import { useCurrentLevel } from '../../stores/selectors';
import type { Room, Vec2 } from '../../types/model';
import { MaterialPool, buildGeometry } from '../../lib/materials3d';
import { FURNITURE_MIME, placementPose } from '../../lib/furniture';
import { placeFurniture } from '../project/selection';

/** Point lights are costly per pixel: render the nearest few only. */
const MAX_LAMPS = 24;

// One material pool for this view (see lib/materials3d.ts).
const pool = new MaterialPool();

const ElementMesh = memo(function ElementMesh({ entry, material, onPick }: {
  entry: SceneEntry;
  material: THREE.Material;
  onPick: (e: ThreeEvent<MouseEvent>, entry: SceneEntry) => void;
}) {
  // Rebuild geometry only when this element's revision changes.
  const geometry = useMemo(() => buildGeometry(entry.element), [entry.rev]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => () => geometry.dispose(), [geometry]);
  const kind = entry.element.kind;
  return (
    <mesh
      geometry={geometry}
      material={material}
      castShadow={kind !== 'glass' && kind !== 'ceiling' && kind !== 'lampGlow'}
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
    const ray = new THREE.Raycaster();
    const plane = new THREE.Plane(new THREE.Vector3(0, 1, 0), -height);
    target.current = (x, y) => {
      const r = gl.domElement.getBoundingClientRect();
      if (!r.width || !r.height) return null;
      ray.setFromCamera(new THREE.Vector2(((x - r.left) / r.width) * 2 - 1, -((y - r.top) / r.height) * 2 + 1), camera);
      const hit = ray.ray.intersectPlane(plane, new THREE.Vector3());
      return hit ? [hit.x, hit.z] : null;
    };
    return () => { target.current = null; };
  }, [camera, gl, height, target]);
  return null;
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

  const lamps = useMemo(() => {
    const all = (lightInfos ?? []).filter((l) => visibleLevels.has(l.level));
    if (all.length <= MAX_LAMPS) return all;
    // Keep the lamps nearest the middle of the model (a stable choice).
    const d = (l: (typeof all)[number]) => Math.hypot(l.position[0] - center.x, l.position[2] - center.z);
    return [...all].sort((a, b) => d(a) - d(b)).slice(0, MAX_LAMPS);
  }, [lightInfos, visibleLevels, center]);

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

  const roomByKey = useMemo(() => new Map<string, Room>((rooms ?? []).map((r) => [r.key, r])), [rooms]);

  const isSelected = (entry: SceneEntry) => {
    if (!selection) return false;
    const ent = entry.element.entity;
    if (selection.type === 'room') return selection.key === ent && entry.element.kind === 'floor';
    return selection.id === ent;
  };

  const onPick = (e: ThreeEvent<MouseEvent>, entry: SceneEntry) => {
    e.stopPropagation();
    if (e.delta > 4) return; // it was an orbit drag, not a click
    const el = entry.element;
    if (el.kind === 'furniture' || el.kind === 'lampGlow') select({ type: 'furniture', id: el.entity });
    else if (el.kind === 'fence') select({ type: 'fence', id: el.entity });
    else if (el.kind === 'structure') select({ type: 'structure', id: el.entity });
    else if (el.kind === 'wall') select({ type: 'wall', id: el.entity });
    else if (el.kind === 'roof') select({ type: 'roof', id: el.entity });
    else if (el.kind === 'balcony' || (el.kind === 'railing' && useProject.getState().snapshot?.document.balconies[el.entity])) select({ type: 'balcony', id: el.entity });
    else if (el.kind === 'stair' || el.kind === 'railing') select({ type: 'stair', id: el.entity });
    else if (el.kind === 'column') select({ type: 'column', id: el.entity });
    else if (el.kind === 'frame' || el.kind === 'glass' || el.kind === 'doorLeaf') select({ type: 'opening', id: el.entity });
    else if (roomByKey.has(el.entity)) select({ type: 'room', key: el.entity });
  };

  return (
    <div className="relative h-full w-full" data-testid="viewport-3d" onDragOver={onDragOver} onDrop={onDrop}>
      <Canvas
        shadows
        dpr={[1, 2]}
        camera={{ fov: 45, near: 0.05, far: 2000, position: [14, 12, 16] }}
        gl={{ antialias: true, toneMapping: THREE.ACESFilmicToneMapping }}
        onPointerMissed={(e) => e.button === 0 && select(null)}
      >
        <color attach="background" args={[night ? '#141b26' : '#dfe7ec']} />
        <hemisphereLight args={night ? ['#33415c', '#1a1712', 0.12] : ['#eef4ff', '#8a7f70', 0.9]} />
        <Sun center={center} radius={radius} night={night} />
        <DropProjector target={project} height={level?.elevation ?? 0} />
        {lamps.map((l) => (
          <pointLight key={l.id} position={l.position} color={l.color} intensity={l.intensity * (night ? 1 : 0.35)} distance={l.range} decay={2} />
        ))}
        <OrbitControls makeDefault enableDamping dampingFactor={0.12} maxPolarAngle={Math.PI * 0.495} />
        <CameraRig center={center} radius={radius} />
        <mesh rotation-x={-Math.PI / 2} position={[center.x, -0.13, center.z]} receiveShadow>
          <planeGeometry args={[400, 400]} />
          <meshStandardMaterial color="#9fb68a" roughness={1} />
        </mesh>
        <Grid position={[0, -0.125, 0]} args={[200, 200]} cellSize={1} sectionSize={5} cellColor="#8aa078" sectionColor="#6f8a60" fadeDistance={80} infiniteGrid />
        {entries.map((entry) => {
          const el = entry.element;
          if (!visibleLevels.has(el.level)) return null;
          if (el.kind === 'ceiling' && !showCeilings) return null;
          const mat = pool.get(doc?.materials[el.material], el.color, isSelected(entry), el.kind === 'lampGlow');
          return <ElementMesh key={el.key} entry={entry} material={mat} onPick={onPick} />;
        })}
        <GizmoHelper alignment="bottom-right" margin={[64, 64]}>
          <GizmoViewport axisColors={['#c0392b', '#27ae60', '#2c6fbb']} labelColor="white" />
        </GizmoHelper>
      </Canvas>
      <ViewButtons />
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
