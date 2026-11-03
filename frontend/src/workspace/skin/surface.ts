import * as THREE from 'three';
import type { GLTFParser } from 'three/addons/loaders/GLTFLoader.js';
import type { BrushMode, FalloffShape, Hit, WeightData } from './types';

const STOPS: Array<[number, number, number, number]> = [
  [0, 0.08, 0.16, 0.86],
  [0.25, 0.0, 0.66, 0.92],
  [0.5, 0.12, 0.78, 0.26],
  [0.75, 0.96, 0.88, 0.1],
  [1, 0.9, 0.12, 0.06],
];
const STEPS = 256;
const ZERO_EPS = 1e-4;

function buildRamp(): Float32Array {
  const out = new Float32Array((STEPS + 1) * 3);
  const c = new THREE.Color();
  for (let i = 0; i <= STEPS; i++) {
    const x = i / STEPS;
    let k = 0;
    while (k < STOPS.length - 2 && x > (STOPS[k + 1] as number[])[0]!) k++;
    const a = STOPS[k] as number[];
    const b = STOPS[k + 1] as number[];
    const f = (x - a[0]!) / (b[0]! - a[0]!);
    c.setRGB(a[1]! + (b[1]! - a[1]!) * f, a[2]! + (b[2]! - a[2]!) * f, a[3]! + (b[3]! - a[3]!) * f, THREE.SRGBColorSpace);
    out[i * 3] = c.r;
    out[i * 3 + 1] = c.g;
    out[i * 3 + 2] = c.b;
  }
  return out;
}

const RAMP = buildRamp();

export function jointColor(index: number): THREE.Color {
  const hue = (index * 0.61803398875) % 1;
  return new THREE.Color().setHSL(hue, 0.62, 0.52, THREE.SRGBColorSpace);
}

interface Part {
  mesh: THREE.Mesh;
  count: number;
  offset: number;
  pos: Float32Array | null;
  nrm: Float32Array | null;
  idx: ArrayLike<number> | null;
  min: THREE.Vector3;
  max: THREE.Vector3;
  color: THREE.BufferAttribute | null;
}

interface Saved { vertexColors: boolean; map: THREE.Texture | null; color: THREE.Color }

export type Stroke = Map<number, Map<number, number>>;

const NO_ASSOC = Number.MAX_SAFE_INTEGER;

function shapeOf(shape: FalloffShape, x: number): number {
  const u = Math.min(1, Math.max(0, 1 - x));
  if (shape === 'constant') return 1;
  if (shape === 'linear') return u;
  return u * u * (3 - 2 * u);
}

export class PaintSurface {
  enabled = false;
  zero = new THREE.Color(0.18, 0.18, 0.2);
  tint = 0.78;
  selectColor = new THREE.Color(1, 1, 1);
  private sel: Map<number, Set<number>> | null = null;
  onDirty: () => void = () => undefined;
  private root: THREE.Object3D | null = null;
  private found: THREE.Mesh[] = [];
  private counts: number[] = [];
  private parts: Array<Part | undefined> = [];
  private saved = new Map<THREE.Material, Saved>();
  private joint: WeightData | null = null;
  private dominant: WeightData | null = null;
  private showDominant = false;
  private touched: Array<[number, number]> = [];
  private readonly palette = new Map<number, THREE.Color>();

  attach(root: THREE.Object3D, parser: GLTFParser): void {
    this.root = root;
    const list: Array<{ mesh: THREE.Mesh; group: number; prim: number }> = [];
    const json = (parser as unknown as { json?: { meshes?: Array<{ primitives?: Array<{ attributes?: { POSITION?: number } }> }> } }).json;
    root.traverse((o) => {
      if (!(o instanceof THREE.Mesh)) return;
      const ref = parser.associations.get(o) as { meshes?: number; primitives?: number } | undefined;
      const accessor = json?.meshes?.[ref?.meshes ?? -1]?.primitives?.[ref?.primitives ?? 0]?.attributes?.POSITION;
      list.push({ mesh: o, group: accessor ?? NO_ASSOC, prim: 0 });
    });
    list.sort((a, b) => a.group - b.group);
    this.found = list.map((x) => x.mesh);
    this.saved = new Map();
    this.remap();
    if (this.enabled) this.engage();
  }

  setCounts(counts: number[]): void {
    if (counts.length === this.counts.length && counts.every((c, i) => c === this.counts[i])) return;
    this.counts = counts;
    this.remap();
    if (this.enabled) this.engage();
  }

