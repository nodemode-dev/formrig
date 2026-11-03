import * as THREE from 'three';
import { OrbitControls } from 'three/addons/controls/OrbitControls.js';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { TransformControls } from 'three/addons/controls/TransformControls.js';
import type { GLTFParser } from 'three/addons/loaders/GLTFLoader.js';
import type { PoseHost } from './controls/overlay';
import type { PaintHost } from './skin/types';
import { DeformPreview } from './deform';
import { jointPosition, type DocSummary, type JointInfo, type RigMode, type Tool, type Vec3, type ViewMode } from './types';

export interface ViewportEvents {
  onPick(index: number | null): void;
  onHover(index: number | null, x: number, y: number): void;
  onFail(message: string): void;
  onMarkerPick(id: string): void;
  onMarkerMove(id: string, position: Vec3): void;
  onPlace(position: Vec3): void;
  onJointMove(index: number, position: Vec3): void;
}

export interface MarkerView {
  id: string;
  label: string;
  state: 'user' | 'guess' | 'missing' | 'optional';
  position: Vec3 | null;
  active: boolean;
}

interface MarkerSprite { sprite: THREE.Sprite; key: string; w: number; h: number }

interface MaterialState { transparent: boolean; opacity: number; depthWrite: boolean }
type Wireable = THREE.Material & { wireframe?: boolean };

const DEFAULT_DIR = new THREE.Vector3(0.55, 0.35, 1).normalize();
const MARKER_SCREEN = 0.0055;

function disposeMaterial(m: THREE.Material): void {
  for (const value of Object.values(m)) if (value instanceof THREE.Texture) value.dispose();
  m.dispose();
}

function disposeTree(root: THREE.Object3D): void {
  root.traverse((o) => {
    if (o instanceof THREE.SkinnedMesh) o.skeleton.dispose();
    if (o instanceof THREE.Mesh || o instanceof THREE.Line || o instanceof THREE.Points) {
      o.geometry.dispose();
      const mat = o.material as THREE.Material | THREE.Material[];
      for (const m of Array.isArray(mat) ? mat : [mat]) disposeMaterial(m);
    }
  });
}

export class Viewport {
  private renderer: THREE.WebGLRenderer | null = null;
  private readonly scene = new THREE.Scene();
  private readonly camera = new THREE.PerspectiveCamera(35, 1, 0.01, 2000);
  private controls: OrbitControls | null = null;
  private readonly probe: HTMLElement;
  private readonly raycaster = new THREE.Raycaster();
  private readonly loader = new GLTFLoader();
  private readonly gridMinor = new THREE.LineSegments(new THREE.BufferGeometry(), new THREE.LineBasicMaterial({ transparent: true, opacity: 0.35 }));
  private readonly gridAxis = new THREE.LineSegments(new THREE.BufferGeometry(), new THREE.LineBasicMaterial({ transparent: true, opacity: 0.9 }));
  private readonly overlay = new THREE.Group();
  private readonly bonesLine = new THREE.LineSegments(new THREE.BufferGeometry(), new THREE.LineBasicMaterial({ transparent: true, opacity: 0.8, depthTest: false }));
  private markers: THREE.InstancedMesh | null = null;
  private readonly markerGeo = new THREE.SphereGeometry(1, 14, 10);
  private readonly markerMat = new THREE.MeshBasicMaterial({ color: 0xffffff, depthTest: false, transparent: true });
  private model: THREE.Object3D | null = null;
  private joints: JointInfo[] = [];
  private mats = new Map<Wireable, MaterialState>();
  private mode: ViewMode = 'shaded';
  private tool: Tool = 'select';
  private skeletonOn = true;
  private selected: number | null = null;
  private hover: number | null = null;
  private bounds = new THREE.Box3(new THREE.Vector3(-0.5, 0, -0.5), new THREE.Vector3(0.5, 1.8, 0.5));
  private gridExtent = 0;
  private lastDist = 0;
  private markersDirty = true;
  private raf = 0;
  private down: { x: number; y: number } | null = null;
  private pendingMove: PointerEvent | null = null;
  private moveRaf = 0;
  private colors = { accent: new THREE.Color(), accentHover: new THREE.Color(), pick: new THREE.Color() };
  private readonly scratch = new THREE.Object3D();
  private themeRaf = 0;
  private gizmo: TransformControls | null = null;
  private readonly gizmoTarget = new THREE.Object3D();
  private gizmoFrom = new THREE.Vector3();
  private readonly sprites = new Map<string, MarkerSprite>();
  private markerList: MarkerView[] = [];
  private themeRev = 0;
  private rigMode: RigMode = 'view';
  private drag: { id: string; moved: boolean; pos: THREE.Vector3 | null; pointer: number } | null = null;
  private viewH = 1;
  private live: Float32Array | null = null;
  private deform: DeformPreview | null = null;
  onModel: ((root: THREE.Object3D | null, clips: THREE.AnimationClip[], joints: JointInfo[]) => void) | null = null;
  onFrame: (() => boolean) | null = null;
  modelHook: ((root: THREE.Object3D, parser: GLTFParser) => void) | null = null;

