import * as THREE from 'three';
import { call, serviceUrl } from '../../engine/service';
import { OMEGA_WIDTH } from './glsl';

export interface PackData {
  mesh: number;
  vertices: number;
  welds: number;
  iterations: number;
  step: number;
  rep: Uint32Array;
  nbrOff: Uint32Array;
  nbr: Uint32Array;
  smoothed: Float32Array;
  delta: Float32Array;
  normal: Float32Array;
  keep: number;
  omega: Float32Array;
}

export interface SkinPack {
  smoothed: Float32Array;
  delta: Float32Array;
  normal: Float32Array;
  omega: Float32Array;
  omegaHeight: number;
}

interface PackReply {
  mesh: number;
  vertices: number;
  welds: number;
  iterations: number;
  step: number;
  rep: string;
  nbr_off: string;
  nbr: string;
  smoothed: string;
  delta: string;
  normal: string;
  omega_keep: number;
  omega: string;
}

export function decode(text: string): ArrayBuffer {
  const bin = atob(text);
  const bytes = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
  return bytes.buffer;
}

const MAGIC = 0x50445246;
const HEADER_WORDS = 16;

export function parsePack(buffer: ArrayBuffer): PackData {
  if (buffer.byteLength < HEADER_WORDS * 4) throw new Error('preview pack is too short');
  const head = new DataView(buffer);
  const word = (i: number): number => head.getUint32(i * 4, true);
  if (word(0) !== MAGIC || word(1) !== 1) throw new Error('preview pack has an unknown layout');
  let at = HEADER_WORDS * 4;
  const u32 = (len: number): Uint32Array => { const a = new Uint32Array(buffer, at, len); at += len * 4; return a; };
  const f32 = (len: number): Float32Array => { const a = new Float32Array(buffer, at, len); at += len * 4; return a; };
  const rep = u32(word(9));
  const nbrOff = u32(word(10));
  const nbr = u32(word(11));
  const smoothed = f32(word(12));
  const delta = f32(word(13));
  const normal = f32(word(14));
  const omega = f32(word(15));
  return { mesh: word(2), vertices: word(3), welds: word(4), iterations: word(5), step: head.getFloat32(6 * 4, true), rep, nbrOff, nbr, smoothed, delta, normal, keep: word(7), omega };
}

export async function fetchPack(mesh: number, iterations: number, step: number): Promise<PackData> {
  const response = await fetch(serviceUrl(`/api/engine/preview_pack?mesh=${mesh}&iterations=${iterations}&step=${step}`), { cache: 'no-store' });
  if (response.ok) return parsePack(await response.arrayBuffer());
  if (response.status >= 400 && response.status < 500 && response.status !== 404 && response.status !== 405) throw new Error(`preview pack ${response.status}`);
  return fetchPackJson(mesh, iterations, step);
}

export async function fetchPackJson(mesh: number, iterations: number, step: number): Promise<PackData> {
  const r = await call<PackReply>('deform.preview_pack', { mesh, iterations, step });
  return {
    mesh: r.mesh,
    vertices: r.vertices,
    welds: r.welds,
    iterations: r.iterations,
    step: r.step,
    rep: new Uint32Array(decode(r.rep)),
    nbrOff: new Uint32Array(decode(r.nbr_off)),
    nbr: new Uint32Array(decode(r.nbr)),
    smoothed: new Float32Array(decode(r.smoothed)),
    delta: new Float32Array(decode(r.delta)),
    normal: new Float32Array(decode(r.normal)),
    keep: r.omega_keep,
    omega: new Float32Array(decode(r.omega)),
  };
}

export async function fetchMask(mesh: number): Promise<{ painted: boolean; mask: Float32Array }> {
  const r = await call<{ painted: boolean; mask: string }>('dq.get', { mesh });
  return { painted: r.painted, mask: new Float32Array(decode(r.mask)) };
}

export function omegaHeight(vertices: number, keep: number): number {
  return Math.max(1, Math.ceil((vertices * keep * 3) / OMEGA_WIDTH));
}

export function toSkinSpace(pack: PackData, bind: THREE.Matrix4): SkinPack {
  const n = pack.vertices;
  const keep = pack.keep;
  const e = bind.elements;
  const identity = bind.equals(new THREE.Matrix4());
  const height = omegaHeight(n, keep);
  const omega = new Float32Array(OMEGA_WIDTH * height * 4);
  const smoothed = new Float32Array(n * 3);
  const delta = new Float32Array(n * 3);
  const normal = new Float32Array(n * 3);
  const normalMatrix = new THREE.Matrix3().setFromMatrix4(bind);
  const v = new THREE.Vector3();
  const b3 = (r: number, c: number): number => e[c * 4 + r] as number;
  const a = [[0, 0, 0], [0, 0, 0], [0, 0, 0]] as number[][];
  const lifted = [[0, 0, 0], [0, 0, 0], [0, 0, 0]] as number[][];
  let row = 0;
  for (let i = 0; i < n; i++) {
    v.set(pack.smoothed[i * 3] as number, pack.smoothed[i * 3 + 1] as number, pack.smoothed[i * 3 + 2] as number).applyMatrix4(bind);
    smoothed[i * 3] = v.x; smoothed[i * 3 + 1] = v.y; smoothed[i * 3 + 2] = v.z;
    const dx = pack.delta[i * 3] as number;
    const dy = pack.delta[i * 3 + 1] as number;
    const dz = pack.delta[i * 3 + 2] as number;
    for (let r = 0; r < 3; r++) delta[i * 3 + r] = b3(r, 0) * dx + b3(r, 1) * dy + b3(r, 2) * dz;
    v.set(pack.normal[i * 3] as number, pack.normal[i * 3 + 1] as number, pack.normal[i * 3 + 2] as number).applyMatrix3(normalMatrix).normalize();
    normal[i * 3] = v.x; normal[i * 3 + 1] = v.y; normal[i * 3 + 2] = v.z;
    if (pack.rep[i] !== i) continue;
    for (let k = 0; k < keep; k++) {
      const from = (row * keep + k) * 11;
      const to = (i * keep + k) * 12;
      const m = (f: number): number => pack.omega[from + 1 + f] as number;
      omega[to] = pack.omega[from] as number;
      if (identity) {
        for (let f = 1; f < 11; f++) omega[to + f] = pack.omega[from + f] as number;
        continue;
      }
      const sym = [[m(0), m(1), m(2)], [m(1), m(3), m(4)], [m(2), m(4), m(5)]];
      const vec = [m(6), m(7), m(8)];
      for (let r = 0; r < 3; r++) {
        for (let c = 0; c < 3; c++) {
          let acc = 0;
          for (let x = 0; x < 3; x++) acc += b3(r, x) * (sym[x] as number[])[c]!;
          (lifted[r] as number[])[c] = acc;
        }
      }
      for (let r = 0; r < 3; r++) {
        for (let c = 0; c < 3; c++) {
          let acc = 0;
          for (let x = 0; x < 3; x++) acc += (lifted[r] as number[])[x]! * b3(c, x);
          (a[r] as number[])[c] = acc;
        }
      }
      const lead = [a[0]![0], a[0]![1], a[0]![2], a[1]![1], a[1]![2], a[2]![2]] as number[];
      lead.forEach((x, f) => { omega[to + 1 + f] = x; });
      for (let r = 0; r < 3; r++) omega[to + 7 + r] = b3(r, 0) * (vec[0] as number) + b3(r, 1) * (vec[1] as number) + b3(r, 2) * (vec[2] as number);
      omega[to + 10] = m(9);
    }
    row++;
  }
  return { smoothed, delta, normal, omega, omegaHeight: height };
}
