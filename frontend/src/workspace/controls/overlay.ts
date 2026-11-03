import * as THREE from 'three';
import { TransformControls } from 'three/addons/controls/TransformControls.js';
import { shapePoints } from './shapes';
import type { ControlInfo, GizmoMode, LayerInfo, PoseControl, Side } from './types';

export interface PoseHost {
  scene: THREE.Scene;
  camera: THREE.PerspectiveCamera;
  canvas: HTMLCanvasElement;
  view: HTMLElement;
  request(): void;
  setOrbit(on: boolean): void;
}

export interface OverlayEvents {
  onPick(name: string | null): void;
  onDragStart(name: string, mode: GizmoMode, t: number[], r: number[]): void;
  onDrag(name: string, mode: GizmoMode, t: number[], r: number[]): void;
  onDragEnd(name: string, mode: GizmoMode, t: number[], r: number[]): void;
}

interface Item { info: ControlInfo; line: THREE.LineSegments; key: string; verts: Float32Array; world: THREE.Matrix4 | null }
interface Hull { line: THREE.Line; ids: string[]; key: string; layer: string }

const SIDE_TOKEN: Record<Side, string> = { left: '--accent-color', right: '--danger-soft', center: '--ok' };
const KIND_TOKEN: Record<string, string> = { eye_target: '--warn', spline_ctl: '--accent-color', piston: '--text-secondary' };
const PICK_PX = 9;

export class ControlOverlay {
  readonly group = new THREE.Group();
  private readonly items = new Map<string, Item>();
  private readonly hulls = new Map<string, Hull>();
  private readonly gizmo: TransformControls;
  private readonly proxy = new THREE.Object3D();
  private readonly probe: HTMLElement;
  private readonly tmpP = new THREE.Vector3();
  private readonly tmpQ = new THREE.Quaternion();
  private readonly tmpS = new THREE.Vector3();
  private readonly tmpV = new THREE.Vector3();
  private layerOn = new Map<string, boolean>();
  private selected: string | null = null;
  private hover: string | null = null;
  private unit = 0.05;
  private enabled = false;
  private mode: GizmoMode = 'translate';
  private dragging = false;
  private down: { x: number; y: number } | null = null;
  private colorsDirty = true;
  private hoverRaf = 0;
  private hoverEvent: PointerEvent | null = null;
  private pick = new THREE.Color();

  constructor(private readonly host: PoseHost, private readonly events: OverlayEvents) {
    this.group.visible = false;
    this.group.name = 'frg-controls';
    host.scene.add(this.group, this.proxy);
    this.probe = document.createElement('span');
    this.probe.hidden = true;
    host.view.appendChild(this.probe);
    this.gizmo = new TransformControls(host.camera, host.canvas);
    this.gizmo.setSize(0.75);
    this.gizmo.addEventListener('change', () => this.host.request());
    this.gizmo.addEventListener('dragging-changed', (ev) => {
      this.dragging = Boolean(ev.value);
      this.host.setOrbit(!this.dragging);
      if (this.dragging && this.selected) this.events.onDragStart(this.selected, this.mode, this.proxy.position.toArray(), this.proxy.quaternion.toArray());
      if (!this.dragging && this.selected) this.events.onDragEnd(this.selected, this.mode, this.proxy.position.toArray(), this.proxy.quaternion.toArray());
    });
    this.gizmo.addEventListener('objectChange', () => {
      if (this.dragging && this.selected) this.events.onDrag(this.selected, this.mode, this.proxy.position.toArray(), this.proxy.quaternion.toArray());
    });
    const helper = this.gizmo.getHelper();
    helper.renderOrder = 20;
    host.scene.add(helper);
    const c = host.canvas;
    c.addEventListener('pointerdown', (e) => { this.down = this.enabled && e.button === 0 ? { x: e.clientX, y: e.clientY } : null; });
    c.addEventListener('pointerup', (e) => this.onUp(e));
    c.addEventListener('pointermove', (e) => this.onMove(e));
    c.addEventListener('pointerleave', () => this.setHover(null));
    new MutationObserver(() => { this.colorsDirty = true; this.host.request(); }).observe(document.documentElement, { attributes: true, attributeFilter: ['class', 'style', 'data-theme'] });
  }