  private remap(): void {
    const used = new Set<number>();
    const parts: Array<Part | undefined> = [];
    let offset = 0;
    this.counts.forEach((count, i) => {
      const at = this.found[i]?.geometry.attributes.position?.count === count ? i : -1;
      const k = at >= 0 ? at : this.found.findIndex((m, fi) => !used.has(fi) && m.geometry.attributes.position?.count === count);
      if (k >= 0) {
        used.add(k);
        parts[i] = { mesh: this.found[k] as THREE.Mesh, count, offset, pos: null, nrm: null, idx: null, min: new THREE.Vector3(), max: new THREE.Vector3(), color: null };
      }
      offset += count;
    });
    this.parts = parts;
  }

  private ensure(p: Part): Part {
    if (p.pos) return p;
    this.root?.updateMatrixWorld(true);
    const g = p.mesh.geometry;
    const pa = g.attributes.position as THREE.BufferAttribute;
    const na = g.attributes.normal as THREE.BufferAttribute | undefined;
    const n = pa.count;
    const pos = new Float32Array(n * 3);
    const nrm = new Float32Array(n * 3);
    const v = new THREE.Vector3();
    const nm = new THREE.Matrix3().getNormalMatrix(p.mesh.matrixWorld);
    p.min.set(Infinity, Infinity, Infinity);
    p.max.set(-Infinity, -Infinity, -Infinity);
    const skinned = p.mesh instanceof THREE.SkinnedMesh ? p.mesh : null;
    for (let i = 0; i < n; i++) {
      if (skinned) skinned.getVertexPosition(i, v);
      else v.fromBufferAttribute(pa, i);
      v.applyMatrix4(p.mesh.matrixWorld);
      pos[i * 3] = v.x; pos[i * 3 + 1] = v.y; pos[i * 3 + 2] = v.z;
      p.min.min(v);
      p.max.max(v);
      if (na) {
        v.fromBufferAttribute(na, i).applyMatrix3(nm).normalize();
        nrm[i * 3] = v.x; nrm[i * 3 + 1] = v.y; nrm[i * 3 + 2] = v.z;
      }
    }
    p.pos = pos;
    p.nrm = nrm;
    if (g.index) p.idx = g.index.array;
    else { const seq = new Uint32Array(n); for (let i = 0; i < n; i++) seq[i] = i; p.idx = seq; }
    return p;
  }

  setZero(c: THREE.Color): void {
    this.zero.copy(c);
    if (this.enabled) { this.fillAll(); this.onDirty(); }
  }

  setEnabled(on: boolean): void {
    if (on === this.enabled) return;
    this.enabled = on;
    if (on) this.engage();
    else this.release();
    this.onDirty();
  }

  private materials(): THREE.Material[] {
    const set = new Set<THREE.Material>();
    for (const m of this.found) {
      const mat = m.material as THREE.Material | THREE.Material[];
      for (const x of Array.isArray(mat) ? mat : [mat]) set.add(x);
    }
    return Array.from(set);
  }

  private engage(): void {
    for (const p of this.parts) {
      if (!p || p.color) continue;
      const attr = new THREE.BufferAttribute(new Float32Array(p.count * 3), 3);
      attr.setUsage(THREE.DynamicDrawUsage);
      p.mesh.geometry.setAttribute('color', attr);
      p.color = attr;
    }
    for (const mat of this.materials()) {
      const m = mat as THREE.MeshStandardMaterial;
      if (!this.saved.has(mat)) this.saved.set(mat, { vertexColors: m.vertexColors, map: m.map ?? null, color: m.color ? m.color.clone() : new THREE.Color(1, 1, 1) });
      m.vertexColors = true;
      m.map = null;
      if (m.color) m.color.setScalar(this.tint);
      m.needsUpdate = true;
    }
    this.fillAll();
  }

  private release(): void {
    for (const [mat, s] of this.saved) {
      const m = mat as THREE.MeshStandardMaterial;
      m.vertexColors = s.vertexColors;
      m.map = s.map;
      if (m.color) m.color.copy(s.color);
      m.needsUpdate = true;
    }
    this.saved = new Map();
    for (const p of this.parts) {
      if (p?.color) { p.mesh.geometry.deleteAttribute('color'); p.color = null; }
    }
    this.touched = [];
  }

  setData(joint: WeightData | null, dominant: WeightData | null, showDominant: boolean): void {
    this.joint = joint;
    this.dominant = dominant;
    this.showDominant = showDominant;
    this.touched = [];
    const counts = joint?.counts.length ? joint.counts : dominant?.counts ?? [];
    if (counts.length) this.setCounts(counts);
    if (this.enabled) { this.fillAll(); this.onDirty(); }
  }

  valueAt(mesh: number, vertex: number): number | null {
    const p = this.parts[mesh];
    if (!p || !this.joint) return null;
    return this.joint.data[p.offset + vertex] ?? null;
  }

  dominantAt(mesh: number, vertex: number): number | null {
    const p = this.parts[mesh];
    if (!p || !this.dominant) return null;
    const j = this.dominant.data[p.offset + vertex];
    return j === undefined ? null : Math.round(j);
  }

