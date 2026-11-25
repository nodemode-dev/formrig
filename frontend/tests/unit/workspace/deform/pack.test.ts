import * as THREE from 'three';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const service = vi.hoisted(() => ({ call: vi.fn(), serviceUrl: vi.fn() }));
vi.mock('@src/engine/service', () => service);

import { OMEGA_WIDTH } from '@src/workspace/deform/glsl';
import { decode, fetchMask, fetchPack, fetchPackJson, omegaHeight, parsePack, toSkinSpace, type PackData } from '@src/workspace/deform/pack';

const MAGIC = 0x50445246;

interface Parts {
  mesh?: number;
  vertices?: number;
  welds?: number;
  iterations?: number;
  step?: number;
  keep?: number;
  rep?: number[];
  nbrOff?: number[];
  nbr?: number[];
  smoothed?: number[];
  delta?: number[];
  normal?: number[];
  omega?: number[];
  magic?: number;
  version?: number;
}

function buildPack(p: Parts = {}): ArrayBuffer {
  const rep = p.rep ?? [];
  const nbrOff = p.nbrOff ?? [];
  const nbr = p.nbr ?? [];
  const smoothed = p.smoothed ?? [];
  const delta = p.delta ?? [];
  const normal = p.normal ?? [];
  const omega = p.omega ?? [];
  const words = 16 + rep.length + nbrOff.length + nbr.length + smoothed.length + delta.length + normal.length + omega.length;
  const buffer = new ArrayBuffer(words * 4);
  const view = new DataView(buffer);
  view.setUint32(0, p.magic ?? MAGIC, true);
  view.setUint32(4, p.version ?? 1, true);
  view.setUint32(8, p.mesh ?? 0, true);
  view.setUint32(12, p.vertices ?? 0, true);
  view.setUint32(16, p.welds ?? 0, true);
  view.setUint32(20, p.iterations ?? 0, true);
  view.setFloat32(24, p.step ?? 0, true);
  view.setUint32(28, p.keep ?? 0, true);
  view.setUint32(36, rep.length, true);
  view.setUint32(40, nbrOff.length, true);
  view.setUint32(44, nbr.length, true);
  view.setUint32(48, smoothed.length, true);
  view.setUint32(52, delta.length, true);
  view.setUint32(56, normal.length, true);
  view.setUint32(60, omega.length, true);
  let at = 64;
  for (const v of [...rep, ...nbrOff, ...nbr]) { view.setUint32(at, v, true); at += 4; }
  for (const v of [...smoothed, ...delta, ...normal, ...omega]) { view.setFloat32(at, v, true); at += 4; }
  return buffer;
}

function b64(bytes: ArrayBuffer): string {
  let s = '';
  for (const b of new Uint8Array(bytes)) s += String.fromCharCode(b);
  return btoa(s);
}

function f32b64(values: number[]): string {
  return b64(new Float32Array(values).buffer);
}

function u32b64(values: number[]): string {
  return b64(new Uint32Array(values).buffer);
}

function pack(over: Partial<PackData> = {}): PackData {
  return {
    mesh: 0, vertices: 1, welds: 0, iterations: 0, step: 0,
    rep: new Uint32Array([0]), nbrOff: new Uint32Array(0), nbr: new Uint32Array(0),
    smoothed: new Float32Array([1, 2, 3]), delta: new Float32Array([1, 0, 0]), normal: new Float32Array([0, 0, 1]),
    keep: 0, omega: new Float32Array(0),
    ...over,
  };
}

beforeEach(() => {
  service.call.mockReset();
  service.serviceUrl.mockReset();
  service.serviceUrl.mockImplementation((path: string) => `http://engine${path}`);
});

afterEach(() => {
  vi.unstubAllGlobals();
});

describe('decode', () => {
  it('turns base64 text into the original bytes', () => {
    const bytes = new Uint8Array(decode(btoa(String.fromCharCode(0x41, 0x42, 0xff, 0x00))));
    expect(Array.from(bytes)).toEqual([0x41, 0x42, 0xff, 0x00]);
  });

  it('returns an empty buffer for empty text', () => {
    expect(decode('').byteLength).toBe(0);
  });

  it('round trips float data', () => {
    const out = new Float32Array(decode(f32b64([1.5, -2.25, 1e6])));
    expect(Array.from(out)).toEqual([1.5, -2.25, 1e6]);
  });

  it('throws on text that is not base64', () => {
    expect(() => decode('***not base64***')).toThrow();
  });
});

