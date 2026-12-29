/**
 * Real-time 3D view of the generated building. Geometry arrives from Rust as
 * flat buffers; each element owns one BufferGeometry, rebuilt only when that
 * element's revision changes (incremental updates).
 */
import { memo, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { Canvas, useFrame, useThree, type ThreeEvent } from '@react-three/fiber';
import { GizmoHelper, GizmoViewport, Grid, OrbitControls, OrthographicCamera, TransformControls } from '@react-three/drei';
import * as THREE from 'three';
import type { OrbitControls as OrbitControlsImpl } from 'three-stdlib';
import { Sky } from 'three/examples/jsm/objects/Sky.js';
import { EffectComposer } from 'three/examples/jsm/postprocessing/EffectComposer.js';
import { RenderPass } from 'three/examples/jsm/postprocessing/RenderPass.js';
import { OutputPass } from 'three/examples/jsm/postprocessing/OutputPass.js';
import { useProject, type SceneEntry } from '../../stores/project';
import { useEditor, type CameraPreset } from '../../stores/editor';
import { useCurrentLevel } from '../../stores/selectors';
import type { Document, LightInfo, SunInfo, Vec2 } from '../../types/model';
import { MaterialPool, buildGeometry } from '../../lib/materials3d';
import { useAssetTextures } from '../../lib/assetTextures';
import { FURNITURE_MIME, placementPose } from '../../lib/furniture';
import { gizmoResult, itemBase, pickLamps, screenToPlan, sectionPlane, selectionForElement } from '../../lib/scene3d';
import { PRESETS, backgroundColor, hemisphere, lampFactor, lampShadowsOn, sunLight, type PresetConfig } from '../../lib/render';
import { AOPass } from '../../lib/ao';
import { DEFAULT_FOV, setViewportHandle } from '../../lib/capture';
import { allSelected, isElement } from '../../lib/multiselect';
import { hideSelection, isolateSelection, placeFurniture, showEverything } from '../project/selection';
import { WalkBar, WalkControls } from './Walk';
import { LightingPanel, SectionPanel, ViewsPanel, toggleNight } from './Panels';
import { reportError } from '../../components/ErrorBoundary';

/**
 * Point lights are costly per pixel, and changing their number recompiles
 * every shader. The viewport keeps a fixed pool and gives it to the lamps
 * nearest to where the camera looks; at night the nearest few cast shadows.
 */
const LAMP_POOL = 16;
/** Spotlights and LED panels share a smaller pool, created only once the
 * project has such lamps. A panel is approximated by a wide spotlight with a
 * soft edge: unlike three.js area lights it can cast shadows, so its light
 * does not leak through walls. */
const SPOT_POOL = 8;
/**
 * Lamp shadow offsets. A larger negative depth bias let lamp light leak
 * under the walls onto the ground outside (checked: the geometry itself
 * is closed); a small depth bias plus a normal offset avoids both the leak
 * and shadow acne.
 */
const LAMP_SHADOW_BIAS = -0.0003;
const LAMP_NORMAL_BIAS = 0.02;
/** Half-angle (radians) and edge softness of a panel's light cone. */
const PANEL_CONE = (75 * Math.PI) / 180;
/** Sky light strength (the sky shader's values are physically bright). */
const ENV_INTENSITY = 0.22;

// One material pool for this view (see lib/materials3d.ts).
const pool = new MaterialPool();

/** Fills the cut faces of a section: the inner side of a closed solid, seen
 * through the cut, drawn in one flat dark tone. */
const CAP_MATERIAL = new THREE.MeshBasicMaterial({ color: '#2f2c28', side: THREE.BackSide, toneMapped: false });
const CAP_KINDS = new Set(['wall', 'floor', 'slab', 'column', 'stair', 'roof', 'balcony', 'structure']);
const NO_RAYCAST = () => null;

const ElementMesh = memo(function ElementMesh({ entry, material, onPick, shadow, cap }: {
  entry: SceneEntry;
  material: THREE.Material;
  onPick: (e: ThreeEvent<MouseEvent>, entry: SceneEntry) => void;
  /** Casts shadows (lamps do not: their housing would shade their own light). */
  shadow: boolean;
  /** Fill cut faces (a section is active). */
  cap: boolean;
}) {
  // Rebuild geometry only when this element's revision changes.
  const geometry = useMemo(() => buildGeometry(entry.element), [entry.rev]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => () => geometry.dispose(), [geometry]);
  const kind = entry.element.kind;
  return (
    <>
      <mesh
        geometry={geometry}
        material={material}
        castShadow={shadow && kind !== 'glass' && kind !== 'ceiling' && kind !== 'lampGlow'}
        receiveShadow={kind !== 'glass'}
        onClick={(e) => onPick(e, entry)}
      />
      {cap && CAP_KINDS.has(kind) && <mesh geometry={geometry} material={CAP_MATERIAL} raycast={NO_RAYCAST} />}
    </>
  );
});

function CameraRig({ center, radius }: { center: THREE.Vector3; radius: number }) {
  const req = useEditor((s) => s.cameraRequest);
  const view = useEditor((s) => s.viewRequest);
  const walking = useEditor((s) => !!s.walk);
  const { camera, controls, size, invalidate } = useThree();
  /** Last orbit position, kept when the camera or controls are replaced. */
  const memory = useRef<{ position: THREE.Vector3; target: THREE.Vector3 } | null>(null);
  const done = useRef({ req: -1, view: -1 });

  const aim = (position: THREE.Vector3, target: THREE.Vector3, fov = DEFAULT_FOV) => {
    const ctl = controls as unknown as OrbitControlsImpl | null;
    camera.position.copy(position);
    camera.up.set(0, 1, 0);
    camera.lookAt(target);
    if (camera instanceof THREE.OrthographicCamera) {
      // Same size on screen as the perspective view has at the target.
      camera.zoom = size.height / (2 * position.distanceTo(target) * Math.tan(THREE.MathUtils.degToRad(fov / 2)));
    } else (camera as THREE.PerspectiveCamera).fov = fov;
    camera.updateProjectionMatrix();
    if (ctl) {
      ctl.target.copy(target);
      ctl.update();
    }
    memory.current = { position: position.clone(), target: target.clone() };
    invalidate();
  };

  useEffect(() => {
    if (walking || !controls) return;
    if (view && done.current.view !== view.n) {
      done.current = { req: req.n, view: view.n };
      aim(new THREE.Vector3(...view.view.position), new THREE.Vector3(...view.view.target), view.view.fov);
      return;
    }
    if (done.current.req !== req.n || !memory.current) {
      done.current.req = req.n;
      // A view that is higher than wide (split view) needs more distance.
      const r = Math.max(radius, 6) * 1.9 * Math.min(Math.max(1, size.height / Math.max(size.width, 1)), 3);
      const dirs: Record<CameraPreset, [number, number, number]> = {
        perspective: [0.9, 0.75, 1.1],
        top: [0, 1, 0.0001],
        front: [0, 0.15, 1],
        back: [0, 0.15, -1],
        left: [-1, 0.15, 0],
        right: [1, 0.15, 0],
      };
      const d = [...dirs[req.preset]] as [number, number, number];
      // Without perspective a side view can look exactly level.
      if (camera instanceof THREE.OrthographicCamera && req.preset !== 'perspective' && req.preset !== 'top') d[1] = 0.0001;
      aim(center.clone().add(new THREE.Vector3(...d).normalize().multiplyScalar(r)), center);
      return;
    }
    // New camera or controls (projection switched, walk ended): stay put.
    aim(memory.current.position, memory.current.target);
  }, [req.n, view?.n, controls, camera, walking]); // eslint-disable-line react-hooks/exhaustive-deps

  useFrame(() => {
    const ctl = controls as unknown as OrbitControlsImpl | null;
    if (walking || !ctl || !memory.current) return;
    memory.current.position.copy(camera.position);
    memory.current.target.copy(ctl.target);
  });
  return null;
}

/** Cuts the whole model open along a plane. */
function SectionCut() {
  const section = useEditor((s) => s.section);
  const { gl, invalidate } = useThree();
  useEffect(() => {
    gl.clippingPlanes = section ? [sectionPlane(section)] : [];
    invalidate();
    return () => {
      gl.clippingPlanes = [];
    };
  }, [section, gl, invalidate]);
  return null;
}

/** Reports a lost WebGL context (GPU reset, driver update, sleep). */
function ContextWatch({ onLost }: { onLost: () => void }) {
  const gl = useThree((s) => s.gl);
  useEffect(() => {
    const el = gl.domElement;
    const lost = (e: Event) => {
      e.preventDefault();
      onLost();
    };
    el.addEventListener('webglcontextlost', lost);
    return () => el.removeEventListener('webglcontextlost', lost);
  }, [gl, onLost]);
  return null;
}

/** Lets exports render pictures from this view's scene (lib/capture.ts). */
function CaptureHandle() {
  const { gl, scene, camera, controls, invalidate } = useThree();
  useEffect(() => {
    const ctl = controls as unknown as OrbitControlsImpl | null;
    setViewportHandle({
      gl,
      scene,
      camera: camera as THREE.PerspectiveCamera | THREE.OrthographicCamera,
      // While walking there is no orbit target: a point ahead of the eyes.
      target: () => (ctl ? ctl.target.clone() : camera.getWorldDirection(new THREE.Vector3()).multiplyScalar(3).add(camera.position)),
      invalidate,
    });
    return () => setViewportHandle(null);
  }, [gl, scene, camera, controls, invalidate]);
  return null;
}

/** Applies a quality preset and the exposure to the renderer. */
function RenderSetup({ cfg, exposure }: { cfg: PresetConfig; exposure: number }) {
  const { gl, scene, setDpr, invalidate } = useThree();
  useEffect(() => {
    gl.shadowMap.enabled = cfg.shadows;
    gl.shadowMap.type = cfg.shadowType;
    gl.shadowMap.needsUpdate = true;
    // Shadow settings are compiled into the shaders.
    scene.traverse((o) => {
      const m = (o as THREE.Mesh).material;
      for (const mat of Array.isArray(m) ? m : m ? [m] : []) mat.needsUpdate = true;
    });
    setDpr(cfg.dpr);
    invalidate();
  }, [cfg, gl, scene, setDpr, invalidate]);
  useEffect(() => {
    gl.toneMappingExposure = exposure;
    invalidate();
  }, [exposure, gl, invalidate]);
  return null;
}

/** Ambient occlusion: the composer takes over rendering while mounted. */
function Effects({ samples, msaa }: { samples: number; msaa: number }) {
  const { gl, scene, camera, size } = useThree();
  const dpr = useThree((s) => s.viewport.dpr);
  const composer = useMemo(() => {
    const target = new THREE.WebGLRenderTarget(1, 1, { type: THREE.HalfFloatType, samples: Math.min(msaa, gl.capabilities.maxSamples) });
    const c = new EffectComposer(gl, target);
    c.addPass(new RenderPass(scene, camera));
    const ao = new AOPass(scene, camera, 1, 1, samples);
    c.addPass(ao);
    c.addPass(new OutputPass());
    return c;
  }, [gl, scene, camera, samples, msaa]);
  useEffect(() => {
    composer.setPixelRatio(dpr);
    composer.setSize(size.width, size.height);
  }, [composer, size, dpr]);
  useEffect(() => () => composer.dispose(), [composer]);
  useFrame(() => composer.render(), 1);
  return null;
}

/** Physical sky behind the model, lit by the sun. */
function SkyDome({ sun, visible }: { sun: SunInfo; visible: boolean }) {
  const sky = useMemo(() => {
    const s = new Sky();
    s.scale.setScalar(950);
    s.userData.noAO = true;
    const u = s.material.uniforms;
    // Haze of a turbidity of 6 (three.js folds turbidity into mieCoefficient).
    u.rayleigh.value = 1.6;
    u.mieCoefficient.value = 0.004 * 3;
    u.mieDirectionalG.value = 0.78;
    return s;
  }, []);
  useEffect(() => () => {
    sky.geometry.dispose();
    sky.material.dispose();
  }, [sky]);
  sky.material.uniforms.sunPosition.value.set(...sun.direction);
  return <primitive object={sky} visible={visible} />;
}

/** Sky light and reflections: the sky (and a ground) baked into an environment map. */
function SkyEnvironment({ sun, enabled }: { sun: SunInfo; enabled: boolean }) {
  const { gl, scene, invalidate } = useThree();
  const key = sun.direction.map((c) => c.toFixed(2)).join(',');
  useEffect(() => {
    if (!enabled || sun.daylight <= 0.02) {
      scene.environment = null;
      invalidate();
      return;
    }
    const env = new THREE.Scene();
    const sky = new Sky();
    sky.scale.setScalar(100);
    const u = sky.material.uniforms;
    // Haze of a turbidity of 6 (three.js folds turbidity into mieCoefficient).
    u.rayleigh.value = 1.6;
    u.mieCoefficient.value = 0.004 * 3;
    u.mieDirectionalG.value = 0.78;
    u.sunPosition.value.set(...sun.direction);
    env.add(sky);
    const ground = new THREE.Mesh(new THREE.CircleGeometry(90, 32), new THREE.MeshBasicMaterial({ color: '#6d6a5e', side: THREE.DoubleSide }));
    ground.rotation.x = -Math.PI / 2;
    ground.position.y = -1;
    env.add(ground);
    const pmrem = new THREE.PMREMGenerator(gl);
    const rt = pmrem.fromScene(env, 0.02, 0.1, 500);
    scene.environment = rt.texture;
    scene.environmentIntensity = ENV_INTENSITY * sun.daylight;
    invalidate();
    return () => {
      if (scene.environment === rt.texture) scene.environment = null;
      rt.dispose();
      pmrem.dispose();
      sky.geometry.dispose();
      sky.material.dispose();
      ground.geometry.dispose();
      (ground.material as THREE.Material).dispose();
    };
  }, [key, enabled, gl, scene, invalidate]); // eslint-disable-line react-hooks/exhaustive-deps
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
function Lamps({ lights, factor, shadows }: { lights: LightInfo[]; factor: number; shadows: number }) {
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
            intensity={l ? l.intensity * factor : 0}
            distance={l ? l.range : 1}
            decay={2}
            castShadow={i < shadows && !!l}
            shadow-mapSize={[512, 512]}
            shadow-bias={LAMP_SHADOW_BIAS}
            shadow-normalBias={LAMP_NORMAL_BIAS}
            shadow-camera-near={0.05}
          />
        );
      })}
    </>
  );
}