  get isDragging(): boolean { return this.dragging; }

  private token(name: string): THREE.Color {
    this.probe.style.color = '';
    this.probe.style.color = `var(${name})`;
    const raw = getComputedStyle(this.probe).color;
    const parts = raw.replace(/^(rgba?|color)\(/, '').replace(/\)$/, '').replace('srgb', '').split(/[\s,/]+/).filter(Boolean).map(Number);
    const c = new THREE.Color();
    if (parts.length >= 3 && parts.slice(0, 3).every((n) => Number.isFinite(n))) {
      const scale = raw.startsWith('color(') ? 1 : 255;
      c.setRGB((parts[0] ?? 0) / scale, (parts[1] ?? 0) / scale, (parts[2] ?? 0) / scale, THREE.SRGBColorSpace);
    }
    return c;
  }

  private paintColors(): void {
    this.colorsDirty = false;
    this.pick.copy(this.token('--text-primary'));
    const cache = new Map<string, THREE.Color>();
    const tone = (n: string): THREE.Color => {
      let c = cache.get(n);
      if (!c) { c = this.token(n); cache.set(n, c); }
      return c;
    };
    for (const it of this.items.values()) {
      const token = it.info.color.startsWith('--') ? it.info.color : KIND_TOKEN[it.info.kind] ?? SIDE_TOKEN[it.info.side];
      const base = tone(token);
      const mat = it.line.material as THREE.LineBasicMaterial;
      mat.color.copy(it.info.name === this.selected ? this.pick : it.info.name === this.hover ? base.clone().lerp(this.pick, 0.55) : base);
    }
    const hull = tone('--ok');
    for (const h of this.hulls.values()) (h.line.material as THREE.LineBasicMaterial).color.copy(hull);
  }

  private syncHulls(infos: ControlInfo[]): void {
    const groups = new Map<string, ControlInfo[]>();
    for (const i of infos) {
      if (i.kind !== 'spline_ctl' || !i.limb) continue;
      const g = groups.get(i.limb) ?? [];
      g.push(i);
      groups.set(i.limb, g);
    }
    for (const [limb, g] of groups) {
      g.sort((a, b) => a.index - b.index);
      const ids = g.map((i) => i.name);
      const key = ids.join('|');
      let h = this.hulls.get(limb);
      if (h && h.key === key) { h.layer = g[0]?.layer ?? 'body'; continue; }
      if (h) this.dropHull(h);
      const geo = new THREE.BufferGeometry().setAttribute('position', new THREE.BufferAttribute(new Float32Array(ids.length * 3), 3));
      const line = new THREE.Line(geo, new THREE.LineBasicMaterial({ depthTest: false, transparent: true, opacity: 0.55 }));
      line.renderOrder = 11;
      line.frustumCulled = false;
      line.visible = false;
      line.name = `hull:${limb}`;
      this.group.add(line);
      h = { line, ids, key, layer: g[0]?.layer ?? 'body' };
      this.hulls.set(limb, h);
    }
    for (const [limb, h] of this.hulls) if (!groups.has(limb)) { this.dropHull(h); this.hulls.delete(limb); }
  }

  private dropHull(h: Hull): void {
    this.group.remove(h.line);
    h.line.geometry.dispose();
    (h.line.material as THREE.Material).dispose();
  }

  private placeHulls(): void {
    for (const h of this.hulls.values()) {
      const a = h.line.geometry.getAttribute('position') as THREE.BufferAttribute;
      let ready = true;
      h.ids.forEach((id, k) => {
        const w = this.items.get(id)?.world;
        if (!w) { ready = false; return; }
        a.setXYZ(k, w.elements[12] ?? 0, w.elements[13] ?? 0, w.elements[14] ?? 0);
      });
      a.needsUpdate = true;
      h.line.visible = ready && this.enabled && this.layerOn.get(h.layer) !== false;
    }
  }

