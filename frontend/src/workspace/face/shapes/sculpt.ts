import * as THREE from 'three';
import { anyDialogOpen } from '../../../ui/dialogs';
import { setHidden, setStyleVar } from '../../../ui/dom';
import type { PaintHost } from '../../skin/types';
import type { ShapesController } from './controller';
import type { BrushKind, Falloff } from './types';

const MIN_RADIUS = 4;
const MAX_RADIUS = 400;
const STEP = 0.35;
const FACING = 0.15;

interface Target {
  mesh: THREE.Mesh;
  geo: THREE.BufferGeometry;
  slot: number;
  d: Float32Array;
  d0: Float32Array;
  base: Float32Array;
  m: Float32Array;
  nrm: Float32Array;
  idx: ArrayLike<number>;
  count: number;
  w: number;
  fwd: THREE.Matrix4;
  inv: THREE.Matrix4;
  scale: number;
  mx: number;
  adj: { start: Uint32Array; list: Uint32Array } | null;
}

interface Stroke {
  target: Target;
  kind: BrushKind;
  radius: number;
  strength: number;
  sign: number;
  falloff: Falloff;
  mirror: boolean;
  points: number[][];
  anchor: THREE.Vector3 | null;
  plane: THREE.Plane | null;
  grab: Map<number, number> | null;
  grabTwin: Map<number, number> | null;
  last: { x: number; y: number } | null;
  name: string;
  meshIndex: number;
}

function shape(kind: Falloff, x: number): number {
  const u = Math.min(1, Math.max(0, 1 - x));
  if (kind === 'constant') return 1;
  if (kind === 'linear') return u;
  if (kind === 'sharp') return u * u;
  return u * u * (3 - 2 * u);
}

export class SculptTool {
  private active = false;
  private readonly ring: HTMLElement;
  private readonly twin: HTMLElement;
  private readonly raycaster = new THREE.Raycaster();
  private stroke: Stroke | null = null;
  private pointer = -1;
  private pending: PointerEvent | null = null;
  private raf = 0;
  private flushRaf = 0;
  private at: { x: number; y: number } | null = null;
  private cached: Target | null = null;
  private cachedKey = '';

  constructor(private readonly host: PaintHost, private readonly ctl: ShapesController, private readonly leaveMode: () => void) {
    host.view.insertAdjacentHTML('beforeend', '<div class="frg-fs-ring" hidden></div><div class="frg-fs-ring is-twin" hidden></div>');
    const rings = host.view.querySelectorAll<HTMLElement>('.frg-fs-ring');
    this.ring = rings[0] as HTMLElement;
    this.twin = rings[1] as HTMLElement;
    const c = host.canvas;
    c.addEventListener('pointerdown', (e) => this.onDown(e), true);
    c.addEventListener('pointermove', (e) => this.onMove(e), true);
    c.addEventListener('pointerup', (e) => this.onUp(e));
    c.addEventListener('pointercancel', (e) => this.cancel(e));
    c.addEventListener('pointerleave', () => { if (!this.stroke) this.hideRings(); });
    document.addEventListener('keydown', (e) => this.onKey(e));
    ctl.bindSculpt((on) => this.setActive(on), () => this.sync());
  }

  setActive(on: boolean): void {
    if (on === this.active) return;
    this.active = on;
    this.host.setPaintMouse(on);
    if (on) {
      this.leaveMode();
      this.sync();
    } else {
      if (this.stroke) this.revert();
      this.hideRings();
    }
  }

  drop(): void {
    this.cached = null;
    this.cachedKey = '';
    this.stroke = null;
  }

  private sync(): void {
    const d = `${this.ctl.brush.radius * 2}px`;
    setStyleVar(this.ring, '--d', d);
    setStyleVar(this.twin, '--d', d);
    if (this.active && this.at) this.place(this.ring, this.at.x, this.at.y);
  }

  private hideRings(): void {
    setHidden(this.ring, true);
    setHidden(this.twin, true);
    this.at = null;
  }

