/**
 * Pictures for exports, rendered offscreen so the visible views never
 * flicker or resize:
 *
 * - `render3D`: the live 3D scene from any camera at any size (up to the
 *   GPU's limit), with ambient occlusion when asked, tone mapped like the
 *   view itself.
 * - `renderElevation`: an exterior elevation in the elevation editor's
 *   drawing style, on white, with the area it covers (for true-scale sheets).
 * - `patternImages`: the procedural textures in use, as PNGs for 3D export.
 */
import * as THREE from 'three';
import { OutputPass } from 'three/examples/jsm/postprocessing/OutputPass.js';
import type { Document, ElevationFrame } from '../types/model';
import type { SceneEntry } from '../stores/project';
import { AOPass } from './ao';
import { MaterialPool, buildGeometry } from './materials3d';
import { drawPattern, parsePattern } from './textures';
import { DIR3, HIDDEN_KINDS, NO_EDGES, RIGHT3, type ElevSide } from './elevation';

export interface CameraSpec {
  position: [number, number, number];
  target: [number, number, number];
  /** Vertical field of view, degrees. */
  fov: number;
}

/** Field of view of the free 3D camera (degrees). */
export const DEFAULT_FOV = 45;

/** Registered by the 3D view while it is open. */
export interface ViewportHandle {
  gl: THREE.WebGLRenderer;
  scene: THREE.Scene;
  camera: THREE.PerspectiveCamera | THREE.OrthographicCamera;
  target: () => THREE.Vector3;
  invalidate: () => void;
}

let handle: ViewportHandle | null = null;
export const setViewportHandle = (h: ViewportHandle | null) => {
  handle = h;
};
export const viewportHandle = () => handle;

/** The 3D view's current camera, or null when the 3D view is closed. */
export function currentCamera(): CameraSpec | null {
  if (!handle) return null;
  const p = handle.camera.position;
  const t = handle.target();
  return { position: [p.x, p.y, p.z], target: [t.x, t.y, t.z], fov: 'fov' in handle.camera ? handle.camera.fov : DEFAULT_FOV };
}

/**
 * Wait for React and the renderer to catch up (state → props → effects).
 * Each step ends at the next animation frame or after 40 ms, whichever
 * comes first: hidden or minimised windows get no animation frames.
 */
export async function nextFrames(n = 2): Promise<void> {
  for (let i = 0; i < n; i++) {
    await new Promise<void>((resolve) => {
      let done = false;
      const finish = () => {
        if (!done) {
          done = true;
          resolve();
        }
      };
      requestAnimationFrame(finish);
      setTimeout(finish, 40);
    });
  }
}

function pixelsToBlob(px: Uint8Array, w: number, h: number, type: string, quality: number, flip: boolean): Promise<Blob> {
  const canvas = document.createElement('canvas');
  canvas.width = w;
  canvas.height = h;
  const ctx = canvas.getContext('2d')!;
  const img = ctx.createImageData(w, h);
  const row = w * 4;
  for (let y = 0; y < h; y++) {
    const src = flip ? (h - 1 - y) * row : y * row;
    img.data.set(px.subarray(src, src + row), y * row);
  }
  ctx.putImageData(img, 0, 0);
  return new Promise((resolve, reject) => canvas.toBlob((b) => (b ? resolve(b) : reject(new Error('Could not encode the picture.'))), type, quality));
}

export interface Render3DOptions {
  width: number;
  height: number;
  camera?: CameraSpec;
  aoSamples: number;
  type?: 'image/jpeg' | 'image/png';
  quality?: number;
}