  constructor(private readonly canvas: HTMLCanvasElement, private readonly view: HTMLElement, private readonly events: ViewportEvents) {
    this.probe = document.createElement('span');
    this.probe.hidden = true;
    view.appendChild(this.probe);
    try {
      this.renderer = new THREE.WebGLRenderer({ canvas, antialias: true, alpha: false, powerPreference: 'high-performance' });
    } catch (err) {
      events.onFail(err instanceof Error ? err.message : String(err));
      return;
    }
    this.renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
    this.deform = new DeformPreview(this.renderer, () => this.request());
    const hemi = new THREE.HemisphereLight(0xffffff, 0x404048, 1.6);
    const key = new THREE.DirectionalLight(0xffffff, 2.2);
    key.position.set(2, 4, 3);
    const fill = new THREE.DirectionalLight(0xffffff, 0.7);
    fill.position.set(-3, 2, -2);
    this.scene.add(hemi, key, fill, this.gridMinor, this.gridAxis, this.overlay);
    this.bonesLine.renderOrder = 10;
    this.overlay.add(this.bonesLine);
    this.controls = new OrbitControls(this.camera, canvas);
    this.controls.enableDamping = true;
    this.controls.dampingFactor = 0.12;
    this.controls.zoomToCursor = true;
    this.controls.screenSpacePanning = true;
    this.controls.minDistance = 0.02;
    this.controls.addEventListener('change', () => this.request());
    this.scene.add(this.gizmoTarget);
    this.gizmo = new TransformControls(this.camera, canvas);
    this.gizmo.setMode('translate');
    this.gizmo.setSize(0.75);
    this.gizmo.addEventListener('change', () => this.request());
    this.gizmo.addEventListener('dragging-changed', (ev) => {
      if (this.controls) this.controls.enabled = !ev.value;
      if (ev.value) this.gizmoFrom.copy(this.gizmoTarget.position);
      else this.finishGizmo();
    });
    const helper = this.gizmo.getHelper();
    helper.renderOrder = 13;
    this.scene.add(helper);
    canvas.addEventListener('pointerdown', (e) => this.onDownCapture(e), true);
    canvas.addEventListener('pointerdown', (e) => this.onDown(e));
    canvas.addEventListener('pointerup', (e) => this.onUp(e));
    canvas.addEventListener('pointermove', (e) => this.onMove(e));
    canvas.addEventListener('pointerleave', () => this.setHover(null, 0, 0));
    new ResizeObserver(() => this.resize()).observe(view);
    new MutationObserver(() => this.scheduleTheme()).observe(document.documentElement, { attributes: true, attributeFilter: ['class', 'style', 'data-theme'] });
    this.applyTheme();
    this.buildGrid(5, 0);
    this.frameSphere(new THREE.Vector3(0, 0.9, 0), 1.2, false);
    this.resize();
  }

  get ok(): boolean { return this.renderer !== null; }