describe('parsePack', () => {
  it('reads the header fields and the arrays in order', () => {
    const data = parsePack(buildPack({
      mesh: 7, vertices: 2, welds: 1, iterations: 4, step: 0.5, keep: 2,
      rep: [0, 0], nbrOff: [0, 1, 2], nbr: [1, 0],
      smoothed: [1, 2, 3, 4, 5, 6], delta: [0, 0, 1, 0, 1, 0], normal: [0, 1, 0, 1, 0, 0],
      omega: [9, 8, 7],
    }));
    expect(data.mesh).toBe(7);
    expect(data.vertices).toBe(2);
    expect(data.welds).toBe(1);
    expect(data.iterations).toBe(4);
    expect(data.step).toBeCloseTo(0.5);
    expect(data.keep).toBe(2);
    expect(Array.from(data.rep)).toEqual([0, 0]);
    expect(Array.from(data.nbrOff)).toEqual([0, 1, 2]);
    expect(Array.from(data.nbr)).toEqual([1, 0]);
    expect(Array.from(data.smoothed)).toEqual([1, 2, 3, 4, 5, 6]);
    expect(Array.from(data.delta)).toEqual([0, 0, 1, 0, 1, 0]);
    expect(Array.from(data.normal)).toEqual([0, 1, 0, 1, 0, 0]);
    expect(Array.from(data.omega)).toEqual([9, 8, 7]);
  });

  it('accepts a header only pack with every array empty', () => {
    const data = parsePack(buildPack());
    expect(data.vertices).toBe(0);
    expect(data.rep.length).toBe(0);
    expect(data.omega.length).toBe(0);
  });

  it('refuses a buffer shorter than the header', () => {
    expect(() => parsePack(new ArrayBuffer(63))).toThrow('too short');
    expect(() => parsePack(new ArrayBuffer(0))).toThrow('too short');
  });

  it('refuses a wrong magic number', () => {
    expect(() => parsePack(buildPack({ magic: 0x12345678 }))).toThrow('unknown layout');
  });

  it('refuses an unsupported version', () => {
    expect(() => parsePack(buildPack({ version: 2 }))).toThrow('unknown layout');
  });

  it('fails when the declared arrays run past the end of the buffer', () => {
    const good = buildPack({ rep: [0, 1, 2] });
    const cut = good.slice(0, good.byteLength - 4);
    expect(() => parsePack(cut)).toThrow();
  });
});

describe('omegaHeight', () => {
  it('is at least one row for no data', () => {
    expect(omegaHeight(0, 0)).toBe(1);
    expect(omegaHeight(1, 1)).toBe(1);
  });

  it('rounds up the number of rows needed for three values per kept entry', () => {
    expect(omegaHeight(682, 1)).toBe(1);
    expect(omegaHeight(683, 1)).toBe(2);
    expect(omegaHeight(OMEGA_WIDTH, 1)).toBe(3);
    expect(omegaHeight(OMEGA_WIDTH, 2)).toBe(6);
  });

  it('grows with the vertex count', () => {
    expect(omegaHeight(10000, 4)).toBeGreaterThan(omegaHeight(1000, 4));
  });
});

