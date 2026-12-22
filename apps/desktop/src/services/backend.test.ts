import { describe, expect, it } from 'vitest';
import { decodeBinary } from './backend';

/** Build a payload exactly like `encode_binary` in hds-geometry. */
function encode(json: string, floats: number[], ints: number[]): ArrayBuffer {
  const j = new TextEncoder().encode(json);
  const base = Math.ceil((4 + j.length) / 4) * 4;
  const buf = new ArrayBuffer(base + floats.length * 4 + ints.length * 4);
  new DataView(buf).setUint32(0, j.length, true);
  new Uint8Array(buf, 4, j.length).set(j);
  new Float32Array(buf, base, floats.length).set(floats);
  new Uint32Array(buf, base + floats.length * 4, ints.length).set(ints);
  return buf;
}

describe('decodeBinary', () => {
  it('turns $bin descriptors into typed-array views', () => {
    // 1 vertex: 3 positions, 3 normals, 2 uvs, then 3 indices.
    const buf = encode('{"scene":{"upserts":[{"key":"a","mesh":{"$bin":[0,3,3,2,3]}}]}}', [1, 2, 3, 0, 1, 0, 0.5, 0.25], [0, 0, 0]);
    const out = decodeBinary<{ scene: { upserts: { key: string; mesh: { positions: Float32Array; normals: Float32Array; uvs: Float32Array; indices: Uint32Array } }[] } }>(buf);
    const m = out.scene.upserts[0].mesh;
    expect(Array.from(m.positions)).toEqual([1, 2, 3]);
    expect(Array.from(m.normals)).toEqual([0, 1, 0]);
    expect(Array.from(m.uvs)).toEqual([0.5, 0.25]);
    expect(m.indices).toBeInstanceOf(Uint32Array);
    expect(m.positions.buffer).toBe(buf); // a view, not a copy
  });

  it('handles payloads without meshes (e.g. a no-op command)', () => {
    expect(decodeBinary(encode('null', [], []))).toBeNull();
  });
});