  private token(name: string): THREE.Color {
    this.probe.style.color = '';
    this.probe.style.color = `var(${name})`;
    const raw = getComputedStyle(this.probe).color;
    const c = new THREE.Color();
    const parts = raw.replace(/^(rgba?|color)\(/, '').replace(/\)$/, '').replace('srgb', '').split(/[\s,/]+/).filter(Boolean).map(Number);
    if (parts.length >= 3 && parts.slice(0, 3).every((n) => Number.isFinite(n))) {
      const scale = raw.startsWith('color(') ? 1 : 255;
      c.setRGB((parts[0] ?? 0) / scale, (parts[1] ?? 0) / scale, (parts[2] ?? 0) / scale, THREE.SRGBColorSpace);
    }
    return c;
  }

  private scheduleTheme(): void {
    if (this.themeRaf) return;
    this.themeRaf = requestAnimationFrame(() => { this.themeRaf = 0; this.applyTheme(); });
  }

  private applyTheme(): void {
    if (!this.renderer) return;
    this.renderer.setClearColor(this.token('--canvas-bg'));
    const grid = this.token('--grid-color');
    (this.gridMinor.material as THREE.LineBasicMaterial).color.copy(grid);
    (this.gridAxis.material as THREE.LineBasicMaterial).color.copy(this.token('--text-muted'));
    this.colors.accent.copy(this.token('--accent-color'));
    this.colors.accentHover.copy(this.token('--accent-color-hover'));
    this.colors.pick.copy(this.token('--text-primary'));
    (this.bonesLine.material as THREE.LineBasicMaterial).color.copy(this.colors.accent);
    this.markersDirty = true;
    this.themeRev++;
    this.setMarkers(this.markerList);
    this.request();
  }

  private buildGrid(extent: number, y: number): void {
    if (extent !== this.gridExtent) {
      const minor: number[] = [];
      const axis: number[] = [];
      for (let i = -extent; i <= extent; i++) {
        const target = i === 0 ? axis : minor;
        target.push(-extent, 0, i, extent, 0, i, i, 0, -extent, i, 0, extent);
      }
      this.gridMinor.geometry.dispose();
      this.gridAxis.geometry.dispose();
      this.gridMinor.geometry = new THREE.BufferGeometry().setAttribute('position', new THREE.Float32BufferAttribute(minor, 3));
      this.gridAxis.geometry = new THREE.BufferGeometry().setAttribute('position', new THREE.Float32BufferAttribute(axis, 3));
      this.gridExtent = extent;
    }
    this.gridMinor.position.y = y;
    this.gridAxis.position.y = y;
  }

  private resize(): void {
    if (!this.renderer) return;
    const w = Math.max(1, this.view.clientWidth);
    const h = Math.max(1, this.view.clientHeight);
    this.renderer.setSize(w, h, false);
    this.viewH = h;
    this.camera.aspect = w / h;
    this.camera.updateProjectionMatrix();
    this.draw();
  }

  private request(): void {
    if (this.raf || !this.renderer) return;
    this.raf = requestAnimationFrame(() => { this.raf = 0; this.draw(); });
  }

  private draw(): void {
    if (!this.renderer) return;
    const animating = this.onFrame?.() ?? false;
    const moving = this.controls?.update() ?? false;
    this.syncMarkers();
    this.syncSprites();
    this.deform?.frame(this.camera, this.model);
    this.renderer.render(this.scene, this.camera);
    if (moving || animating) this.request();
  }

  private syncMarkers(): void {
    if (!this.markers || !this.controls) return;
    const dist = this.camera.position.distanceTo(this.controls.target);
    if (!this.markersDirty && Math.abs(dist - this.lastDist) < this.lastDist * 0.004) return;
    this.lastDist = dist;
    this.markersDirty = false;
    const base = dist * MARKER_SCREEN;
    for (let i = 0; i < this.joints.length; i++) {
      const j = this.joints[i];
      if (!j) continue;
      const [x, y, z] = this.live ? [this.live[i * 3] ?? 0, this.live[i * 3 + 1] ?? 0, this.live[i * 3 + 2] ?? 0] : jointPosition(j);
      const s = base * (i === this.selected ? 1.7 : i === this.hover ? 1.35 : 1);
      this.scratch.position.set(x, y, z);
      this.scratch.scale.setScalar(s);
      this.scratch.updateMatrix();
      this.markers.setMatrixAt(i, this.scratch.matrix);
      this.markers.setColorAt(i, i === this.selected ? this.colors.pick : i === this.hover ? this.colors.accentHover : this.colors.accent);
    }
    this.markers.instanceMatrix.needsUpdate = true;
    if (this.markers.instanceColor) this.markers.instanceColor.needsUpdate = true;
    this.markers.boundingSphere = null;
  }

