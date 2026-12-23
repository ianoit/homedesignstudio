/**
 * Three.js materials for model materials. Each view (3D viewport, elevation)
 * owns a pool so one view's eviction never disposes another view's materials.
 */
import * as THREE from 'three';
import type { Material, SceneElement } from '../types/model';
import { parsePattern, proceduralTexture } from './textures';
import { assetTexture } from './assetTextures';

/** Repeat, turn and shift a tiled texture (`aspect`: picture height / width). */
export function tileMap(map: THREE.Texture, m: Material, aspect: number) {
  const s = Math.max(0.01, m.textureScale);
  map.repeat.set(1 / s, 1 / (s * aspect));
  map.rotation = (m.textureRotation * Math.PI) / 180;
  map.offset.set(-m.textureOffset[0] / s, -m.textureOffset[1] / (s * aspect));
}

export class MaterialPool {
  private cache = new Map<string, THREE.MeshStandardMaterial>();
  /** Keys requested since the last eviction. */
  private used = new Set<string>();

  /**
   * `glow`: a lamp's light-emitting part. `color` is then the light colour
   * (null when the lamp is off) and the surface keeps the material colour.
   */
  /**
   * `twoSidedShadow`: thin one-sided surfaces (floors, ceilings, roofs) must
   * block light from both sides, or lamp light passes through a floor and
   * out under the walls.
   */
  get(m: Material | undefined, color: string | null, highlight: boolean, glow = false, twoSidedShadow = false): THREE.MeshStandardMaterial {
    // Imported image textures load asynchronously: the material is rebuilt
    // once the image is there.
    const own = !!m?.texture?.startsWith('image:');
    const image = own || m?.texture?.startsWith('asset:') ? assetTexture(m!.texture!) : null;
    const key = `${m?.id ?? 'none'}|${m?.color}|${m?.roughness}|${m?.metalness}|${m?.opacity}|${m?.texture}|${m?.textureScale}|${m?.textureRotation}|${m?.textureOffset}|${m?.doubleSided}|${image ? 'img' : ''}|${color ?? ''}|${highlight}|${glow}|${twoSidedShadow}`;
    this.used.add(key);
    let mat = this.cache.get(key);
    if (!mat) {
      const opacity = m?.opacity ?? 1;
      mat = new THREE.MeshStandardMaterial({
        color: new THREE.Color(color ?? m?.color ?? '#cccccc'),
        roughness: m?.roughness ?? 0.8,
        metalness: m?.metalness ?? 0,
        transparent: opacity < 1,
        opacity,
        depthWrite: opacity >= 1,
        side: m?.doubleSided ? THREE.DoubleSide : THREE.FrontSide,
        emissive: highlight ? new THREE.Color('#2f8f76') : new THREE.Color('#000000'),
        emissiveIntensity: highlight ? 0.35 : 0,
      });
      if (twoSidedShadow) mat.shadowSide = THREE.DoubleSide;
      if (glow) {
        mat.color.set(m?.color ?? '#f4efe4');
        if (color) {
          mat.emissive.set(color);
          mat.emissiveIntensity = highlight ? 1.2 : 1.6;
        }
      }
      const pattern = parsePattern(m?.texture ?? null);
      if (pattern && m && !glow) {
        // Texture carries the colour; the material colour becomes white.
        const map = proceduralTexture(pattern, color ?? m.color).clone();
        map.needsUpdate = true;
        tileMap(map, m, 1);
        mat.map = map;
        mat.color.set('#ffffff');
      }
      if (image && own && m && !glow) {
        // The user's own picture, tiled in metres; the colour tints it.
        const map = image.clone();
        const img = image.image as HTMLImageElement;
        tileMap(map, m, img.naturalWidth ? img.naturalHeight / img.naturalWidth : 1);
        map.needsUpdate = true;
        mat.map = map;
      } else if (image && !glow) {
        // Shared texture with the model's own UVs; the colour tints it.
        mat.map = image;
        mat.userData.sharedMap = true;
        if (m?.texture?.toLowerCase().endsWith('.png')) mat.alphaTest = 0.5; // cut-outs (leaves, fences)
      }
      this.cache.set(key, mat);
    }
    return mat;
  }

  /** Dispose materials (and their texture clones) not requested since the last call. */
  evictUnused() {
    for (const [key, mat] of this.cache) {
      if (this.used.has(key)) continue;
      if (!mat.userData.sharedMap) mat.map?.dispose();
      mat.dispose();
      this.cache.delete(key);
    }
    this.used.clear();
  }

  dispose() {
    this.used.clear();
    this.evictUnused();
  }
}

/** BufferGeometry over the typed-array views of a scene element (no copies). */
export function buildGeometry(e: SceneElement): THREE.BufferGeometry {
  const g = new THREE.BufferGeometry();
  g.setAttribute('position', new THREE.BufferAttribute(e.mesh.positions, 3));
  g.setAttribute('normal', new THREE.BufferAttribute(e.mesh.normals, 3));
  g.setAttribute('uv', new THREE.BufferAttribute(e.mesh.uvs, 2));
  g.setIndex(new THREE.BufferAttribute(e.mesh.indices, 1));
  g.computeBoundingSphere();
  g.computeBoundingBox();
  return g;
}