describe('toSkinSpace', () => {
  it('leaves positions and directions unchanged for the identity matrix', () => {
    const out = toSkinSpace(pack(), new THREE.Matrix4());
    expect(Array.from(out.smoothed)).toEqual([1, 2, 3]);
    expect(Array.from(out.delta)).toEqual([1, 0, 0]);
    expect(Array.from(out.normal)).toEqual([0, 0, 1]);
    expect(out.omegaHeight).toBe(1);
    expect(out.omega.length).toBe(OMEGA_WIDTH * 4);
  });

  it('moves positions by a translation but not deltas or normals', () => {
    const bind = new THREE.Matrix4().makeTranslation(10, 20, 30);
    const out = toSkinSpace(pack(), bind);
    expect(Array.from(out.smoothed)).toEqual([11, 22, 33]);
    expect(Array.from(out.delta)).toEqual([1, 0, 0]);
    expect(Array.from(out.normal)).toEqual([0, 0, 1]);
  });

  it('scales positions and deltas and keeps normals at unit length', () => {
    const bind = new THREE.Matrix4().makeScale(2, 3, 4);
    const out = toSkinSpace(pack({ delta: new Float32Array([1, 1, 1]), normal: new Float32Array([1, 0, 0]) }), bind);
    expect(Array.from(out.smoothed)).toEqual([2, 6, 12]);
    expect(Array.from(out.delta)).toEqual([2, 3, 4]);
    expect(out.normal[0]).toBeCloseTo(1);
    expect(Math.hypot(out.normal[0] as number, out.normal[1] as number, out.normal[2] as number)).toBeCloseTo(1);
  });

  it('rotates positions, deltas and normals together', () => {
    const bind = new THREE.Matrix4().makeRotationZ(Math.PI / 2);
    const out = toSkinSpace(pack({ smoothed: new Float32Array([1, 0, 0]), delta: new Float32Array([1, 0, 0]), normal: new Float32Array([1, 0, 0]) }), bind);
    const near = (a: Float32Array, want: number[]): void => want.forEach((w, i) => expect(a[i]).toBeCloseTo(w, 5));
    near(out.smoothed, [0, 1, 0]);
    near(out.delta, [0, 1, 0]);
    near(out.normal, [0, 1, 0]);
  });

  it('transforms every vertex independently', () => {
    const bind = new THREE.Matrix4().makeTranslation(0, 0, 5);
    const out = toSkinSpace(pack({
      vertices: 2, rep: new Uint32Array([0, 1]),
      smoothed: new Float32Array([0, 0, 0, 1, 1, 1]), delta: new Float32Array(6), normal: new Float32Array([0, 0, 1, 0, 1, 0]),
    }), bind);
    expect(Array.from(out.smoothed)).toEqual([0, 0, 5, 1, 1, 6]);
    expect(Array.from(out.normal)).toEqual([0, 0, 1, 0, 1, 0]);
  });

  it('copies the omega rows of representative vertices under the identity matrix', () => {
    const row0 = [0.5, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10];
    const out = toSkinSpace(pack({ keep: 1, omega: new Float32Array(row0) }), new THREE.Matrix4());
    expect(Array.from(out.omega.slice(0, 11))).toEqual(row0);
    expect(out.omega[11]).toBe(0);
  });

  it('lifts the omega matrix, vector and constant through a rotation', () => {
    const row = [0.25, 1, 0, 0, 2, 0, 3, 1, 0, 0, 42];
    const bind = new THREE.Matrix4().makeRotationZ(Math.PI / 2);
    const out = toSkinSpace(pack({ keep: 1, omega: new Float32Array(row) }), bind);
    const want = [0.25, 2, 0, 0, 1, 0, 3, 0, 1, 0, 42];
    want.forEach((w, i) => expect(out.omega[i]).toBeCloseTo(w, 4));
  });

  it('skips welded vertices and consumes one omega row per representative', () => {
    const rowA = [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1];
    const rowB = [2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2];
    const out = toSkinSpace(pack({
      vertices: 3, keep: 1, rep: new Uint32Array([0, 0, 2]),
      smoothed: new Float32Array(9), delta: new Float32Array(9), normal: new Float32Array(9),
      omega: new Float32Array([...rowA, ...rowB]),
    }), new THREE.Matrix4());
    expect(Array.from(out.omega.slice(0, 11))).toEqual(rowA);
    expect(Array.from(out.omega.slice(12, 24))).toEqual(new Array(12).fill(0));
    expect(Array.from(out.omega.slice(24, 35))).toEqual(rowB);
  });

  it('uses a stride of keep times twelve floats per vertex', () => {
    const rowA = [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 5];
    const rowB = [2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 6];
    const out = toSkinSpace(pack({ keep: 2, omega: new Float32Array([...rowA, ...rowB]) }), new THREE.Matrix4());
    expect(out.omega[0]).toBe(1);
    expect(out.omega[10]).toBe(5);
    expect(out.omega[12]).toBe(2);
    expect(out.omega[22]).toBe(6);
  });

  it('sizes the omega table from the vertex and keep counts', () => {
    const vertices = 1000;
    const out = toSkinSpace(pack({
      vertices, keep: 2, rep: new Uint32Array(vertices).map((_, i) => i),
      smoothed: new Float32Array(vertices * 3), delta: new Float32Array(vertices * 3), normal: new Float32Array(vertices * 3),
      omega: new Float32Array(vertices * 2 * 11),
    }), new THREE.Matrix4());
    expect(out.omegaHeight).toBe(omegaHeight(vertices, 2));
    expect(out.omega.length).toBe(OMEGA_WIDTH * out.omegaHeight * 4);
  });
});