  private place(node: HTMLElement, x: number, y: number): void {
    const r = this.ctl.brush.radius;
    node.style.transform = `translate(${Math.round(x - r)}px, ${Math.round(y - r)}px)`;
  }

  private ready(alt: boolean): boolean {
    const c = this.host.canvas;
    return this.active && !alt && c.dataset.tool === 'select' && c.dataset.rig === 'view';
  }

  private build(): Target | null {
    const sel = this.ctl.sel;
    if (!sel) return null;
    const mesh = this.ctl.preview.threeMesh(sel.mesh);
    const slot = this.ctl.preview.slot(sel.mesh, sel.name);
    if (!mesh || slot < 0) return null;
    const key = `${mesh.id}|${slot}|${this.ctl.rev}|${this.ctl.preview.version}`;
    if (this.cached && this.cachedKey === key) return this.cached;
    const geo = mesh.geometry;
    const pos = geo.attributes.position as THREE.BufferAttribute | undefined;
    const morphs = geo.morphAttributes.position as THREE.BufferAttribute[] | undefined;
    const attr = morphs?.[slot];
    if (!pos || !attr || !geo.morphTargetsRelative) return null;
    if (!(pos.array instanceof Float32Array) || !(attr.array instanceof Float32Array)) return null;
    if (!geo.attributes.normal) geo.computeVertexNormals();
    const nrm = (geo.attributes.normal as THREE.BufferAttribute).array;
    if (!(nrm instanceof Float32Array)) return null;
    const count = pos.count;
    const base = pos.array;
    const m = new Float32Array(base);
    const infl = mesh.morphTargetInfluences ?? [];
    for (let k = 0; k < (morphs?.length ?? 0); k++) {
      const w = infl[k] ?? 0;
      const a = morphs?.[k]?.array;
      if (w === 0 || !(a instanceof Float32Array)) continue;
      for (let i = 0; i < count * 3; i++) m[i] += w * a[i];
    }
    let lo = Infinity;
    let hi = -Infinity;
    for (let i = 0; i < count; i++) { const x = m[i * 3]; if (x < lo) lo = x; if (x > hi) hi = x; }
    let idx: ArrayLike<number>;
    if (geo.index) idx = geo.index.array;
    else { const seq = new Uint32Array(count); for (let i = 0; i < count; i++) seq[i] = i; idx = seq; }
    mesh.updateWorldMatrix(true, false);
    const fwd = (mesh as THREE.SkinnedMesh).isSkinnedMesh ? (mesh as THREE.SkinnedMesh).bindMatrix.clone() : mesh.matrixWorld.clone();
    const sc = new THREE.Vector3().setFromMatrixScale(fwd);
    this.cached = {
      mesh, geo, slot, d: attr.array, d0: new Float32Array(attr.array), base, m, nrm, idx, count,
      w: infl[slot] ?? 0, fwd, inv: fwd.clone().invert(), scale: (sc.x + sc.y + sc.z) / 3 || 1, mx: (lo + hi) / 2, adj: null,
    };
    this.cachedKey = key;
    return this.cached;
  }

  private neighbours(t: Target): { start: Uint32Array; list: Uint32Array } {
    if (t.adj) return t.adj;
    const deg = new Uint32Array(t.count + 1);
    for (let i = 0; i + 2 < t.idx.length; i += 3) {
      for (let k = 0; k < 3; k++) deg[t.idx[i + k] + 1] += 2;
    }
    for (let i = 0; i < t.count; i++) deg[i + 1] += deg[i];
    const fill = new Uint32Array(t.count);
    const list = new Uint32Array(deg[t.count]);
    for (let i = 0; i + 2 < t.idx.length; i += 3) {
      for (let k = 0; k < 3; k++) {
        const a = t.idx[i + k];
        const b = t.idx[i + ((k + 1) % 3)];
        const c = t.idx[i + ((k + 2) % 3)];
        list[deg[a] + fill[a]++] = b;
        list[deg[a] + fill[a]++] = c;
      }
    }
    t.adj = { start: deg, list };
    return t.adj;
  }