  private buildOverlay(joints: JointInfo[]): void {
    if (this.markers) {
      this.overlay.remove(this.markers);
      this.markers.dispose();
      this.markers = null;
    }
    this.joints = joints;
    const lines: number[] = [];
    for (const j of joints) {
      if (j.parent === null) continue;
      const p = joints[j.parent];
      if (!p) continue;
      lines.push(...jointPosition(p), ...jointPosition(j));
    }
    this.bonesLine.geometry.dispose();
    this.bonesLine.geometry = new THREE.BufferGeometry().setAttribute('position', new THREE.Float32BufferAttribute(lines, 3));
    if (joints.length) {
      this.markers = new THREE.InstancedMesh(this.markerGeo, this.markerMat, joints.length);
      this.markers.renderOrder = 11;
      this.markers.frustumCulled = false;
      this.markers.setColorAt(0, this.colors.accent);
      this.overlay.add(this.markers);
    }
    this.markersDirty = true;
    this.overlay.visible = this.skeletonOn;
  }

  setLive(pos: Float32Array | null): void {
    this.live = pos && pos.length >= this.joints.length * 3 ? pos : null;
    const attr = this.bonesLine.geometry.getAttribute('position') as THREE.BufferAttribute | undefined;
    if (attr) {
      let o = 0;
      for (let i = 0; i < this.joints.length; i++) {
        const j = this.joints[i];
        const pj = j && j.parent !== null ? this.joints[j.parent] : undefined;
        if (!j || !pj || j.parent === null) continue;
        const a = this.live ? [this.live[j.parent * 3] ?? 0, this.live[j.parent * 3 + 1] ?? 0, this.live[j.parent * 3 + 2] ?? 0] : jointPosition(pj);
        const b = this.live ? [this.live[i * 3] ?? 0, this.live[i * 3 + 1] ?? 0, this.live[i * 3 + 2] ?? 0] : jointPosition(j);
        attr.setXYZ(o++, a[0] ?? 0, a[1] ?? 0, a[2] ?? 0);
        attr.setXYZ(o++, b[0] ?? 0, b[1] ?? 0, b[2] ?? 0);
      }
      attr.needsUpdate = true;
    }
    this.bonesLine.frustumCulled = this.live === null;
    this.markersDirty = true;
  }

  redraw(): void {
    this.markersDirty = true;
    this.request();
  }

  async refreshBlendMask(): Promise<void> {
    await this.deform?.refreshMasks();
  }

  async swap(bytes: ArrayBuffer | null, summary: DocSummary | null, frame: boolean): Promise<void> {
    if (!this.renderer) return;
    let next: THREE.Object3D | null = null;
    let clips: THREE.AnimationClip[] = [];
    if (bytes && bytes.byteLength) {
      try {
        const gltf = await new Promise<{ scene: THREE.Group; animations: THREE.AnimationClip[]; parser: GLTFParser }>((resolve, reject) => this.loader.parse(bytes, '', resolve, reject));
        next = gltf.scene;
        this.deform?.attach(next, gltf.parser);
        this.modelHook?.(next, gltf.parser);
        clips = gltf.animations;
      } catch (err) {
        this.events.onFail(err instanceof Error ? err.message : String(err));
        return;
      }
    }
    const old = this.model;
    if (next) {
      next.traverse((o) => { if (o instanceof THREE.Mesh) o.frustumCulled = false; });
      this.scene.add(next);
    }
    this.model = next;
    if (old) {
      this.scene.remove(old);
      this.deform?.release(old);
      disposeTree(old);
    }
    if (next) void this.deform?.refreshMasks();
    this.collectMaterials();
    this.applyMode();
    this.buildOverlay(summary?.skeleton?.joints ?? []);
    this.live = null;
    this.onModel?.(next, clips, summary?.skeleton?.joints ?? []);
    this.updateGizmo();
    const box = new THREE.Box3();
    if (summary?.bounds) box.set(new THREE.Vector3(...(summary.bounds.min as [number, number, number])), new THREE.Vector3(...(summary.bounds.max as [number, number, number])));
    else if (next) box.setFromObject(next);
    if (!box.isEmpty()) {
      const was = this.bounds.getBoundingSphere(new THREE.Sphere()).radius;
      const now = box.getBoundingSphere(new THREE.Sphere()).radius;
      if (now > 0 && was > 0 && (now / was > 4 || was / now > 4)) frame = true;
      this.bounds = box;
      const size = box.getSize(new THREE.Vector3());
      this.buildGrid(Math.min(100, Math.max(5, Math.ceil(Math.max(size.x, size.z) * 1.5))), box.min.y);
    }
    if (this.selected !== null && this.selected >= this.joints.length) this.selected = null;
    this.hover = null;
    if (frame && next) this.frameAll(false);
    this.markersDirty = true;
    await this.deform?.ready(this.scene, this.camera, next);
    this.draw();
  }

