import * as THREE from 'three';
import type { PoseHost } from '../controls/overlay';
import { t } from '../../ui/i18n';
import { SOURCE_LABEL, type FaceController } from './controller';
import { INTERIOR, LANDMARK_NAMES } from './types';
import type { Vec3 } from '../types';

const POINT_SCREEN = 0.0075;
const TARGET_SCREEN = 0.03;
const PICK_PX = 10;
const TARGET_PX = 16;
const LOW_CONFIDENCE = 0.3;

interface Drag { kind: 'lm' | 'target'; name: string; pointer: number; moved: boolean; pos: THREE.Vector3; plane: THREE.Plane }

export function labelOf(name: string): string {
  const words = name.split('_').map((w) => (w === 'l' ? t('left') : w === 'r' ? t('right') : t(w)));
  const first = words[0] ?? '';
  return [first.charAt(0).toUpperCase() + first.slice(1), ...words.slice(1)].join(' ');
}

export function mateOf(name: string): string | null {
  if (/_l(_|$)/.test(name)) return name.replace(/_l(_|$)/, '_r$1');
  if (/_r(_|$)/.test(name)) return name.replace(/_r(_|$)/, '_l$1');
  return null;
}

function ringPositions(): Float32Array {
  const seg = 28;
  const out: number[] = [];
  for (let i = 0; i < seg; i++) {
    const a = (i / seg) * Math.PI * 2;
    const b = ((i + 1) / seg) * Math.PI * 2;
    out.push(Math.cos(a), Math.sin(a), 0, Math.cos(b), Math.sin(b), 0);
  }
  out.push(-1.7, 0, 0, -0.45, 0, 0, 0.45, 0, 0, 1.7, 0, 0, 0, -1.7, 0, 0, -0.45, 0, 0, 0.45, 0, 0, 1.7, 0);
  return new Float32Array(out);
}

export class FaceOverlay {
  private readonly points: THREE.InstancedMesh;
  private readonly target: THREE.LineSegments;
  private readonly probe: HTMLElement;
  private readonly tip: HTMLElement;
  private readonly raycaster = new THREE.Raycaster();
  private readonly scratch = new THREE.Object3D();
  private readonly color = new THREE.Color();
  private readonly proj = new THREE.Vector3();
  private readonly colors = { user: new THREE.Color(), mediapipe: new THREE.Color(), geometric: new THREE.Color(), template: new THREE.Color(), low: new THREE.Color(), pick: new THREE.Color(), accent: new THREE.Color() };
  private names: string[] = [];
  private roots: THREE.Mesh[] = [];
  private hover: string | null = null;
  private drag: Drag | null = null;
  private click: { x: number; y: number } | null = null;
  private colorsDirty = true;
  private paintDirty = true;
  private editing = false;
  private frameWanted = false;
  private hoverRaf = 0;
  private hoverEvent: PointerEvent | null = null;

  constructor(private readonly host: PoseHost, private readonly ctrl: FaceController, private readonly frameSphere: (center: THREE.Vector3, radius: number) => void) {
    this.points = new THREE.InstancedMesh(new THREE.SphereGeometry(1, 12, 8), new THREE.MeshBasicMaterial({ color: 0xffffff, depthTest: false, transparent: true }), LANDMARK_NAMES.length);
    this.points.count = 0;
    this.points.frustumCulled = false;
    this.points.renderOrder = 12;
    this.points.visible = false;
    this.points.name = 'frg-face-points';
    this.points.setColorAt(0, this.color);
    const geo = new THREE.BufferGeometry().setAttribute('position', new THREE.BufferAttribute(ringPositions(), 3));
    this.target = new THREE.LineSegments(geo, new THREE.LineBasicMaterial({ depthTest: false, transparent: true, opacity: 0.95 }));
    this.target.frustumCulled = false;
    this.target.renderOrder = 13;
    this.target.visible = false;
    this.target.name = 'frg-face-target';
    host.scene.add(this.points, this.target);
    this.probe = document.createElement('span');
    this.probe.hidden = true;
    host.view.appendChild(this.probe);
    this.tip = document.createElement('div');
    this.tip.className = 'frg-ws-tip';
    this.tip.hidden = true;
    host.view.appendChild(this.tip);
    host.canvas.addEventListener('pointerdown', (e) => this.onDown(e), true);
    host.canvas.addEventListener('pointermove', (e) => this.onMove(e));
    host.canvas.addEventListener('pointerup', (e) => this.onUp(e));
    host.canvas.addEventListener('pointerleave', () => { if (!this.drag) this.setHover(null, 0, 0); });
    new MutationObserver(() => { this.colorsDirty = true; this.host.request(); }).observe(document.documentElement, { attributes: true, attributeFilter: ['class', 'style', 'data-theme'] });
    ctrl.onChange(() => this.sync());
    ctrl.rig.onChange(() => this.sync());
    this.sync();
  }