  private ray(x: number, y: number): THREE.Ray {
    const w = Math.max(1, this.host.view.clientWidth);
    const h = Math.max(1, this.host.view.clientHeight);
    this.host.camera.updateMatrixWorld();
    this.raycaster.setFromCamera(new THREE.Vector2((x / w) * 2 - 1, -(y / h) * 2 + 1), this.host.camera);
    return this.raycaster.ray;
  }

  private unit(distance: number): number {
    const h = Math.max(1, this.host.view.clientHeight);
    return (2 * distance * Math.tan(THREE.MathUtils.degToRad(this.host.camera.fov) / 2)) / h;
  }

  private cast(t: Target, x: number, y: number): { point: THREE.Vector3; normal: THREE.Vector3; world: number } | null {
    const r = this.ray(x, y);
    const o = r.origin.clone().applyMatrix4(t.inv);
    const d = r.direction.clone().transformDirection(t.inv);
    const p = t.m;
    const idx = t.idx;
    let best = Infinity;
    let bi = -1;
    for (let i = 0; i + 2 < idx.length; i += 3) {
      const a = idx[i] * 3;
      const b = idx[i + 1] * 3;
      const c = idx[i + 2] * 3;
      const e1x = p[b] - p[a], e1y = p[b + 1] - p[a + 1], e1z = p[b + 2] - p[a + 2];
      const e2x = p[c] - p[a], e2y = p[c + 1] - p[a + 1], e2z = p[c + 2] - p[a + 2];
      const px = d.y * e2z - d.z * e2y, py = d.z * e2x - d.x * e2z, pz = d.x * e2y - d.y * e2x;
      const det = e1x * px + e1y * py + e1z * pz;
      if (Math.abs(det) < 1e-14) continue;
      const inv = 1 / det;
      const tx = o.x - p[a], ty = o.y - p[a + 1], tz = o.z - p[a + 2];
      const u = (tx * px + ty * py + tz * pz) * inv;
      if (u < 0 || u > 1) continue;
      const qx = ty * e1z - tz * e1y, qy = tz * e1x - tx * e1z, qz = tx * e1y - ty * e1x;
      const v = (d.x * qx + d.y * qy + d.z * qz) * inv;
      if (v < 0 || u + v > 1) continue;
      const tt = (e2x * qx + e2y * qy + e2z * qz) * inv;
      if (tt <= 0 || tt >= best) continue;
      best = tt;
      bi = i;
    }
    if (bi < 0) return null;
    const a = idx[bi] * 3;
    const b = idx[bi + 1] * 3;
    const c = idx[bi + 2] * 3;
    const point = new THREE.Vector3(o.x + d.x * best, o.y + d.y * best, o.z + d.z * best);
    const normal = new THREE.Vector3(p[b] - p[a], p[b + 1] - p[a + 1], p[b + 2] - p[a + 2]).cross(new THREE.Vector3(p[c] - p[a], p[c + 1] - p[a + 1], p[c + 2] - p[a + 2])).normalize();
    if (normal.dot(d) > 0) normal.negate();
    const world = this.host.camera.position.distanceTo(point.clone().applyMatrix4(t.fwd));
    return { point, normal, world };
  }

  private collect(t: Target, c: THREE.Vector3, n: THREE.Vector3 | null, radius: number, falloff: Falloff, strength: number): Map<number, number> {
    const out = new Map<number, number>();
    const r2 = radius * radius;
    const p = t.m;
    for (let v = 0; v < t.count; v++) {
      const dx = p[v * 3] - c.x;
      if (dx > radius || dx < -radius) continue;
      const dy = p[v * 3 + 1] - c.y;
      const dz = p[v * 3 + 2] - c.z;
      const d2 = dx * dx + dy * dy + dz * dz;
      if (d2 > r2) continue;
      if (n && t.nrm[v * 3] * n.x + t.nrm[v * 3 + 1] * n.y + t.nrm[v * 3 + 2] * n.z < FACING) continue;
      const f = shape(falloff, Math.sqrt(d2) / radius) * strength;
      if (f > 0.002) out.set(v, f);
    }
    return out;
  }