  private paintVertex(p: Part, v: number, w: number): void {
    const a = p.color?.array as Float32Array | undefined;
    if (!a) return;
    if (w <= ZERO_EPS) { a[v * 3] = this.zero.r; a[v * 3 + 1] = this.zero.g; a[v * 3 + 2] = this.zero.b; return; }
    const k = Math.round(Math.min(1, w) * STEPS) * 3;
    a[v * 3] = RAMP[k] as number; a[v * 3 + 1] = RAMP[k + 1] as number; a[v * 3 + 2] = RAMP[k + 2] as number;
  }

  private paintDominant(p: Part, v: number, j: number): void {
    const a = p.color?.array as Float32Array | undefined;
    if (!a) return;
    let c = this.zero;
    if (j >= 0) {
      let hit = this.palette.get(j);
      if (!hit) { hit = jointColor(j); this.palette.set(j, hit); }
      c = hit;
    }
    a[v * 3] = c.r; a[v * 3 + 1] = c.g; a[v * 3 + 2] = c.b;
  }

  private paintBase(p: Part, v: number): void {
    const src = this.showDominant ? this.dominant : this.joint;
    const x = src?.data[p.offset + v] ?? 0;
    if (this.showDominant) this.paintDominant(p, v, src ? Math.round(x) : -1);
    else this.paintVertex(p, v, src ? x : 0);
  }

  private paintSelected(p: Part, v: number): void {
    const a = p.color?.array as Float32Array | undefined;
    if (!a) return;
    const k = 0.62;
    a[v * 3] = (a[v * 3] as number) * (1 - k) + this.selectColor.r * k;
    a[v * 3 + 1] = (a[v * 3 + 1] as number) * (1 - k) + this.selectColor.g * k;
    a[v * 3 + 2] = (a[v * 3 + 2] as number) * (1 - k) + this.selectColor.b * k;
  }

  private fillAll(): void {
    for (const p of this.parts) {
      if (!p?.color) continue;
      for (let v = 0; v < p.count; v++) this.paintBase(p, v);
      p.color.needsUpdate = true;
    }
    for (const [mesh, verts] of this.sel ?? []) {
      const sp = this.parts[mesh];
      if (sp?.color) for (const v of verts) if (v < sp.count) this.paintSelected(sp, v);
    }
  }

  setSelection(next: Map<number, Set<number>> | null): void {
    const prev = this.sel;
    this.sel = next;
    if (!this.enabled) return;
    for (const [mesh, verts] of prev ?? []) {
      const pp = this.parts[mesh];
      if (!pp?.color) continue;
      const keep = next?.get(mesh);
      for (const v of verts) if (v < pp.count && !keep?.has(v)) this.paintBase(pp, v);
      pp.color.needsUpdate = true;
    }
    for (const [mesh, verts] of next ?? []) {
      const np = this.parts[mesh];
      if (!np?.color) continue;
      const had = prev?.get(mesh);
      for (const v of verts) if (v < np.count && !had?.has(v)) { this.paintBase(np, v); this.paintSelected(np, v); }
      np.color.needsUpdate = true;
    }
    this.onDirty();
  }

  preview(stroke: Stroke, mode: BrushMode, value: number): void {
    if (!this.enabled || this.showDominant || !this.joint) return;
    for (const [mesh, v] of this.touched) {
      const p = this.parts[mesh];
      if (p) this.paintVertex(p, v, this.joint.data[p.offset + v] ?? 0);
    }
    this.touched = [];
    for (const [mesh, verts] of stroke) {
      const p = this.parts[mesh];
      if (!p?.color) continue;
      for (const [v, f] of verts) {
        const base = this.joint.data[p.offset + v] ?? 0;
        let w = base;
        if (mode === 'replace') w = base + (value - base) * f;
        else if (mode === 'add') w = base + value * f;
        else if (mode === 'subtract') w = base - value * f;
        else if (mode === 'scale') w = base * (1 - f * (1 - value));
        else continue;
        this.paintVertex(p, v, Math.min(1, Math.max(0, w)));
        this.touched.push([mesh, v]);
      }
      p.color.needsUpdate = true;
    }
    this.onDirty();
  }

  clearPreview(): void {
    if (!this.joint) return;
    for (const [mesh, v] of this.touched) {
      const p = this.parts[mesh];
      if (p) this.paintVertex(p, v, this.joint.data[p.offset + v] ?? 0);
    }
    for (const p of this.parts) if (p?.color) p.color.needsUpdate = true;
    this.touched = [];
    this.onDirty();
  }

