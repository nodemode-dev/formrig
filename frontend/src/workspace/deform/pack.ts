import { call } from '../../engine/service';

export interface PackData {
  mesh: number;
  vertices: number;
  welds: number;
  iterations: number;
  step: number;
  rep: Uint32Array;
  nbrOff: Uint32Array;
  nbr: Uint32Array;
  triOff: Uint32Array;
  tri: Uint32Array;
  smoothed: Float32Array;
  delta: Float32Array;
  normal: Float32Array;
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
  tri_off: string;
  tri: string;
  smoothed: string;
  delta: string;
  normal: string;
}

export function decode(text: string): ArrayBuffer {
  const bin = atob(text);
  const bytes = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
  return bytes.buffer;
}

export async function fetchPack(mesh: number, iterations: number, step: number): Promise<PackData> {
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
    triOff: new Uint32Array(decode(r.tri_off)),
    tri: new Uint32Array(decode(r.tri)),
    smoothed: new Float32Array(decode(r.smoothed)),
    delta: new Float32Array(decode(r.delta)),
    normal: new Float32Array(decode(r.normal)),
  };
}