  private setDelta(t: Target, v: number, x: number, y: number, z: number): void {
    const w = t.w;
    t.m[v * 3] += w * (x - t.d[v * 3]);
    t.m[v * 3 + 1] += w * (y - t.d[v * 3 + 1]);
    t.m[v * 3 + 2] += w * (z - t.d[v * 3 + 2]);
    t.d[v * 3] = x;
    t.d[v * 3 + 1] = y;
    t.d[v * 3 + 2] = z;
  }

  private apply(s: Stroke, c: THREE.Vector3, n: THREE.Vector3): void {
    const t = s.target;
    const verts = this.collect(t, c, n, s.radius, s.falloff, s.strength);
    if (s.kind === 'push' || s.kind === 'inflate') {
      const amount = s.radius * 0.05;
      for (const [v, f] of verts) {
        const dir = s.kind === 'push' ? n : new THREE.Vector3(t.nrm[v * 3], t.nrm[v * 3 + 1], t.nrm[v * 3 + 2]);
        const k = (s.sign * amount * f) / Math.max(0.05, Math.abs(t.w));
        this.setDelta(t, v, t.d[v * 3] + dir.x * k, t.d[v * 3 + 1] + dir.y * k, t.d[v * 3 + 2] + dir.z * k);
      }
    } else if (s.kind === 'erase') {
      for (const [v, f] of verts) {
        const k = 1 - Math.min(1, f * 0.6);
        this.setDelta(t, v, t.d[v * 3] * k, t.d[v * 3 + 1] * k, t.d[v * 3 + 2] * k);
      }
    } else if (s.kind === 'smooth') {
      const adj = this.neighbours(t);
      const next = new Map<number, [number, number, number]>();
      for (const [v, f] of verts) {
        const a = adj.start[v];
        const b = adj.start[v + 1];
        if (b === a) continue;
        let x = 0, y = 0, z = 0;
        for (let k = a; k < b; k++) { const u = adj.list[k]; x += t.d[u * 3]; y += t.d[u * 3 + 1]; z += t.d[u * 3 + 2]; }
        const cnt = b - a;
        const g = Math.min(1, f * 0.7);
        next.set(v, [t.d[v * 3] + (x / cnt - t.d[v * 3]) * g, t.d[v * 3 + 1] + (y / cnt - t.d[v * 3 + 1]) * g, t.d[v * 3 + 2] + (z / cnt - t.d[v * 3 + 2]) * g]);
      }
      for (const [v, q] of next) this.setDelta(t, v, q[0], q[1], q[2]);
    }
  }

  private mirrored(s: Stroke, c: THREE.Vector3, n: THREE.Vector3): [THREE.Vector3, THREE.Vector3] {
    const mx = s.target.mx;
    return [new THREE.Vector3(2 * mx - c.x, c.y, c.z), new THREE.Vector3(-n.x, n.y, n.z)];
  }

  private resolve(e: PointerEvent): BrushKind {
    return e.ctrlKey || e.metaKey ? 'smooth' : this.ctl.brush.kind;
  }

