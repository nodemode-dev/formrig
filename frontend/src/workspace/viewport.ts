import * as THREE from 'three';
import { OrbitControls } from 'three/addons/controls/OrbitControls.js';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { jointPosition, type DocSummary, type JointInfo, type Tool, type ViewMode } from './types';

export interface ViewportEvents {
  onPick(index: number | null): void;
  onHover(index: number | null, x: number, y: number): void;
  onFail(message: string): void;
}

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
    const moving = this.controls?.update() ?? false;
    this.syncMarkers();
    this.renderer.render(this.scene, this.camera);
    if (moving) this.request();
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
      const [x, y, z] = jointPosition(j);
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

  async swap(bytes: ArrayBuffer | null, summary: DocSummary | null, frame: boolean): Promise<void> {
    if (!this.renderer) return;
    let next: THREE.Object3D | null = null;
    if (bytes && bytes.byteLength) {
      try {
        const gltf = await new Promise<{ scene: THREE.Group }>((resolve, reject) => this.loader.parse(bytes, '', resolve, reject));
        next = gltf.scene;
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
      disposeTree(old);
    }
    this.collectMaterials();
    this.applyMode();
    this.buildOverlay(summary?.skeleton?.joints ?? []);
    const box = new THREE.Box3();
    if (summary?.bounds) box.set(new THREE.Vector3(...(summary.bounds.min as [number, number, number])), new THREE.Vector3(...(summary.bounds.max as [number, number, number])));
    else if (next) box.setFromObject(next);
    if (!box.isEmpty()) {
      this.bounds = box;
      const size = box.getSize(new THREE.Vector3());
      this.buildGrid(Math.min(100, Math.max(5, Math.ceil(Math.max(size.x, size.z) * 1.5))), box.min.y);
    }
    if (this.selected !== null && this.selected >= this.joints.length) this.selected = null;
    this.hover = null;
    if (frame && next) this.frameAll(false);
    this.markersDirty = true;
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
    if (!this.markers || !this.skeletonOn || !this.renderer) return null;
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
    const d = this.down;
    this.down = null;
    if (!d || this.tool !== 'select') return;
    if (Math.hypot(e.clientX - d.x, e.clientY - d.y) > 4) return;
    this.events.onPick(this.pick(e));
  }

  private onMove(e: PointerEvent): void {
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
}