describe('fetchPack', () => {
  function stubFetch(status: number, body: ArrayBuffer = new ArrayBuffer(0)): ReturnType<typeof vi.fn> {
    const fn = vi.fn(async () => ({ ok: status >= 200 && status < 300, status, arrayBuffer: async () => body }));
    vi.stubGlobal('fetch', fn);
    return fn;
  }

  it('requests the binary preview pack with the mesh, iterations and step', async () => {
    const fn = stubFetch(200, buildPack({ mesh: 3, vertices: 0 }));
    const data = await fetchPack(3, 5, 0.25);
    expect(data.mesh).toBe(3);
    const call = fn.mock.calls[0] as unknown as [string, RequestInit];
    expect(call[0]).toBe('http://engine/api/engine/preview_pack?mesh=3&iterations=5&step=0.25');
    expect(call[1].cache).toBe('no-store');
    expect(service.call).not.toHaveBeenCalled();
  });

  it('throws for a client error such as forbidden', async () => {
    stubFetch(403);
    await expect(fetchPack(1, 1, 1)).rejects.toThrow('preview pack 403');
    expect(service.call).not.toHaveBeenCalled();
  });

  it('falls back to the command route when the binary route is missing or not allowed', async () => {
    for (const status of [404, 405, 500, 503]) {
      service.call.mockReset();
      service.call.mockResolvedValue({
        mesh: 1, vertices: 0, welds: 0, iterations: 2, step: 1, rep: '', nbr_off: '', nbr: '', smoothed: '', delta: '', normal: '', omega_keep: 3, omega: '',
      });
      stubFetch(status);
      const data = await fetchPack(1, 2, 1);
      expect(data.keep).toBe(3);
      expect(service.call).toHaveBeenCalledWith('deform.preview_pack', { mesh: 1, iterations: 2, step: 1 });
    }
  });

  it('propagates a bad body from the binary route', async () => {
    stubFetch(200, new ArrayBuffer(8));
    await expect(fetchPack(1, 1, 1)).rejects.toThrow('too short');
  });
});

describe('fetchPackJson', () => {
  it('decodes every base64 field into typed arrays', async () => {
    service.call.mockResolvedValue({
      mesh: 4, vertices: 2, welds: 1, iterations: 3, step: 0.5,
      rep: u32b64([0, 0]), nbr_off: u32b64([0, 1, 2]), nbr: u32b64([1, 0]),
      smoothed: f32b64([1, 2, 3, 4, 5, 6]), delta: f32b64([0, 0, 0, 1, 1, 1]), normal: f32b64([0, 0, 1, 0, 0, 1]),
      omega_keep: 2, omega: f32b64([7, 8]),
    });
    const data = await fetchPackJson(4, 3, 0.5);
    expect(service.call).toHaveBeenCalledWith('deform.preview_pack', { mesh: 4, iterations: 3, step: 0.5 });
    expect(data.mesh).toBe(4);
    expect(data.keep).toBe(2);
    expect(Array.from(data.rep)).toEqual([0, 0]);
    expect(Array.from(data.nbrOff)).toEqual([0, 1, 2]);
    expect(Array.from(data.nbr)).toEqual([1, 0]);
    expect(Array.from(data.smoothed)).toEqual([1, 2, 3, 4, 5, 6]);
    expect(Array.from(data.omega)).toEqual([7, 8]);
  });

  it('gives the same data as the binary parser for the same content', async () => {
    const parts = { mesh: 2, vertices: 1, welds: 0, iterations: 1, step: 2, keep: 1, rep: [0], nbrOff: [0, 0], nbr: [], smoothed: [1, 2, 3], delta: [4, 5, 6], normal: [0, 1, 0], omega: [1, 2, 3] };
    service.call.mockResolvedValue({
      mesh: 2, vertices: 1, welds: 0, iterations: 1, step: 2, rep: u32b64([0]), nbr_off: u32b64([0, 0]), nbr: '',
      smoothed: f32b64([1, 2, 3]), delta: f32b64([4, 5, 6]), normal: f32b64([0, 1, 0]), omega_keep: 1, omega: f32b64([1, 2, 3]),
    });
    const viaJson = await fetchPackJson(2, 1, 2);
    const viaBinary = parsePack(buildPack(parts));
    expect(viaJson).toEqual(viaBinary);
  });
});

describe('fetchMask', () => {
  it('decodes the painted flag and the mask values', async () => {
    service.call.mockResolvedValue({ painted: true, mask: f32b64([0, 0.5, 1]) });
    const out = await fetchMask(9);
    expect(service.call).toHaveBeenCalledWith('dq.get', { mesh: 9 });
    expect(out.painted).toBe(true);
    expect(Array.from(out.mask)).toEqual([0, 0.5, 1]);
  });

  it('reports an unpainted mesh with an empty mask', async () => {
    service.call.mockResolvedValue({ painted: false, mask: '' });
    const out = await fetchMask(0);
    expect(out.painted).toBe(false);
    expect(out.mask.length).toBe(0);
  });
});