  onModel(root: THREE.Object3D | null): void {
    this.roots = [];
    root?.traverse((o) => { if (o instanceof THREE.Mesh) this.roots.push(o); });
  }

  onFrame(): void {
    if (this.points.visible) this.layout();
    if (this.target.visible) this.layoutTarget();
  }

  private token(name: string, into: THREE.Color): void {
    this.probe.style.color = '';
    this.probe.style.color = `var(${name})`;
    const raw = getComputedStyle(this.probe).color;
    const parts = raw.replace(/^(rgba?|color)\(/, '').replace(/\)$/, '').replace('srgb', '').split(/[\s,/]+/).filter(Boolean).map(Number);
    if (parts.length >= 3 && parts.slice(0, 3).every((n) => Number.isFinite(n))) {
      const scale = raw.startsWith('color(') ? 1 : 255;
      into.setRGB((parts[0] ?? 0) / scale, (parts[1] ?? 0) / scale, (parts[2] ?? 0) / scale, THREE.SRGBColorSpace);
    }
  }

  private loadColors(): void {
    this.token('--accent-color', this.colors.user);
    this.token('--ok', this.colors.mediapipe);
    this.token('--text-secondary', this.colors.geometric);
    this.token('--text-muted', this.colors.template);
    this.token('--warn', this.colors.low);
    this.token('--text-primary', this.colors.pick);
    this.token('--accent-color-hover', this.colors.accent);
    (this.target.material as THREE.LineBasicMaterial).color.copy(this.colors.accent);
    this.colorsDirty = false;
    this.paintDirty = true;
  }

  private sync(): void {
    const editing = this.ctrl.editing;
    const want = LANDMARK_NAMES.filter((n) => this.ctrl.info.landmarks.has(n));
    this.names = want;
    this.points.count = want.length;
    this.points.visible = editing && want.length > 0;
    const look = this.ctrl.info.target;
    const mode = this.ctrl.rig.mode;
    this.target.visible = look !== null && mode !== 'markers' && mode !== 'paint' && mode !== 'pose';
    if (look && !(this.drag && this.drag.kind === 'target')) this.target.position.set(look[0], look[1], look[2]);
    if (editing && !this.editing) this.frameWanted = true;
    this.editing = editing;
    if (!editing) { this.hover = null; this.tip.hidden = true; }
    this.paintDirty = true;
    this.host.canvas.dataset.face = editing ? '1' : '0';
    if (this.frameWanted && want.length > 0) { this.frameWanted = false; this.frameHead(); }
    this.host.request();
  }

  frameHead(): void {
    const pts = this.names.map((n) => this.ctrl.info.landmarks.get(n)?.p).filter((p): p is Vec3 => !!p);
    if (!pts.length) return;
    const box = new THREE.Box3();
    for (const p of pts) box.expandByPoint(new THREE.Vector3(p[0], p[1], p[2]));
    const sphere = box.getBoundingSphere(new THREE.Sphere());
    this.frameSphere(sphere.center, Math.max(sphere.radius * 1.25, 0.05));
  }