/** Render the 3D scene offscreen. The caller prepares the scene (lighting, no gizmos). */
export async function render3D(o: Render3DOptions): Promise<Blob> {
  const h = handle;
  if (!h) throw new Error('Open the 3D view to render pictures.');
  const { gl, scene } = h;
  const max = Math.min(gl.capabilities.maxTextureSize, 8192);
  if (o.width > max || o.height > max) throw new Error(`This computer's graphics can make pictures up to ${max} pixels wide.`);
  const spec = o.camera ?? currentCamera()!;
  const live = h.camera;
  let cam: THREE.PerspectiveCamera | THREE.OrthographicCamera;
  if (!o.camera && live instanceof THREE.OrthographicCamera) {
    // Same height of view as on screen, widened to the picture's shape.
    cam = live.clone();
    const half = ((live.top - live.bottom) / 2 / live.zoom) * (o.width / o.height);
    cam.left = -half * live.zoom;
    cam.right = half * live.zoom;
  } else {
    cam = new THREE.PerspectiveCamera(spec.fov, o.width / o.height, 0.05, 2000);
  }
  cam.position.set(...spec.position);
  cam.up.set(0, 1, 0);
  cam.lookAt(new THREE.Vector3(...spec.target));
  cam.updateProjectionMatrix();
  cam.updateMatrixWorld();
  const color = new THREE.WebGLRenderTarget(o.width, o.height, { type: THREE.HalfFloatType, samples: Math.min(4, gl.capabilities.maxSamples) });
  const mid = new THREE.WebGLRenderTarget(o.width, o.height, { type: THREE.HalfFloatType });
  const out = new THREE.WebGLRenderTarget(o.width, o.height, { type: THREE.UnsignedByteType });
  const output = new OutputPass();
  let ao: AOPass | null = null;
  try {
    gl.setRenderTarget(color);
    gl.clear();
    gl.render(scene, cam);
    let src = color;
    if (o.aoSamples > 0) {
      ao = new AOPass(scene, cam, o.width, o.height, o.aoSamples);
      ao.render(gl, mid, color);
      src = mid;
    }
    output.render(gl, out, src, 0, false);
    const px = new Uint8Array(o.width * o.height * 4);
    gl.readRenderTargetPixels(out, 0, 0, o.width, o.height, px);
    return await pixelsToBlob(px, o.width, o.height, o.type ?? 'image/jpeg', o.quality ?? 0.92, true);
  } finally {
    gl.setRenderTarget(null);
    color.dispose();
    mid.dispose();
    out.dispose();
    output.dispose();
    ao?.dispose();
    h.invalidate();
  }
}

/** Entries an elevation shows: visible floors, nothing inside the building. */
export function elevationEntries(entries: SceneEntry[], doc: Document): SceneEntry[] {
  const visible = new Set(doc.levels.filter((l) => l.visible).map((l) => l.id));
  return entries.filter((e) => visible.has(e.element.level) && !HIDDEN_KINDS.has(e.element.kind));
}

/** Area an elevation picture covers (metres): the building plus a margin. */
export function elevationFrame(side: ElevSide, entries: SceneEntry[]): ElevationFrame | null {
  const r = RIGHT3[side];
  let u0 = Infinity, u1 = -Infinity, v0 = Infinity, v1 = -Infinity;
  for (const { element } of entries) {
    const P = element.mesh.positions;
    for (let i = 0; i < P.length; i += 3) {
      const u = r[0] * P[i] + r[2] * P[i + 2], v = P[i + 1];
      if (u < u0) u0 = u;
      if (u > u1) u1 = u;
      if (v < v0) v0 = v;
      if (v > v1) v1 = v;
    }
  }
  if (!Number.isFinite(u0)) return null;
  return { side, u0: u0 - 0.5, u1: u1 + 0.5, v0: Math.min(v0, 0) - 0.3, v1: v1 + 0.5 };
}

