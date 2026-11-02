import type { ShapeName } from './types';

type P3 = [number, number, number];

function loop(points: P3[], out: number[]): void {
  for (let i = 0; i < points.length; i++) {
    const a = points[i] as P3;
    const b = points[(i + 1) % points.length] as P3;
    out.push(...a, ...b);
  }
}

function ring(plane: 'xz' | 'xy' | 'yz', r: number, steps: number): P3[] {
  const pts: P3[] = [];
  for (let i = 0; i < steps; i++) {
    const a = (i / steps) * Math.PI * 2;
    const c = Math.cos(a) * r;
    const s = Math.sin(a) * r;
    pts.push(plane === 'xz' ? [c, 0, s] : plane === 'xy' ? [c, s, 0] : [0, c, s]);
  }
  return pts;
}

function build(shape: ShapeName): number[] {
  const out: number[] = [];
  if (shape === 'circle') loop(ring('xz', 1, 40), out);
  else if (shape === 'square') loop([[-1, 0, -1], [1, 0, -1], [1, 0, 1], [-1, 0, 1]], out);
  else if (shape === 'cube') {
    const c = 0.8;
    const v: P3[] = [[-c, -c, -c], [c, -c, -c], [c, -c, c], [-c, -c, c], [-c, c, -c], [c, c, -c], [c, c, c], [-c, c, c]];
    loop(v.slice(0, 4), out);
    loop(v.slice(4), out);
    for (let i = 0; i < 4; i++) out.push(...(v[i] as P3), ...(v[i + 4] as P3));
  } else if (shape === 'arrow') {
    out.push(0, 0, 0, 0, 1.4, 0);
    const tip: P3 = [0, 2, 0];
    const base: P3[] = [[0.5, 1.4, 0], [-0.5, 1.4, 0], [0, 1.4, 0.5], [0, 1.4, -0.5]];
    for (const b of base) out.push(...b, ...tip);
    loop(base.slice(0, 2).concat(base.slice(2)).sort((a, b) => Math.atan2(a[2], a[0]) - Math.atan2(b[2], b[0])), out);
  } else if (shape === 'sphere') {
    loop(ring('xz', 1, 36), out);
    loop(ring('xy', 1, 36), out);
    loop(ring('yz', 1, 36), out);
  } else if (shape === 'eye') {
    loop(ring('xy', 1, 40), out);
    loop(ring('xy', 0.35, 20), out);
    out.push(-1.5, 0, 0, -1, 0, 0, 1, 0, 0, 1.5, 0, 0, 0, -1.5, 0, 0, -1, 0, 0, 1, 0, 0, 1.5, 0);
  } else if (shape === 'knot') {
    const k = 1;
    const v: P3[] = [[k, 0, 0], [-k, 0, 0], [0, k, 0], [0, -k, 0], [0, 0, k], [0, 0, -k]];
    for (const a of [0, 1]) for (const b of [2, 3]) for (const c of [4, 5]) out.push(...(v[a] as P3), ...(v[b] as P3), ...(v[b] as P3), ...(v[c] as P3), ...(v[c] as P3), ...(v[a] as P3));
  } else if (shape === 'rod') {
    out.push(0, -1.6, 0, 0, 1.6, 0);
    loop(ring('xz', 0.6, 20).map((p): P3 => [p[0], -1.6, p[2]]), out);
    loop(ring('xz', 0.6, 20).map((p): P3 => [p[0], 1.6, p[2]]), out);
  } else {
    const teeth = 12;
    const pts: P3[] = [];
    for (let i = 0; i < teeth; i++) {
      const a0 = (i / teeth) * Math.PI * 2;
      const q = (Math.PI * 2) / teeth / 4;
      for (const [off, r] of [[0, 0.76], [q, 1], [q * 2, 1], [q * 3, 0.76]] as Array<[number, number]>) pts.push([Math.cos(a0 + off) * r, 0, Math.sin(a0 + off) * r]);
    }
    loop(pts, out);
  }
  return out;
}

const cache = new Map<ShapeName, Float32Array>();

export function shapePoints(shape: ShapeName): Float32Array {
  let have = cache.get(shape);
  if (!have) {
    have = new Float32Array(build(shape));
    cache.set(shape, have);
  }
  return have;
}