  private collectMaterials(): void {
    this.mats = new Map();
    this.model?.traverse((o) => {
      if (!(o instanceof THREE.Mesh)) return;
      const mat = o.material as THREE.Material | THREE.Material[];
      for (const m of Array.isArray(mat) ? mat : [mat]) this.mats.set(m, { transparent: m.transparent, opacity: m.opacity, depthWrite: m.depthWrite });
    });
  }

  private applyMode(): void {
    const xray = this.mode === 'xray';
    for (const [m, o] of this.mats) {
      if ('wireframe' in m) m.wireframe = this.mode === 'wire';
      m.transparent = xray || o.transparent;
      m.opacity = xray ? Math.min(o.opacity, 0.32) : o.opacity;
      m.depthWrite = xray ? false : o.depthWrite;
      m.needsUpdate = true;
    }
  }

  setView(mode: ViewMode): void {
    if (mode === this.mode) return;
    this.mode = mode;
    this.applyMode();
    this.request();
  }

  setTool(tool: Tool): void {
    this.tool = tool;
    if (tool === 'orbit') this.setHover(null, 0, 0);
    this.canvas.dataset.tool = tool;
  }

  setSkeleton(on: boolean): void {
    this.skeletonOn = on;
    this.overlay.visible = on;
    if (!on) this.setHover(null, 0, 0);
    this.request();
  }

  setSelected(index: number | null): void {
    if (index === this.selected) return;
    this.selected = index;
    this.markersDirty = true;
    this.updateGizmo();
    this.request();
  }

  private frameSphere(center: THREE.Vector3, radius: number, keepDir: boolean): void {
    if (!this.controls) return;
    const dir = keepDir ? this.camera.position.clone().sub(this.controls.target).normalize() : DEFAULT_DIR.clone();
    const vfov = THREE.MathUtils.degToRad(this.camera.fov);
    const hfov = 2 * Math.atan(Math.tan(vfov / 2) * this.camera.aspect);
    const dist = (radius / Math.sin(Math.min(vfov, hfov) / 2)) * 1.1;
    this.controls.target.copy(center);
    this.camera.position.copy(center).addScaledVector(dir, dist);
    this.camera.near = Math.max(dist / 200, 0.001);
    this.camera.far = Math.max(dist * 200, 2000);
    this.camera.updateProjectionMatrix();
    this.controls.maxDistance = Math.max(dist * 20, 50);
    this.controls.update();
    this.markersDirty = true;
    this.request();
  }

  private frameAll(keepDir: boolean): void {
    const sphere = this.bounds.getBoundingSphere(new THREE.Sphere());
    this.frameSphere(sphere.center, Math.max(sphere.radius, 0.05), keepDir);
  }

  frame(): void {
    const j = this.selected !== null ? this.joints[this.selected] : undefined;
    if (!j) { this.frameAll(true); return; }
    const sphere = this.bounds.getBoundingSphere(new THREE.Sphere());
    const [x, y, z] = jointPosition(j);
    this.frameSphere(new THREE.Vector3(x, y, z), Math.max(sphere.radius * 0.22, 0.05), true);
  }