  private position(name: string): THREE.Vector3 | null {
    if (this.drag && this.drag.kind === 'lm' && this.drag.name === name) return this.drag.pos;
    const p = this.ctrl.info.landmarks.get(name)?.p;
    return p ? this.proj.set(p[0], p[1], p[2]) : null;
  }

  private colorOf(name: string): THREE.Color {
    const lm = this.ctrl.info.landmarks.get(name);
    if (!lm) return this.colors.geometric;
    if (lm.source === 'user') return this.colors.user;
    if (lm.confidence < LOW_CONFIDENCE) return this.colors.low;
    return this.colors[lm.source as 'mediapipe' | 'geometric' | 'template'] ?? this.colors.geometric;
  }

  private layout(): void {
    if (this.colorsDirty) this.loadColors();
    const cam = this.host.camera.position;
    const hoverMate = this.hover && this.ctrl.mirror ? mateOf(this.hover) : null;
    for (let i = 0; i < this.names.length; i++) {
      const name = this.names[i] as string;
      const pos = this.position(name);
      if (!pos) continue;
      const hot = name === this.hover || name === this.ctrl.active || name === hoverMate;
      this.scratch.position.copy(pos);
      this.scratch.scale.setScalar(cam.distanceTo(pos) * POINT_SCREEN * (name === this.hover || name === this.ctrl.active ? 1.7 : hot ? 1.3 : 1));
      this.scratch.updateMatrix();
      this.points.setMatrixAt(i, this.scratch.matrix);
      if (this.paintDirty) this.points.setColorAt(i, name === this.hover || name === this.ctrl.active ? this.colors.pick : this.colorOf(name));
    }
    this.points.instanceMatrix.needsUpdate = true;
    if (this.paintDirty && this.points.instanceColor) this.points.instanceColor.needsUpdate = true;
    this.paintDirty = false;
    this.points.boundingSphere = null;
  }

  private layoutTarget(): void {
    if (this.colorsDirty) this.loadColors();
    this.target.quaternion.copy(this.host.camera.quaternion);
    this.target.scale.setScalar(this.host.camera.position.distanceTo(this.target.position) * TARGET_SCREEN);
  }

  private ndc(e: PointerEvent): THREE.Vector2 {
    const rect = this.host.canvas.getBoundingClientRect();
    return new THREE.Vector2(((e.clientX - rect.left) / rect.width) * 2 - 1, -((e.clientY - rect.top) / rect.height) * 2 + 1);
  }

  private screenDistance(p: THREE.Vector3, e: PointerEvent): number {
    const rect = this.host.canvas.getBoundingClientRect();
    this.host.camera.updateMatrixWorld();
    const v = p.clone().project(this.host.camera);
    if (v.z > 1 || v.z < -1) return Infinity;
    return Math.hypot(((v.x + 1) / 2) * rect.width - (e.clientX - rect.left), ((1 - v.y) / 2) * rect.height - (e.clientY - rect.top));
  }

  private hit(e: PointerEvent): { kind: 'lm' | 'target'; name: string } | null {
    let best: { kind: 'lm' | 'target'; name: string } | null = null;
    let bestD = PICK_PX;
    if (this.points.visible) {
      for (const name of this.names) {
        const p = this.ctrl.info.landmarks.get(name)?.p;
        if (!p) continue;
        const d = this.screenDistance(new THREE.Vector3(p[0], p[1], p[2]), e);
        if (d < bestD) { bestD = d; best = { kind: 'lm', name }; }
      }
    }
    if (!best && this.target.visible && this.ctrl.editing && this.screenDistance(this.target.position, e) < TARGET_PX) best = { kind: 'target', name: 'target' };
    return best;
  }

  private setHover(name: string | null, x: number, y: number): void {
    if (name !== this.hover) {
      this.hover = name;
      this.paintDirty = true;
      this.host.canvas.dataset.faceHover = name ? '1' : '0';
      this.host.request();
    }
    if (!name) { if (!this.tip.hidden) this.tip.hidden = true; return; }
    const lm = this.ctrl.info.landmarks.get(name);
    const text = lm ? `${labelOf(name)} · ${t(SOURCE_LABEL[lm.source] ?? lm.source)} · ${Math.round(lm.confidence * 100)}%` : t('Look-at target');
    if (this.tip.textContent !== text) this.tip.textContent = text;
    this.tip.style.transform = `translate(${Math.round(x + 14)}px, ${Math.round(y + 14)}px)`;
    if (this.tip.hidden) this.tip.hidden = false;
  }

