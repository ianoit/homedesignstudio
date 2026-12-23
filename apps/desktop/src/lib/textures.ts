/**
 * Offline procedural textures. Each pattern is drawn on a canvas, tinted by
 * the material colour, and cached. Textures tile seamlessly over a square
 * that represents `textureScale` metres (UVs from Rust are in metres).
 */
import * as THREE from 'three';

export const PATTERNS = ['brick', 'wood', 'tiles', 'marble', 'stone', 'concrete', 'speckle', 'roofTiles', 'grass', 'plaster', 'water'] as const;
export type Pattern = (typeof PATTERNS)[number];

export const PATTERN_LABELS: Record<Pattern, string> = {
  brick: 'Brick', wood: 'Wood planks', tiles: 'Square tiles', marble: 'Marble veins', stone: 'Stone',
  concrete: 'Concrete', speckle: 'Speckled', roofTiles: 'Roof tiles', grass: 'Grass', plaster: 'Plaster', water: 'Water ripples',
};

const SIZE = 512;

/** Deterministic PRNG so textures look the same every session. */
function rng(seed: number) {
  let s = seed >>> 0;
  return () => {
    s = (s + 0x6d2b79f5) >>> 0;
    let t = s;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

function shade(hex: string, f: number): string {
  const c = new THREE.Color(hex);
  const hsl = { h: 0, s: 0, l: 0 };
  c.getHSL(hsl);
  c.setHSL(hsl.h, hsl.s, Math.min(1, Math.max(0, hsl.l * f)));
  return `#${c.getHexString()}`;
}

/** Add fine noise; wraps at edges so the result stays tileable. */
function noise(ctx: CanvasRenderingContext2D, r: () => number, amount: number, count = 9000) {
  for (let i = 0; i < count; i++) {
    const a = (r() - 0.5) * amount;
    ctx.fillStyle = a > 0 ? `rgba(255,255,255,${a})` : `rgba(0,0,0,${-a})`;
    ctx.fillRect(Math.floor(r() * SIZE), Math.floor(r() * SIZE), 2, 2);
  }
}

export function drawPattern(ctx: CanvasRenderingContext2D, pattern: Pattern, color: string) {
  const r = rng(PATTERNS.indexOf(pattern) * 7919 + 17);
  const S = SIZE;
  ctx.fillStyle = color;
  ctx.fillRect(0, 0, S, S);
  switch (pattern) {
    case 'brick': {
      const rows = 8, cols = 4, h = S / rows, w = S / cols, mortar = 6;
      ctx.fillStyle = shade(color, 1.5);
      ctx.fillRect(0, 0, S, S);
      for (let y = 0; y < rows; y++) {
        const off = (y % 2) * (w / 2);
        for (let x = -1; x <= cols; x++) {
          ctx.fillStyle = shade(color, 0.85 + r() * 0.3);
          ctx.fillRect(x * w + off + mortar / 2, y * h + mortar / 2, w - mortar, h - mortar);
        }
      }
      noise(ctx, r, 0.12);
      break;
    }
    case 'wood': {
      const planks = 4, ph = S / planks;
      for (let p = 0; p < planks; p++) {
        ctx.fillStyle = shade(color, 0.88 + r() * 0.24);
        ctx.fillRect(0, p * ph, S, ph);
        for (let g = 0; g < 14; g++) {
          ctx.strokeStyle = `rgba(0,0,0,${0.05 + r() * 0.08})`;
          ctx.lineWidth = 1 + r() * 2;
          const y0 = p * ph + r() * ph;
          const amp = 2 + r() * 5, freq = 1 + Math.floor(r() * 3);
          ctx.beginPath();
          for (let x = 0; x <= S; x += 8) ctx.lineTo(x, y0 + Math.sin((x / S) * Math.PI * 2 * freq) * amp);
          ctx.stroke();
        }
        ctx.fillStyle = 'rgba(0,0,0,0.35)';
        ctx.fillRect(0, p * ph, S, 2);
        const joint = Math.floor(r() * S);
        ctx.fillRect(joint, p * ph, 2, ph);
      }
      break;
    }
    case 'tiles': {
      const n = 2, t = S / n;
      ctx.fillStyle = shade(color, 0.75);
      ctx.fillRect(0, 0, S, S);
      for (let i = 0; i < n; i++)
        for (let j = 0; j < n; j++) {
          ctx.fillStyle = shade(color, 0.97 + r() * 0.06);
          ctx.fillRect(i * t + 3, j * t + 3, t - 6, t - 6);
        }
      noise(ctx, r, 0.05);
      break;
    }
    case 'marble': {
      noise(ctx, r, 0.04);
      for (let v = 0; v < 7; v++) {
        ctx.strokeStyle = `rgba(90,90,95,${0.12 + r() * 0.2})`;
        ctx.lineWidth = 0.6 + r() * 2.2;
        let x = r() * S, y = 0;
        ctx.beginPath();
        ctx.moveTo(x, y);
        while (y < S) {
          x += (r() - 0.5) * 40;
          y += 10 + r() * 20;
          ctx.lineTo(x, y);
        }
        ctx.stroke();
      }
      break;
    }
    case 'stone': {
      ctx.fillStyle = shade(color, 0.6);
      ctx.fillRect(0, 0, S, S);
      const rows = 5;
      for (let y = 0; y < rows; y++) {
        let x = -r() * 60;
        while (x < S) {
          const w = 60 + r() * 90, h = S / rows;
          ctx.fillStyle = shade(color, 0.8 + r() * 0.4);
          ctx.beginPath();
          ctx.roundRect(x + 4, y * h + 4, w - 8, h - 8, 10);
          ctx.fill();
          x += w;
        }
      }
      noise(ctx, r, 0.15);
      break;
    }
    case 'concrete': {
      noise(ctx, r, 0.12, 20000);
      ctx.strokeStyle = 'rgba(0,0,0,0.12)';
      ctx.lineWidth = 2;
      ctx.strokeRect(0, 0, S, S);
      for (let i = 0; i < 6; i++) {
        ctx.fillStyle = 'rgba(0,0,0,0.18)';
        ctx.beginPath();
        ctx.arc(S * (0.25 + (i % 2) * 0.5), S * (0.17 + Math.floor(i / 2) * 0.33), 5, 0, Math.PI * 2);
        ctx.fill();
      }
      break;
    }
    case 'speckle':
      noise(ctx, r, 0.6, 25000);
      break;
    case 'roofTiles': {
      const rows = 6, cols = 5, h = S / rows, w = S / cols;
      for (let y = 0; y < rows; y++)
        for (let x = -1; x <= cols; x++) {
          const ox = x * w + (y % 2) * (w / 2);
          const g = ctx.createLinearGradient(0, y * h, 0, (y + 1) * h);
          const base = shade(color, 0.9 + r() * 0.2);
          g.addColorStop(0, shade(base, 1.15));
          g.addColorStop(1, shade(base, 0.7));
          ctx.fillStyle = g;
          ctx.beginPath();
          ctx.roundRect(ox + 2, y * h, w - 4, h - 2, [0, 0, w / 2, w / 2]);
          ctx.fill();
        }
      break;
    }
    case 'grass':
      for (let i = 0; i < 14000; i++) {
        ctx.strokeStyle = shade(color, 0.7 + r() * 0.6);
        const x = r() * S, y = r() * S;
        ctx.beginPath();
        ctx.moveTo(x, y);
        ctx.lineTo(x + (r() - 0.5) * 4, y - 3 - r() * 6);
        ctx.stroke();
      }
      break;
    case 'plaster':
      noise(ctx, r, 0.08, 30000);
      break;
    case 'water': {
      // Crossing waves with whole periods per tile, so the edges match.
      const img = ctx.getImageData(0, 0, S, S);
      const k = (2 * Math.PI) / S;
      for (let y = 0; y < S; y++) {
        for (let x = 0; x < S; x++) {
          const a = Math.sin(k * (3 * x + 2 * y) + 1.5 * Math.sin(k * 2 * y));
          const b = Math.sin(k * (-2 * x + 5 * y) + 1.2 * Math.sin(k * 3 * x));
          const crest = Math.pow(Math.max(0, 1 - Math.abs(a + b) * 0.9), 3);
          const f = 0.92 + 0.06 * a + crest * 0.45;
          const i = (y * S + x) * 4;
          for (let c = 0; c < 3; c++) img.data[i + c] = Math.min(255, img.data[i + c] * f);
        }
      }
      ctx.putImageData(img, 0, 0);
      break;
    }
  }
}

const cache = new Map<string, THREE.CanvasTexture>();

export function parsePattern(texture: string | null): Pattern | null {
  if (!texture?.startsWith('procedural:')) return null;
  const p = texture.slice('procedural:'.length) as Pattern;
  return PATTERNS.includes(p) ? p : null;
}

/** A shared, cached texture. Repeat/rotation are set per material by the caller (on a clone). */
export function proceduralTexture(pattern: Pattern, color: string): THREE.CanvasTexture {
  const key = `${pattern}|${color}`;
  let tex = cache.get(key);
  if (!tex) {
    const canvas = document.createElement('canvas');
    canvas.width = canvas.height = SIZE;
    drawPattern(canvas.getContext('2d')!, pattern, color);
    tex = new THREE.CanvasTexture(canvas);
    tex.wrapS = tex.wrapT = THREE.RepeatWrapping;
    tex.colorSpace = THREE.SRGBColorSpace;
    tex.anisotropy = 8;
    cache.set(key, tex);
  }
  return tex;
}

const swatches = new Map<string, string>();
/** Small data-URL preview for material lists. */
export function swatch(pattern: Pattern | null, color: string): string {
  const key = `${pattern}|${color}`;
  let url = swatches.get(key);
  if (!url) {
    const big = document.createElement('canvas');
    big.width = big.height = SIZE;
    const ctx = big.getContext('2d')!;
    if (pattern) drawPattern(ctx, pattern, color);
    else {
      ctx.fillStyle = color;
      ctx.fillRect(0, 0, SIZE, SIZE);
    }
    const small = document.createElement('canvas');
    small.width = small.height = 64;
    small.getContext('2d')!.drawImage(big, 0, 0, 64, 64);
    url = small.toDataURL();
    swatches.set(key, url);
  }
  return url;
}