  setUnit(unit: number): void {
    this.unit = Math.max(unit, 1e-4);
    for (const it of this.items.values()) this.place(it);
    this.host.request();
  }

  sync(infos: ControlInfo[]): void {
    const seen = new Set<string>();
    for (const info of infos) {
      seen.add(info.name);
      const key = `${info.shape}|${info.color}|${info.side}|${info.kind}`;
      let it = this.items.get(info.name);
      if (!it || it.key !== key) {
        if (it) this.drop(it);
        const verts = shapePoints(info.shape);
        const geo = new THREE.BufferGeometry().setAttribute('position', new THREE.BufferAttribute(verts, 3));
        const line = new THREE.LineSegments(geo, new THREE.LineBasicMaterial({ depthTest: false, transparent: true, opacity: 0.95 }));
        line.renderOrder = 12;
        line.frustumCulled = false;
        line.matrixAutoUpdate = false;
        line.visible = false;
        line.name = info.name;
        this.group.add(line);
        it = { info, line, key, verts, world: it?.world ?? null };
        this.items.set(info.name, it);
      }
      it.info = info;
      this.place(it);
    }
    for (const [name, it] of this.items) if (!seen.has(name)) { this.drop(it); this.items.delete(name); }
    this.syncHulls(infos);
    if (this.selected && !this.items.has(this.selected)) this.select(null);
    this.colorsDirty = true;
    this.applyVisibility();
    this.host.request();
  }

  private drop(it: Item): void {
    this.group.remove(it.line);
    it.line.geometry.dispose();
    (it.line.material as THREE.Material).dispose();
  }

  setLayers(layers: LayerInfo[]): void {
    this.layerOn = new Map(layers.map((l) => [l.name, l.visible]));
    this.applyVisibility();
    this.host.request();
  }

  private applyVisibility(): void {
    for (const it of this.items.values()) it.line.visible = this.enabled && it.world !== null && this.layerOn.get(it.info.layer) !== false;
    this.group.visible = this.enabled;
    this.placeHulls();
  }

  isVisible(name: string): boolean {
    const it = this.items.get(name);
    return Boolean(it && it.line.visible);
  }

  setWorlds(list: PoseControl[]): void {
    for (const c of list) {
      const it = this.items.get(c.name);
      if (!it || c.world.length < 16) continue;
      if (!it.world) it.world = new THREE.Matrix4();
      it.world.fromArray(c.world);
      this.place(it);
    }
    this.applyVisibility();
    if (this.selected && !this.dragging) this.syncProxy();
    this.host.request();
  }

  private place(it: Item): void {
    if (!it.world) return;
    it.world.decompose(this.tmpP, this.tmpQ, this.tmpS);
    const k = this.unit * it.info.size * (it.info.name === this.selected ? 1.18 : 1);
    this.tmpS.set(k, k, k);
    it.line.matrix.compose(this.tmpP, this.tmpQ, this.tmpS);
    it.line.matrixWorldNeedsUpdate = true;
  }

  worldOf(name: string): THREE.Matrix4 | null {
    return this.items.get(name)?.world ?? null;
  }

  setEnabled(on: boolean): void {
    this.enabled = on;
    this.applyVisibility();
    this.syncProxy();
    if (!on) this.setHover(null);
    this.host.request();
  }

  select(name: string | null): void {
    const prev = this.selected;
    this.selected = name;
    const a = prev ? this.items.get(prev) : undefined;
    const b = name ? this.items.get(name) : undefined;
    if (a) this.place(a);
    if (b) this.place(b);
    this.colorsDirty = true;
    this.syncProxy();
    this.host.request();
  }

  setMode(mode: GizmoMode): void {
    this.mode = mode;
    this.gizmo.setMode(mode);
    this.gizmo.setSpace(mode === 'rotate' ? 'local' : 'world');
    this.host.request();
  }