  private onDown(e: PointerEvent): void {
    if (e.button !== 0 || !this.ready(e.altKey) || this.ctl.busy || anyDialogOpen()) return;
    const t = this.build();
    if (!t) return;
    const rect = this.host.canvas.getBoundingClientRect();
    const x = e.clientX - rect.left;
    const y = e.clientY - rect.top;
    const hit = this.cast(t, x, y);
    if (!hit) return;
    e.stopImmediatePropagation();
    e.preventDefault();
    const b = this.ctl.brush;
    const kind = this.resolve(e);
    t.d0.set(t.d);
    t.w = t.mesh.morphTargetInfluences?.[t.slot] ?? t.w;
    const radius = (b.radius * this.unit(hit.world)) / t.scale;
    const s: Stroke = {
      target: t, kind, radius, strength: b.strength, sign: e.shiftKey && (kind === 'push' || kind === 'inflate') ? -1 : 1, falloff: b.falloff, mirror: b.mirror, points: [], anchor: null, plane: null,
      grab: null, grabTwin: null, last: null, name: this.ctl.selected ?? '', meshIndex: this.ctl.mesh,
    };
    if (kind === 'grab') {
      s.anchor = hit.point.clone();
      const r = this.ray(x, y);
      const dir = r.direction.clone().transformDirection(t.inv);
      s.plane = new THREE.Plane().setFromNormalAndCoplanarPoint(dir.negate(), hit.point);
      s.grab = this.collect(t, hit.point, hit.normal, radius, s.falloff, s.strength);
      if (s.mirror) {
        const [c2, n2] = this.mirrored(s, hit.point, hit.normal);
        s.grabTwin = this.collect(t, c2, n2, radius, s.falloff, s.strength);
      }
      s.points.push([hit.point.x, hit.point.y, hit.point.z]);
    }
    this.stroke = s;
    this.pointer = e.pointerId;
    this.host.canvas.setPointerCapture(e.pointerId);
    this.queue(e);
  }

  private onMove(e: PointerEvent): void {
    if (!this.active || this.host.canvas.dataset.tool !== 'select') return;
    if (!this.stroke && e.buttons !== 0) return;
    if (!this.stroke && this.ready(e.altKey)) e.stopImmediatePropagation();
    this.queue(e);
  }

  private queue(e: PointerEvent): void {
    this.pending = e;
    if (this.raf) return;
    this.raf = requestAnimationFrame(() => { this.raf = 0; this.sample(); });
  }

  private sample(): void {
    const e = this.pending;
    this.pending = null;
    if (!e || !this.active) return;
    const rect = this.host.canvas.getBoundingClientRect();
    const x = e.clientX - rect.left;
    const y = e.clientY - rect.top;
    this.at = { x, y };
    if (!this.stroke && !this.ready(false)) { setHidden(this.ring, true); setHidden(this.twin, true); return; }
    this.place(this.ring, x, y);
    setHidden(this.ring, false);
    if (this.stroke) this.advance(this.stroke, x, y);
    else this.hover(x, y);
  }

  private hover(x: number, y: number): void {
    const t = this.build();
    const hit = t ? this.cast(t, x, y) : null;
    this.twinAt(hit ? hit.point : null, t);
  }

  private twinAt(p: THREE.Vector3 | null, t: Target | null): void {
    if (!p || !t || !this.ctl.brush.mirror) { setHidden(this.twin, true); return; }
    const q = new THREE.Vector3(2 * t.mx - p.x, p.y, p.z).applyMatrix4(t.fwd).project(this.host.camera);
    const w = this.host.view.clientWidth;
    const h = this.host.view.clientHeight;
    const sx = ((q.x + 1) / 2) * w;
    const sy = ((1 - q.y) / 2) * h;
    this.place(this.twin, sx, sy);
    setHidden(this.twin, !!this.at && Math.abs(this.at.x - sx) < 2 && Math.abs(this.at.y - sy) < 2);
  }