  private pick(e: PointerEvent): number | null {
    if (!this.markers || !this.skeletonOn || !this.renderer || this.rigMode === 'markers' || this.rigMode === 'pose' || this.rigMode === 'face') return null;
    const rect = this.canvas.getBoundingClientRect();
    const ndc = new THREE.Vector2(((e.clientX - rect.left) / rect.width) * 2 - 1, -((e.clientY - rect.top) / rect.height) * 2 + 1);
    this.camera.updateMatrixWorld();
    this.raycaster.setFromCamera(ndc, this.camera);
    const hit = this.raycaster.intersectObject(this.markers, false)[0];
    return hit && hit.instanceId !== undefined ? hit.instanceId : null;
  }

  private setHover(index: number | null, x: number, y: number): void {
    if (index !== this.hover) {
      this.hover = index;
      this.markersDirty = true;
      this.canvas.dataset.hover = index === null ? '0' : '1';
      this.request();
    }
    this.events.onHover(index, x, y);
  }

  setHoverFromList(index: number | null): void {
    if (index === this.hover) return;
    this.hover = index;
    this.markersDirty = true;
    this.request();
  }

  private onDown(e: PointerEvent): void {
    this.down = e.button === 0 ? { x: e.clientX, y: e.clientY } : null;
  }

  private onUp(e: PointerEvent): void {
    if (this.drag) { this.endDrag(); return; }
    const d = this.down;
    this.down = null;
    if (!d || this.tool !== 'select') return;
    if (Math.hypot(e.clientX - d.x, e.clientY - d.y) > 4) return;
    if (this.rigMode === 'markers') {
      const at = this.surfacePoint(e);
      if (at) this.events.onPlace([at.x, at.y, at.z]);
      return;
    }
    if (this.gizmo && (this.gizmo.dragging || this.gizmo.axis)) return;
    this.events.onPick(this.pick(e));
  }

  private onMove(e: PointerEvent): void {
    if (this.drag) { this.dragTo(e); return; }
    if (this.tool !== 'select' || e.buttons !== 0) return;
    this.pendingMove = e;
    if (this.moveRaf) return;
    this.moveRaf = requestAnimationFrame(() => {
      this.moveRaf = 0;
      const ev = this.pendingMove;
      this.pendingMove = null;
      if (!ev) return;
      const rect = this.view.getBoundingClientRect();
      this.setHover(this.pick(ev), ev.clientX - rect.left, ev.clientY - rect.top);
    });
  }

  jointName(index: number): string {
    return this.joints[index]?.name ?? '';
  }

  setRigMode(mode: RigMode): void {
    this.rigMode = mode;
    this.setHover(null, 0, 0);
    this.canvas.dataset.rig = mode;
    for (const s of this.sprites.values()) s.sprite.visible = mode === 'markers' && s.sprite.userData.placed === true;
    this.updateGizmo();
    this.request();
  }

  private updateGizmo(): void {
    if (!this.gizmo || this.gizmo.dragging) return;
    const j = this.selected === null ? undefined : this.joints[this.selected];
    if (this.rigMode === 'skeleton' && j) {
      const [x, y, z] = jointPosition(j);
      this.gizmoTarget.position.set(x, y, z);
      this.gizmoTarget.updateMatrixWorld();
      this.gizmo.attach(this.gizmoTarget);
    } else this.gizmo.detach();
    this.request();
  }

  private finishGizmo(): void {
    if (this.rigMode !== 'skeleton' || this.selected === null) return;
    const p = this.gizmoTarget.position;
    if (p.distanceTo(this.gizmoFrom) < 1e-5) return;
    this.events.onJointMove(this.selected, [p.x, p.y, p.z]);
  }

  private markerStyle(state: MarkerView['state']): string {
    const name = state === 'user' ? '--accent-color' : state === 'guess' ? '--text-secondary' : state === 'missing' ? '--warn' : '--text-muted';
    return this.token(name).getStyle(THREE.SRGBColorSpace);
  }