/** Spotlights (recessed downlights) and LED panels, pointing straight down. */
function Spots({ lights, factor, shadows }: { lights: LightInfo[]; factor: number; shadows: number }) {
  const refs = useRef<(THREE.SpotLight | null)[]>([]);
  const invalidate = useThree((s) => s.invalidate);
  const controls = useThree((s) => s.controls) as unknown as OrbitControlsImpl | null;
  const t = controls?.target;
  const chosen = useMemo(() => pickLamps(lights, t ? [t.x, t.y, t.z] : [0, 0, 0], SPOT_POOL), [lights, t?.x, t?.y, t?.z]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => {
    refs.current.forEach((sl, i) => {
      const l = chosen[i];
      if (!sl) return;
      if (l) sl.target.position.set(l.position[0], l.position[1] - 1, l.position[2]);
      sl.target.updateMatrixWorld();
    });
    invalidate();
  }, [chosen, invalidate]);
  return (
    <>
      {Array.from({ length: SPOT_POOL }, (_, i) => {
        const l = chosen[i];
        return (
          <spotLight
            key={i}
            ref={(r) => { refs.current[i] = r; }}
            position={l ? l.position : [0, -100, 0]}
            color={l ? l.color : '#000000'}
            intensity={l ? l.intensity * factor : 0}
            distance={l ? l.range : 1}
            angle={!l ? 0.5 : l.kind === 'panel' ? PANEL_CONE : Math.min(Math.PI / 2 - 0.01, (l.beam * Math.PI) / 360)}
            penumbra={l?.kind === 'panel' ? 1 : 0.45}
            decay={2}
            castShadow={i < shadows && !!l}
            shadow-mapSize={[512, 512]}
            shadow-bias={LAMP_SHADOW_BIAS}
            shadow-normalBias={LAMP_NORMAL_BIAS}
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

function Sun({ center, radius, sun, cfg }: { center: THREE.Vector3; radius: number; sun: SunInfo; cfg: PresetConfig }) {
  const light = useRef<THREE.DirectionalLight>(null);
  const r = Math.max(radius, 8) * 1.5;
  const look = sunLight(sun);
  useEffect(() => {
    const l = light.current;
    if (!l) return;
    l.target.position.copy(center);
    l.target.updateMatrixWorld();
    const cam = l.shadow.camera;
    cam.left = -r; cam.right = r; cam.top = r; cam.bottom = -r; cam.near = 0.5; cam.far = r * 6;
    cam.updateProjectionMatrix();
  }, [center, r]);
  useEffect(() => {
    const l = light.current;
    if (!l) return;
    // A new map size needs a new shadow map.
    l.shadow.mapSize.set(cfg.sunShadow, cfg.sunShadow);
    l.shadow.map?.dispose();
    l.shadow.map = null;
  }, [cfg.sunShadow]);
  // Moonlight comes from high above; the sun from where it stands.
  const d = sun.daylight > 0.02 ? sun.direction : [0.3, 0.9, 0.3];
  const dist = r * 3;
  return (
    <directionalLight
      ref={light}
      position={[center.x + d[0] * dist, center.y + Math.max(0.05, d[1]) * dist, center.z + d[2] * dist]}
      intensity={look.intensity}
      color={look.color}
      castShadow={cfg.shadows && look.shadows}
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
  const { selection, extra, select, activeView, capturing, presetOverride, projection, walk, section, hidden, isolated } = useEditor();
  // Walking shows the house as built: ceilings and every floor.
  const showCeilings = useEditor((s) => s.showCeilings) || !!walk;
  const cutAbove = useEditor((s) => s.cutAbove) && !walk;
  const ortho = projection === 'orthographic' && !walk;
  const [openDoors, setOpenDoors] = useState<string[]>([]);
  const level = useCurrentLevel();
  const lightInfos = useProject((s) => s.snapshot?.lights);
  const projectSun = useProject((s) => s.snapshot?.sun);
  const viewSuns = useProject((s) => s.snapshot?.viewSuns);
  const render = doc?.render;
  const cfg = PRESETS[presetOverride ?? render?.preset ?? 'standard'];
  const sun: SunInfo = (activeView && viewSuns?.[activeView]) || projectSun || FALLBACK_SUN;
  // The sky dome only makes sense with perspective.
  const daySky = cfg.environment && sun.daylight > 0.02 && !ortho;
  const factor = lampFactor(sun);
  const lampShadows = cfg.shadows && lampShadowsOn(sun) ? cfg.lampShadows : 0;
  const project = useRef<((x: number, y: number) => Vec2 | null) | null>(null);
  // A lost graphics context: show a notice; restarting remounts the canvas.
  const [contextLost, setContextLost] = useState(false);
  const [canvasKey, setCanvasKey] = useState(0);
  const onContextLost = useCallback(() => {
    setContextLost(true);
    reportError('3D view', new Error('WebGL context lost'));
  }, []);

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

  const lamps = useMemo(
    () => (lightInfos ?? []).filter((l) => visibleLevels.has(l.level) && !hidden.includes(l.id) && (!isolated || isolated.includes(l.id))),
    [lightInfos, visibleLevels, hidden, isolated],
  );
  const points = useMemo(() => lamps.filter((l) => l.kind === 'point'), [lamps]);
  const spots = useMemo(() => lamps.filter((l) => l.kind !== 'point'), [lamps]);
  const lampIds = useMemo(() => new Set(Object.values(doc?.furniture ?? {}).filter((f) => f.light).map((f) => f.id)), [doc]);

  // Gizmo for the selected furniture item or canopy/pergola.
  const [gizmoMode, setGizmoMode] = useState<'translate' | 'rotate'>('translate');
  const gizmoBusy = useRef(0);
  const gizmoItem: GizmoItem | null = useMemo(() => {
    if (!doc || !selection || !('id' in selection) || extra.length || walk) return null;
    if (selection.type === 'furniture' && doc.furniture[selection.id]) return { kind: 'furniture', f: doc.furniture[selection.id] };
    if (selection.type === 'structure' && doc.structures[selection.id]) return { kind: 'structure', s: doc.structures[selection.id] };
    return null;
  }, [doc, selection, extra, walk]);
  const gizmoId = gizmoItem ? (gizmoItem.kind === 'furniture' ? gizmoItem.f.id : gizmoItem.s.id) : null;
  const gizmoVisible = !capturing && !!gizmoItem && visibleLevels.has(gizmoItem.kind === 'furniture' ? gizmoItem.f.level : gizmoItem.s.level);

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

  const selectedIds = useMemo(() => new Set(allSelected({ selection, extra }).map((e) => e.id)), [selection, extra]);
  const isSelected = (entry: SceneEntry) => {
    if (!selection || capturing || walk) return false;
    const ent = entry.element.entity;
    if (selection.type === 'room') return selection.key === ent && entry.element.kind === 'floor';
    return selection.id === ent || selectedIds.has(ent);
  };

  const onPick = (e: ThreeEvent<MouseEvent>, entry: SceneEntry) => {
    // Cut away by the section: let the click reach what is visible behind.
    if (section && sectionPlane(section).distanceToPoint(e.point) < 0) return;
    e.stopPropagation();
    if (e.delta > 4 || walk) return; // an orbit drag or looking around, not a click
    if (!doc) return;
    const sel = selectionForElement(entry.element, doc, roomKeys);
    if (sel && e.nativeEvent.shiftKey && isElement(sel)) useEditor.getState().toggleSelect(sel);
    else if (sel) select(sel);
  };

  const renderEntry = (entry: SceneEntry) => {
    const el = entry.element;
    const mat = pool.get(doc?.materials[el.material], el.color, isSelected(entry), el.kind === 'lampGlow', THIN_KINDS.has(el.kind));
    return <ElementMesh key={el.key} entry={entry} material={mat} onPick={onPick} shadow={!lampIds.has(el.entity)} cap={!!section} />;
  };
  const shown = entries.filter((entry) => {
    const el = entry.element;
    if (hidden.includes(el.entity) || (isolated && !isolated.includes(el.entity))) return false;
    if (walk && el.kind === 'doorLeaf' && openDoors.includes(el.entity)) return false;
    return visibleLevels.has(el.level) && !(el.kind === 'ceiling' && !showCeilings);
  });
  const onGizmoItem = (entry: SceneEntry) => gizmoVisible && entry.element.entity === gizmoId;

  return (
    <div className="relative h-full w-full" data-testid="viewport-3d" onDragOver={onDragOver} onDrop={onDrop}>
      <Canvas
        key={canvasKey}
        shadows
        // Render only when something changes (camera, model, gizmo): lamp
        // shadows are costly and an idle view should not use the GPU.
        frameloop="demand"
        dpr={[1, 2]}
        camera={{ fov: DEFAULT_FOV, near: 0.05, far: 2000, position: [14, 12, 16] }}
        gl={{ antialias: true, toneMapping: THREE.ACESFilmicToneMapping }}
        onPointerMissed={(e) => {
          // A click on the gizmo handles hits no model mesh: keep the selection.
          if (e.button === 0 && !walk && !e.shiftKey && performance.now() - gizmoBusy.current > 400) select(null);
        }}
      >
        <color attach="background" args={[backgroundColor(sun)]} />
        <RenderSetup cfg={cfg} exposure={render?.exposure ?? 1} />
        <CaptureHandle />
        <ContextWatch onLost={onContextLost} />
        <SkyDome sun={sun} visible={daySky} />
        <SkyEnvironment sun={sun} enabled={cfg.environment} />
        <hemisphereLight args={hemisphere(sun, cfg.environment)} />
        {/* Daylight bouncing off the floors: only reaches surfaces facing down, so ceilings do not look black. */}
        {showCeilings && <hemisphereLight args={['#000000', '#fff4e6', BOUNCE * sun.daylight]} />}
        <Sun center={center} radius={radius} sun={sun} cfg={cfg} />
        <DropProjector target={project} height={level?.elevation ?? 0} />
        <Lamps lights={points} factor={factor} shadows={lampShadows} />
        {spots.length > 0 && <Spots lights={spots} factor={factor} shadows={lampShadows} />}
        {cfg.aoSamples > 0 && <Effects samples={cfg.aoSamples} msaa={cfg.msaa} />}
        {ortho && <OrthographicCamera makeDefault near={-500} far={2000} />}
        {walk ? (
          <WalkControls from={walk.from} start={walk.n} onDoors={setOpenDoors} />
        ) : (
          <OrbitControls makeDefault enableDamping dampingFactor={0.12} maxPolarAngle={Math.PI * 0.495} />
        )}
        <SectionCut />
        <CameraRig center={center} radius={radius} />
        <mesh rotation-x={-Math.PI / 2} position={[center.x, -0.13, center.z]} receiveShadow>
          <planeGeometry args={[400, 400]} />
          <meshStandardMaterial color="#9fb68a" roughness={1} />
        </mesh>
        {!capturing && (
          <Grid position={[0, -0.125, 0]} args={[200, 200]} cellSize={1} sectionSize={5} cellColor={sun.daylight < 0.3 ? '#1d2531' : '#8aa078'} sectionColor={sun.daylight < 0.3 ? '#273141' : '#6f8a60'} fadeDistance={80} infiniteGrid />
        )}
        {shown.filter((e) => !onGizmoItem(e)).map(renderEntry)}
        {gizmoVisible && gizmoItem && doc && (
          <ItemGizmo key={gizmoId} item={gizmoItem} doc={doc} mode={gizmoMode} onBusy={() => { gizmoBusy.current = performance.now(); }}>
            {shown.filter(onGizmoItem).map(renderEntry)}
          </ItemGizmo>
        )}
        {!capturing && (
          <GizmoHelper alignment="bottom-right" margin={[64, 64]}>
            <GizmoViewport axisColors={['#c0392b', '#27ae60', '#2c6fbb']} labelColor="white" />
          </GizmoHelper>
        )}
      </Canvas>
      {walk ? <WalkBar /> : <ViewButtons sun={sun} center={center} radius={radius} />}
      {contextLost && (
        <div className="context-lost" data-testid="context-lost">
          <strong>The 3D view lost its graphics connection.</strong>
          <span>This can happen after the computer sleeps or the graphics driver restarts. Your project is safe.</span>
          <button className="btn btn-primary px-4" onClick={() => { setContextLost(false); setCanvasKey((k) => k + 1); }}>Restart 3D view</button>
        </div>
      )}
      {gizmoVisible && (
        <div className="absolute bottom-3 left-3 flex gap-1" data-testid="gizmo-modes">
          <button className={`chip ${gizmoMode === 'translate' ? 'chip-on' : ''}`} onClick={() => setGizmoMode('translate')} title="Drag the arrows to move (Alt: no wall snapping)">Move</button>
          <button className={`chip ${gizmoMode === 'rotate' ? 'chip-on' : ''}`} onClick={() => setGizmoMode('rotate')} title="Drag the ring to turn (15° steps)">Turn</button>
        </div>
      )}
    </div>
  );
}

/** One-sided surfaces that must block light from both sides. */
/** Strength of the light reflected onto ceilings by day. */
const BOUNCE = 2.2;
const THIN_KINDS = new Set(['floor', 'ceiling', 'slab', 'roof', 'balcony']);

/** Used until the first snapshot arrives (tests, startup). */
const FALLBACK_SUN: SunInfo = { azimuth: 225, elevation: 45, direction: [-0.5, 0.71, 0.5], daylight: 1, color: '#fff6ea', planDirection: [-0.7, 0.7] };

function ViewButtons({ sun, center, radius }: { sun: SunInfo; center: THREE.Vector3; radius: number }) {
  const { requestCamera, showCeilings, cutAbove, panel3d, activeView, projection, selection, hidden, isolated, section, set } = useEditor();
  const canHide = isElement(selection) || selection?.type === 'room';
  const views: { p: CameraPreset; label: string }[] = [
    { p: 'perspective', label: '3D' },
    { p: 'top', label: 'Top' },
    { p: 'front', label: 'Front' },
    { p: 'back', label: 'Back' },
    { p: 'left', label: 'Left' },
    { p: 'right', label: 'Right' },
  ];
  const night = sun.daylight < 0.25;
  const viewName = useProject((s) => s.snapshot?.document.views.find((v) => v.id === activeView)?.name);
  return (
    <>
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
        <button className={`chip ${night ? 'chip-on' : ''}`} onClick={() => void toggleNight(sun)} title="Switch between evening (lamps on) and daytime" data-testid="night-toggle">
          Night
        </button>
        <button className={`chip ${panel3d === 'lighting' ? 'chip-on' : ''}`} onClick={() => set({ panel3d: panel3d === 'lighting' ? null : 'lighting' })} title="Sun, time of day, place and render quality" data-testid="lighting-toggle">
          Lighting
        </button>
        <button className={`chip ${panel3d === 'views' ? 'chip-on' : ''}`} onClick={() => set({ panel3d: panel3d === 'views' ? null : 'views' })} title="Saved camera views" data-testid="views-toggle">
          Views
        </button>
        <button className={`chip ${projection === 'orthographic' ? 'chip-on' : ''}`} onClick={() => set({ projection: projection === 'orthographic' ? 'perspective' : 'orthographic', activeView: null })} title="Parallel projection: no foreshortening, sizes compare directly" data-testid="ortho-toggle">
          Ortho
        </button>
        <button className={`chip ${section || panel3d === 'section' ? 'chip-on' : ''}`} onClick={() => set({ panel3d: panel3d === 'section' ? null : 'section' })} title="Cut the house open along a plane" data-testid="section-toggle">
          Section
        </button>
        <button className="chip" onClick={() => set({ walk: { from: 'inside', n: 0 }, panel3d: null, activeView: null })} title="Walk through the house at eye level" data-testid="walk-start">
          Walk
        </button>
        {canHide && (
          <>
            <button className="chip" onClick={hideSelection} title="Hide the selected objects in 3D" data-testid="hide-selected">Hide</button>
            <button className="chip" onClick={isolateSelection} title="Show only the selected objects in 3D" data-testid="isolate-selected">Isolate</button>
          </>
        )}
        {(hidden.length > 0 || isolated) && (
          <button className="chip chip-on" onClick={showEverything} title="Show all objects again" data-testid="show-all">
            {isolated ? 'Leave isolation' : `Show ${hidden.length} hidden`}
          </button>
        )}
      </div>
      {activeView && viewName && (
        <div className="absolute bottom-3 left-3 chip chip-on flex items-center gap-1" data-testid="active-view">
          {viewName}
          <button className="ml-1" onClick={() => set({ activeView: null })} title="Back to the project's time of day" aria-label="Leave view">×</button>
        </div>
      )}
      {panel3d === 'lighting' && <LightingPanel sun={sun} />}
      {panel3d === 'views' && <ViewsPanel />}
      {panel3d === 'section' && <SectionPanel center={[center.x, center.y, center.z]} radius={radius} />}
    </>
  );
}