  private onMove(e: PointerEvent): void {
    if (this.drag) { this.dragTo(e); return; }
    if (!this.ctrl.editing || e.buttons !== 0) return;
    this.hoverEvent = e;
    if (this.hoverRaf) return;
    this.hoverRaf = requestAnimationFrame(() => {
      this.hoverRaf = 0;
      const ev = this.hoverEvent;
      this.hoverEvent = null;
      if (!ev || !this.ctrl.editing) return;
      const h = this.hit(ev);
      const rect = this.host.view.getBoundingClientRect();
      this.setHover(h ? h.name : null, ev.clientX - rect.left, ev.clientY - rect.top);
    });
  }

  private onDown(e: PointerEvent): void {
    if (e.button !== 0 || !this.ctrl.editing) return;
    if (this.ctrl.placing) { this.click = { x: e.clientX, y: e.clientY }; return; }
    const h = this.hit(e);
    if (!h) return;
    e.stopImmediatePropagation();
    const start = h.kind === 'target' ? this.target.position.clone() : (this.position(h.name) as THREE.Vector3).clone();
    const dir = this.host.camera.getWorldDirection(new THREE.Vector3());
    this.drag = { kind: h.kind, name: h.name, pointer: e.pointerId, moved: false, pos: start, plane: new THREE.Plane().setFromNormalAndCoplanarPoint(dir, start) };
    this.host.setOrbit(false);
    this.host.canvas.setPointerCapture(e.pointerId);
    if (h.kind === 'lm') this.ctrl.setActive(h.name);
  }

  private surface(e: PointerEvent): THREE.Vector3 | null {
    if (!this.roots.length) return null;
    this.host.camera.updateMatrixWorld();
    this.raycaster.setFromCamera(this.ndc(e), this.host.camera);
    const hit = this.raycaster.intersectObjects(this.roots.filter((m) => m.visible), false)[0];
    return hit ? hit.point.clone() : null;
  }

  private onPlane(e: PointerEvent, plane: THREE.Plane): THREE.Vector3 | null {
    this.host.camera.updateMatrixWorld();
    this.raycaster.setFromCamera(this.ndc(e), this.host.camera);
    return this.raycaster.ray.intersectPlane(plane, new THREE.Vector3());
  }

  private dragTo(e: PointerEvent): void {
    const d = this.drag;
    if (!d) return;
    const at = d.kind === 'lm' && !INTERIOR.test(d.name) ? this.surface(e) ?? this.onPlane(e, d.plane) : this.onPlane(e, d.plane);
    if (!at) return;
    d.moved = true;
    d.pos = at;
    if (d.kind === 'target') this.target.position.copy(at);
    this.paintDirty = true;
    this.host.request();
  }

  private onUp(e: PointerEvent): void {
    const c = this.click;
    this.click = null;
    const slot = this.ctrl.placing;
    if (c && slot && e.button === 0 && Math.hypot(e.clientX - c.x, e.clientY - c.y) <= 4) {
      const at = this.surface(e);
      if (at) void this.ctrl.placeMouth(slot, [at.x, at.y, at.z]);
      return;
    }
    const d = this.drag;
    if (!d || e.pointerId !== d.pointer) return;
    this.drag = null;
    this.host.setOrbit(true);
    if (this.host.canvas.hasPointerCapture(d.pointer)) this.host.canvas.releasePointerCapture(d.pointer);
    if (d.moved) {
      const p: Vec3 = [d.pos.x, d.pos.y, d.pos.z];
      if (d.kind === 'lm') void this.ctrl.moveLandmark(d.name, p);
      else void this.ctrl.setLookAt(p);
    }
    this.paintDirty = true;
    this.host.request();
  }
}