  private makeSprite(m: MarkerView): MarkerSprite {
    const dpr = 2;
    const family = getComputedStyle(this.view).fontFamily || 'sans-serif';
    const fs = 12 * dpr;
    const r = 7 * dpr;
    const pad = 3 * dpr;
    const gap = 5 * dpr;
    const canvas = document.createElement('canvas');
    const ctx = canvas.getContext('2d') as CanvasRenderingContext2D;
    ctx.font = `600 ${fs}px ${family}`;
    const text = m.active ? ctx.measureText(m.label).width : 0;
    const w = m.active ? Math.ceil(pad * 2 + r * 2 + gap + text + gap * 2) : Math.ceil(pad * 2 + r * 2);
    const h = Math.ceil(pad * 2 + r * 2);
    canvas.width = w;
    canvas.height = h;
    ctx.font = `600 ${fs}px ${family}`;
    ctx.textBaseline = 'middle';
    const tagX = pad + r * 2 + gap;
    if (m.active) {
      ctx.fillStyle = this.token('--surface-2').getStyle(THREE.SRGBColorSpace);
      ctx.globalAlpha = 0.86;
      ctx.beginPath();
      ctx.roundRect(tagX, pad, w - tagX - pad, h - pad * 2, 4 * dpr);
      ctx.fill();
      ctx.globalAlpha = 1;
      ctx.fillStyle = this.token('--text-primary').getStyle(THREE.SRGBColorSpace);
      ctx.fillText(m.label, tagX + gap, h / 2 + dpr * 0.5);
    }
    ctx.beginPath();
    ctx.arc(pad + r, h / 2, r, 0, Math.PI * 2);
    ctx.fillStyle = this.markerStyle(m.state);
    ctx.fill();
    ctx.lineWidth = (m.active ? 2.5 : 1.5) * dpr;
    ctx.strokeStyle = m.active ? this.token('--text-primary').getStyle(THREE.SRGBColorSpace) : this.token('--canvas-bg').getStyle(THREE.SRGBColorSpace);
    ctx.stroke();
    const tex = new THREE.CanvasTexture(canvas);
    tex.colorSpace = THREE.SRGBColorSpace;
    const mat = new THREE.SpriteMaterial({ map: tex, depthTest: false, depthWrite: false, transparent: true });
    const sprite = new THREE.Sprite(mat);
    sprite.center.set((pad + r) / w, 0.5);
    sprite.renderOrder = m.active ? 15 : 14;
    sprite.name = m.id;
    sprite.frustumCulled = false;
    return { sprite, key: '', w: w / dpr, h: h / dpr };
  }

  private dropSprite(s: MarkerSprite): void {
    this.scene.remove(s.sprite);
    s.sprite.material.map?.dispose();
    s.sprite.material.dispose();
  }

  setMarkers(list: MarkerView[]): void {
    this.markerList = list;
    if (!this.renderer) return;
    const seen = new Set<string>();
    for (const m of list) {
      seen.add(m.id);
      const key = `${m.label}|${m.state}|${m.active ? 1 : 0}|${this.themeRev}`;
      let entry = this.sprites.get(m.id);
      if (!entry || entry.key !== key) {
        if (entry) this.dropSprite(entry);
        entry = this.makeSprite(m);
        entry.key = key;
        this.sprites.set(m.id, entry);
        this.scene.add(entry.sprite);
      }
      entry.sprite.userData.placed = m.position !== null;
      if (m.position && !(this.drag && this.drag.id === m.id)) entry.sprite.position.set(m.position[0], m.position[1], m.position[2]);
      entry.sprite.visible = this.rigMode === 'markers' && m.position !== null;
    }
    for (const [id, entry] of this.sprites) {
      if (seen.has(id)) continue;
      this.dropSprite(entry);
      this.sprites.delete(id);
    }
    this.request();
  }

  private syncSprites(): void {
    if (!this.sprites.size || !this.controls) return;
    const dist = this.camera.position.distanceTo(this.controls.target);
    const unit = (2 * dist * Math.tan(THREE.MathUtils.degToRad(this.camera.fov) / 2)) / Math.max(1, this.viewH);
    for (const s of this.sprites.values()) s.sprite.scale.set(s.w * unit, s.h * unit, 1);
  }

