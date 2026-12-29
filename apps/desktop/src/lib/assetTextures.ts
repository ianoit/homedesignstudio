/**
 * Image textures of imported models (`asset:<asset id>/<file>` material
 * textures). Bytes come from the engine's model data, are decoded once and
 * shared by every material that uses them. Views re-render when
 * `useAssetTextures().version` changes.
 */
import * as THREE from 'three';
import { create } from 'zustand';
import { backend } from '../services/backend';

const textures = new Map<string, THREE.Texture>();
const state = new Map<string, 'loading' | 'ready' | 'failed'>();

export const useAssetTextures = create<{ version: number }>(() => ({ version: 0 }));

/** `asset:<id>/<file>` (model texture) or `image:<id>/<file>` (own picture) → [id, file]. */
export function parseAssetTexture(ref: string | null | undefined): [string, string] | null {
  if (!ref?.startsWith('asset:') && !ref?.startsWith('image:')) return null;
  const rest = ref.slice('asset:'.length);
  const slash = rest.indexOf('/');
  return slash > 0 ? [rest.slice(0, slash), rest.slice(slash + 1)] : null;
}

function mimeOf(file: string): string {
  const e = file.split('.').pop()?.toLowerCase();
  return e === 'png' ? 'image/png' : e === 'webp' ? 'image/webp' : e === 'gif' ? 'image/gif' : e === 'bmp' ? 'image/bmp' : 'image/jpeg';
}

async function load(ref: string, asset: string, file: string) {
  try {
    const bytes = await backend.assetTexture(asset, file);
    const url = URL.createObjectURL(new Blob([bytes as BlobPart], { type: mimeOf(file) }));
    const img = new Image();
    img.src = url;
    await img.decode();
    URL.revokeObjectURL(url);
    const tex = new THREE.Texture(img);
    tex.colorSpace = THREE.SRGBColorSpace;
    tex.wrapS = tex.wrapT = THREE.RepeatWrapping;
    tex.anisotropy = 4;
    tex.needsUpdate = true; // flipY (default): model UVs have v pointing up
    textures.set(ref, tex);
    state.set(ref, 'ready');
  } catch {
    state.set(ref, 'failed');
  }
  useAssetTextures.setState((s) => ({ version: s.version + 1 }));
}

/** Wait until these texture references are loaded (or cannot be), at most `ms`. */
export async function loadAssetTextures(refs: (string | null)[], ms = 5000): Promise<void> {
  const waiting = () => refs.some((r) => {
    if (!parseAssetTexture(r)) return false;
    assetTexture(r!);
    return state.get(r!) === 'loading';
  });
  for (const end = Date.now() + ms; waiting() && Date.now() < end;) await new Promise((r) => setTimeout(r, 30));
}

/** The loaded texture, or null (starting the load on first request). */
export function assetTexture(ref: string): THREE.Texture | null {
  const parsed = parseAssetTexture(ref);
  if (!parsed) return null;
  const st = state.get(ref);
  if (st === 'ready') return textures.get(ref) ?? null;
  if (!st) {
    state.set(ref, 'loading');
    void load(ref, parsed[0], parsed[1]);
  }
  return null;
}

/** Try failed textures again (after a project with the data was opened). */
export function retryFailedAssetTextures() {
  for (const [k, v] of state) if (v === 'failed') state.delete(k);
}

const previews = new Map<string, string>();
/** Small data-URL preview of a loaded texture, tinted like the material. */
export function texturePreview(ref: string, color: string): string | null {
  const key = `${ref}|${color}`;
  const known = previews.get(key);
  if (known) return known;
  const img = assetTexture(ref)?.image as HTMLImageElement | undefined;
  if (!img) return null;
  const canvas = document.createElement('canvas');
  canvas.width = canvas.height = 96;
  const ctx = canvas.getContext('2d');
  if (!ctx) return null;
  const s = Math.min(img.naturalWidth, img.naturalHeight);
  ctx.drawImage(img, 0, 0, s, s, 0, 0, 96, 96);
  ctx.globalCompositeOperation = 'multiply';
  ctx.fillStyle = color;
  ctx.fillRect(0, 0, 96, 96);
  const url = canvas.toDataURL();
  previews.set(key, url);
  return url;
}