  vertexPosition(mesh: number, vertex: number): THREE.Vector3 | null {
    const raw = this.parts[mesh];
    if (!raw) return null;
    const p = this.ensure(raw);
    const pos = p.pos as Float32Array;
    if (vertex < 0 || vertex >= p.count) return null;
    return new THREE.Vector3(pos[vertex * 3], pos[vertex * 3 + 1], pos[vertex * 3 + 2]);
  }

  raycast(ray: THREE.Ray): Hit | null {
    let best: Hit | null = null;
    const box = new THREE.Box3();
    const o = ray.origin;
    const d = ray.direction;
    for (let mi = 0; mi < this.parts.length; mi++) {
      const raw = this.parts[mi];
      if (!raw) continue;
      const p = this.ensure(raw);
      box.min.copy(p.min);
      box.max.copy(p.max);
      if (!ray.intersectsBox(box)) continue;
      const pos = p.pos as Float32Array;
      const idx = p.idx as ArrayLike<number>;
      for (let i = 0; i + 2 < idx.length; i += 3) {
        const a = (idx[i] as number) * 3;
        const b = (idx[i + 1] as number) * 3;
        const c = (idx[i + 2] as number) * 3;
        const e1x = pos[b]! - pos[a]!, e1y = pos[b + 1]! - pos[a + 1]!, e1z = pos[b + 2]! - pos[a + 2]!;
        const e2x = pos[c]! - pos[a]!, e2y = pos[c + 1]! - pos[a + 1]!, e2z = pos[c + 2]! - pos[a + 2]!;
        const px = d.y * e2z - d.z * e2y, py = d.z * e2x - d.x * e2z, pz = d.x * e2y - d.y * e2x;
        const det = e1x * px + e1y * py + e1z * pz;
        if (Math.abs(det) < 1e-12) continue;
        const inv = 1 / det;
        const tx = o.x - pos[a]!, ty = o.y - pos[a + 1]!, tz = o.z - pos[a + 2]!;
        const u = (tx * px + ty * py + tz * pz) * inv;
        if (u < 0 || u > 1) continue;
        const qx = ty * e1z - tz * e1y, qy = tz * e1x - tx * e1z, qz = tx * e1y - ty * e1x;
        const v = (d.x * qx + d.y * qy + d.z * qz) * inv;
        if (v < 0 || u + v > 1) continue;
        const t = (e2x * qx + e2y * qy + e2z * qz) * inv;
        if (t <= 0 || (best && t >= best.t)) continue;
        const point = new THREE.Vector3(o.x + d.x * t, o.y + d.y * t, o.z + d.z * t);
        const normal = new THREE.Vector3(e1y * e2z - e1z * e2y, e1z * e2x - e1x * e2z, e1x * e2y - e1y * e2x).normalize();
        if (normal.dot(d) > 0) normal.negate();
        let vertex = idx[i] as number;
        let bestD = Infinity;
        for (const vi of [idx[i] as number, idx[i + 1] as number, idx[i + 2] as number]) {
          const dx = pos[vi * 3]! - point.x, dy = pos[vi * 3 + 1]! - point.y, dz = pos[vi * 3 + 2]! - point.z;
          const dd = dx * dx + dy * dy + dz * dz;
          if (dd < bestD) { bestD = dd; vertex = vi; }
        }
        best = { mesh: mi, vertex, point, normal, t };
      }
    }
    return best;
  }

  collect(stroke: Stroke, hit: Hit, radius: number, shape: FalloffShape, strength: number): void {
    const r2 = radius * radius;
    const n = hit.normal;
    const c = hit.point;
    for (let mi = 0; mi < this.parts.length; mi++) {
      const raw = this.parts[mi];
      if (!raw) continue;
      const p = this.ensure(raw);
      const pos = p.pos as Float32Array;
      const nrm = p.nrm as Float32Array;
      if (c.x + radius < p.min.x || c.x - radius > p.max.x || c.y + radius < p.min.y || c.y - radius > p.max.y || c.z + radius < p.min.z || c.z - radius > p.max.z) continue;
      let verts = stroke.get(mi);
      for (let v = 0; v < p.count; v++) {
        const dx = pos[v * 3]! - c.x, dy = pos[v * 3 + 1]! - c.y, dz = pos[v * 3 + 2]! - c.z;
        const d2 = dx * dx + dy * dy + dz * dz;
        if (d2 > r2) continue;
        if (nrm[v * 3]! * n.x + nrm[v * 3 + 1]! * n.y + nrm[v * 3 + 2]! * n.z < 0.15) continue;
        const f = shapeOf(shape, Math.sqrt(d2) / radius) * strength;
        if (f <= 0.002) continue;
        if (!verts) { verts = new Map(); stroke.set(mi, verts); }
        if ((verts.get(v) ?? 0) < f) verts.set(v, f);
      }
    }
  }
}