  private advance(s: Stroke, x: number, y: number): void {
    const t = s.target;
    if (s.kind === 'grab') {
      const r = this.ray(x, y);
      const o = r.origin.clone().applyMatrix4(t.inv);
      const d = r.direction.clone().transformDirection(t.inv);
      const p = new THREE.Vector3();
      if (!s.plane || !s.anchor || !new THREE.Ray(o, d).intersectPlane(s.plane, p)) return;
      const delta = p.clone().sub(s.anchor);
      const w = Math.max(0.05, Math.abs(t.w));
      for (const [v, f] of s.grab ?? []) this.setDelta(t, v, t.d0[v * 3] + (delta.x * f) / w, t.d0[v * 3 + 1] + (delta.y * f) / w, t.d0[v * 3 + 2] + (delta.z * f) / w);
      for (const [v, f] of s.grabTwin ?? []) this.setDelta(t, v, t.d0[v * 3] - (delta.x * f) / w, t.d0[v * 3 + 1] + (delta.y * f) / w, t.d0[v * 3 + 2] + (delta.z * f) / w);
      s.points.push([p.x, p.y, p.z]);
      this.twinAt(s.anchor, t);
      this.flush(t);
      return;
    }
    const from = s.last;
    const rpx = this.ctl.brush.radius;
    const steps = from ? Math.max(1, Math.min(10, Math.ceil(Math.hypot(x - from.x, y - from.y) / (rpx * STEP)))) : 1;
    let lastHit: THREE.Vector3 | null = null;
    for (let k = 1; k <= steps; k++) {
      const px = from ? from.x + ((x - from.x) * k) / steps : x;
      const py = from ? from.y + ((y - from.y) * k) / steps : y;
      const hit = this.cast(t, px, py);
      if (!hit) continue;
      this.apply(s, hit.point, hit.normal);
      if (s.mirror) { const [c2, n2] = this.mirrored(s, hit.point, hit.normal); this.apply(s, c2, n2); }
      s.points.push([hit.point.x, hit.point.y, hit.point.z]);
      lastHit = hit.point;
    }
    s.last = { x, y };
    this.twinAt(lastHit, t);
    this.flush(t);
  }

  private flush(t: Target): void {
    if (this.flushRaf) return;
    this.flushRaf = requestAnimationFrame(() => {
      this.flushRaf = 0;
      t.geo.dispose();
      this.host.request();
    });
  }

  private revert(): void {
    const s = this.stroke;
    this.stroke = null;
    if (!s) return;
    s.target.d.set(s.target.d0);
    s.target.geo.dispose();
    this.drop();
    this.host.request();
  }

  private cancel(e: PointerEvent): void {
    if (!this.stroke || e.pointerId !== this.pointer) return;
    if (this.host.canvas.hasPointerCapture(e.pointerId)) this.host.canvas.releasePointerCapture(e.pointerId);
    this.revert();
  }

  private onUp(e: PointerEvent): void {
    const s = this.stroke;
    if (!s || e.pointerId !== this.pointer) return;
    this.stroke = null;
    if (this.host.canvas.hasPointerCapture(e.pointerId)) this.host.canvas.releasePointerCapture(e.pointerId);
    this.sample();
    if (s.points.length === 0) { s.target.d.set(s.target.d0); s.target.geo.dispose(); this.host.request(); return; }
    const r5 = (v: number): number => Math.round(v * 1e5) / 1e5;
    const args = {
      mesh: s.meshIndex, name: s.name, mode: s.kind,
      points: s.points.map((p) => { const w = new THREE.Vector3(p[0], p[1], p[2]).applyMatrix4(s.target.fwd); return [r5(w.x), r5(w.y), r5(w.z)]; }),
      radius: r5(s.radius * s.target.scale), strength: s.strength * s.sign, falloff: s.falloff, mirror: s.mirror,
      at_weight: Math.min(2, Math.max(0.05, Math.abs(s.target.w))),
      ...(s.mirror ? { plane: r5(s.target.mx) } : {}),
    };
    void this.ctl.commitStroke(args).then((ok) => {
      if (ok) return;
      s.target.d.set(s.target.d0);
      s.target.geo.dispose();
      this.drop();
      this.host.request();
    });
  }

  private onKey(e: KeyboardEvent): void {
    if (!this.active || e.defaultPrevented || anyDialogOpen() || e.ctrlKey || e.metaKey || e.altKey) return;
    const tag = (e.target as HTMLElement | null)?.tagName;
    if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') return;
    if (e.key === 'Escape' && this.stroke) { e.preventDefault(); this.revert(); return; }
    if (e.key !== '[' && e.key !== ']') return;
    e.preventDefault();
    const r = this.ctl.brush.radius;
    this.ctl.setBrush({ radius: e.key === '[' ? Math.max(MIN_RADIUS, Math.round(r * 0.88)) : Math.min(MAX_RADIUS, Math.round(r * 1.14) + 1) });
  }
}