/** Render one elevation at `pxPerM` (capped so neither side exceeds `maxPx`). */
export async function renderElevation(side: ElevSide, entries: SceneEntry[], doc: Document, pxPerM: number, maxPx = 4096): Promise<{ blob: Blob; frame: ElevationFrame } | null> {
  const shown = elevationEntries(entries, doc);
  const frame = elevationFrame(side, shown);
  if (!frame) return null;
  const wm = frame.u1 - frame.u0, hm = frame.v1 - frame.v0;
  const k = Math.min(pxPerM, maxPx / wm, maxPx / hm);
  const w = Math.max(16, Math.round(wm * k)), h = Math.max(16, Math.round(hm * k));
  const canvas = document.createElement('canvas');
  const renderer = new THREE.WebGLRenderer({ canvas, antialias: true, preserveDrawingBuffer: true });
  renderer.setPixelRatio(1);
  renderer.setSize(w, h, false);
  renderer.toneMapping = THREE.ACESFilmicToneMapping;
  renderer.setClearColor('#ffffff', 1);
  const scene = new THREE.Scene();
  const pool = new MaterialPool();
  const geometries: THREE.BufferGeometry[] = [];
  const edgeMat = new THREE.LineBasicMaterial({ color: '#1d1d1b', transparent: true, opacity: 0.45 });
  try {
    const d = DIR3[side], r = RIGHT3[side];
    scene.add(new THREE.HemisphereLight('#f4f7ff', '#9a8f80', 1.1));
    const sun = new THREE.DirectionalLight('#ffffff', 1.8);
    sun.position.set(d[0] * 10 - r[0] * 6, 12, d[2] * 10 - r[2] * 6);
    scene.add(sun);
    for (const e of shown) {
      const el = e.element;
      const g = buildGeometry(el);
      geometries.push(g);
      scene.add(new THREE.Mesh(g, pool.get(doc.materials[el.material], el.color, false, el.kind === 'lampGlow')));
      if (!NO_EDGES.has(el.kind)) {
        const eg = new THREE.EdgesGeometry(g, 25);
        geometries.push(eg);
        scene.add(new THREE.LineSegments(eg, edgeMat));
      }
    }
    // Ground band below the building (drawn far behind it).
    const uc = (frame.u0 + frame.u1) / 2;
    const ground = new THREE.Mesh(new THREE.PlaneGeometry(wm * 2, Math.abs(frame.v0) * 2 + 0.01), new THREE.MeshBasicMaterial({ color: '#e5e0d6', toneMapped: false }));
    geometries.push(ground.geometry);
    ground.position.set(r[0] * uc - d[0] * 400, frame.v0 / 2, r[2] * uc - d[2] * 400);
    ground.lookAt(ground.position.x + d[0], ground.position.y, ground.position.z + d[2]);
    scene.add(ground);
    const cam = new THREE.OrthographicCamera(-wm / 2, wm / 2, hm / 2, -hm / 2, 1, 1000);
    const vc = (frame.v0 + frame.v1) / 2;
    cam.position.set(r[0] * uc + d[0] * 500, vc, r[2] * uc + d[2] * 500);
    cam.up.set(0, 1, 0);
    cam.lookAt(cam.position.x - d[0], vc, cam.position.z - d[2]);
    cam.updateProjectionMatrix();
    renderer.render(scene, cam);
    const blob = await new Promise<Blob>((resolve, reject) => canvas.toBlob((b) => (b ? resolve(b) : reject(new Error('Could not encode the elevation.'))), 'image/jpeg', 0.92));
    return { blob, frame };
  } finally {
    for (const g of geometries) g.dispose();
    edgeMat.dispose();
    pool.dispose();
    renderer.dispose();
    renderer.forceContextLoss();
  }
}

/** Keys (`"<pattern>|<#rrggbb>"`) of the procedural textures the scene uses. */
export function patternKeys(entries: SceneEntry[], doc: Document): string[] {
  const keys = new Set<string>();
  for (const { element: el } of entries) {
    if (el.kind === 'lampGlow') continue;
    const m = doc.materials[el.material];
    const p = parsePattern(m?.texture ?? null);
    if (p && m) keys.add(`${p}|${el.color ?? m.color}`);
  }
  return [...keys].sort();
}

/** A procedural texture as PNG bytes (512 × 512, the size the 3D view uses). */
export async function patternPng(key: string): Promise<Uint8Array> {
  const [pattern, color] = key.split('|');
  const p = parsePattern(`procedural:${pattern}`);
  if (!p) throw new Error(`Unknown pattern ${pattern}`);
  const canvas = document.createElement('canvas');
  canvas.width = canvas.height = 512;
  drawPattern(canvas.getContext('2d')!, p, color);
  const blob = await new Promise<Blob>((resolve, reject) => canvas.toBlob((b) => (b ? resolve(b) : reject(new Error('Could not encode a texture.'))), 'image/png'));
  return new Uint8Array(await blob.arrayBuffer());
}

export const blobBytes = async (b: Blob) => new Uint8Array(await b.arrayBuffer());