  private pickSprite(e: PointerEvent): string | null {
    if (this.rigMode !== 'markers' || !this.sprites.size) return null;
    const rect = this.canvas.getBoundingClientRect();
    const ndc = new THREE.Vector2(((e.clientX - rect.left) / rect.width) * 2 - 1, -((e.clientY - rect.top) / rect.height) * 2 + 1);
    this.camera.updateMatrixWorld();
    this.raycaster.setFromCamera(ndc, this.camera);
    const live = Array.from(this.sprites.values()).filter((s) => s.sprite.visible).map((s) => s.sprite);
    const hit = this.raycaster.intersectObjects(live, false)[0];
    return hit ? hit.object.name : null;
  }

  surfacePoint(e: PointerEvent): THREE.Vector3 | null {
    if (!this.model || !this.renderer) return null;
    const rect = this.canvas.getBoundingClientRect();
    const ndc = new THREE.Vector2(((e.clientX - rect.left) / rect.width) * 2 - 1, -((e.clientY - rect.top) / rect.height) * 2 + 1);
    this.camera.updateMatrixWorld();
    this.raycaster.setFromCamera(ndc, this.camera);
    const meshes: THREE.Mesh[] = [];
    this.model.traverse((o) => { if (o instanceof THREE.Mesh && o.visible) meshes.push(o); });
    const sides = meshes.map((m) => (m.material as THREE.Material).side);
    for (const m of meshes) (m.material as THREE.Material).side = THREE.DoubleSide;
    const hits = this.raycaster.intersectObjects(meshes, false);
    meshes.forEach((m, i) => { (m.material as THREE.Material).side = sides[i] ?? THREE.FrontSide; });
    if (!hits.length) return null;
    const dir = this.raycaster.ray.direction;
    const facing = (h: THREE.Intersection): number => (h.face ? h.face.normal.clone().transformDirection(h.object.matrixWorld).dot(dir) : 0);
    const enterAt = Math.max(0, hits.findIndex((h) => facing(h) < 0));
    const entry = hits[enterAt] as THREE.Intersection;
    const exit = hits.slice(enterAt + 1).find((h) => facing(h) > 0);
    return exit ? entry.point.clone().add(exit.point).multiplyScalar(0.5) : entry.point.clone();
  }

  private onDownCapture(e: PointerEvent): void {
    if (e.button !== 0 || this.tool !== 'select' || this.rigMode !== 'markers') return;
    const id = this.pickSprite(e);
    if (!id) return;
    e.stopImmediatePropagation();
    this.down = null;
    this.drag = { id, moved: false, pos: null, pointer: e.pointerId };
    if (this.controls) this.controls.enabled = false;
    this.canvas.setPointerCapture(e.pointerId);
    this.events.onMarkerPick(id);
  }

  private dragTo(e: PointerEvent): void {
    const d = this.drag;
    if (!d) return;
    const at = this.surfacePoint(e);
    if (!at) return;
    d.moved = true;
    d.pos = at;
    const entry = this.sprites.get(d.id);
    if (entry) entry.sprite.position.copy(at);
    this.request();
  }

  private endDrag(): void {
    const d = this.drag;
    this.drag = null;
    if (!d) return;
    if (this.controls) this.controls.enabled = true;
    if (this.canvas.hasPointerCapture(d.pointer)) this.canvas.releasePointerCapture(d.pointer);
    if (d.moved && d.pos) this.events.onMarkerMove(d.id, [d.pos.x, d.pos.y, d.pos.z]);
    else this.setMarkers(this.markerList);
  }

  poseHost(): PoseHost {
    return {
      scene: this.scene,
      camera: this.camera,
      canvas: this.canvas,
      view: this.view,
      request: () => this.request(),
      setOrbit: (on) => { if (this.controls) this.controls.enabled = on; },
    };
  }

  paintHost(): PaintHost {
    return {
      canvas: this.canvas,
      view: this.view,
      camera: this.camera,
      request: () => this.request(),
      setPaintMouse: (on) => {
        if (!this.controls) return;
        this.controls.mouseButtons = on
          ? { LEFT: THREE.MOUSE.ROTATE, MIDDLE: THREE.MOUSE.ROTATE, RIGHT: THREE.MOUSE.PAN }
          : { LEFT: THREE.MOUSE.ROTATE, MIDDLE: THREE.MOUSE.DOLLY, RIGHT: THREE.MOUSE.PAN };
      },
      frameSphere: (center, radius) => this.frameSphere(center, radius, true),
    };
  }
}