  private syncProxy(): void {
    if (this.dragging) return;
    const it = this.selected ? this.items.get(this.selected) : undefined;
    if (this.enabled && it?.world && it.line.visible && it.info.kind !== 'props' && it.info.kind !== 'piston') {
      it.world.decompose(this.tmpP, this.tmpQ, this.tmpS);
      this.proxy.position.copy(this.tmpP);
      this.proxy.quaternion.copy(this.tmpQ);
      this.proxy.scale.set(1, 1, 1);
      this.proxy.updateMatrixWorld(true);
      if (this.gizmo.object !== this.proxy) this.gizmo.attach(this.proxy);
    } else if (this.gizmo.object) this.gizmo.detach();
  }

  beforeRender(): void {
    if (this.colorsDirty && this.items.size) this.paintColors();
  }

  private hit(e: PointerEvent): string | null {
    const rect = this.host.canvas.getBoundingClientRect();
    const px = e.clientX - rect.left;
    const py = e.clientY - rect.top;
    const w = rect.width;
    const h = rect.height;
    this.host.camera.updateMatrixWorld();
    let best: string | null = null;
    let bestD = PICK_PX;
    let bestSize = Infinity;
    for (const it of this.items.values()) {
      if (!it.line.visible) continue;
      const v = it.verts;
      let d = Infinity;
      for (let i = 0; i + 5 < v.length; i += 6) {
        const a = this.screen(v, i, it.line.matrix, w, h);
        const b = this.screen(v, i + 3, it.line.matrix, w, h);
        if (!a || !b) continue;
        d = Math.min(d, segDist(px, py, a[0], a[1], b[0], b[1]));
      }
      if (d < bestD || (d <= bestD && d < PICK_PX && it.info.size < bestSize)) { best = it.info.name; bestD = d; bestSize = it.info.size; }
    }
    return best;
  }

  private screen(v: Float32Array, i: number, m: THREE.Matrix4, w: number, h: number): [number, number] | null {
    this.tmpV.set(v[i] ?? 0, v[i + 1] ?? 0, v[i + 2] ?? 0).applyMatrix4(m).project(this.host.camera);
    if (this.tmpV.z > 1 || this.tmpV.z < -1) return null;
    return [(this.tmpV.x * 0.5 + 0.5) * w, (-this.tmpV.y * 0.5 + 0.5) * h];
  }

  private onUp(e: PointerEvent): void {
    const d = this.down;
    this.down = null;
    if (!d || !this.enabled || this.dragging || e.button !== 0) return;
    if (Math.hypot(e.clientX - d.x, e.clientY - d.y) > 4) return;
    if (this.gizmo.axis) return;
    this.events.onPick(this.hit(e));
  }

  private onMove(e: PointerEvent): void {
    if (!this.enabled || e.buttons !== 0) return;
    this.hoverEvent = e;
    if (this.hoverRaf) return;
    this.hoverRaf = requestAnimationFrame(() => {
      this.hoverRaf = 0;
      const ev = this.hoverEvent;
      this.hoverEvent = null;
      if (ev && this.enabled && !this.dragging) this.setHover(this.gizmo.axis ? null : this.hit(ev));
    });
  }

  private setHover(name: string | null): void {
    if (name === this.hover) return;
    this.hover = name;
    this.host.canvas.dataset.ctlHover = name ? '1' : '0';
    this.colorsDirty = true;
    this.host.request();
  }

  setHoverName(name: string | null): void {
    this.setHover(name);
  }
}

function segDist(px: number, py: number, ax: number, ay: number, bx: number, by: number): number {
  const dx = bx - ax;
  const dy = by - ay;
  const len = dx * dx + dy * dy;
  const t = len > 0 ? Math.max(0, Math.min(1, ((px - ax) * dx + (py - ay) * dy) / len)) : 0;
  return Math.hypot(px - (ax + t * dx), py - (ay + t * dy));
}
