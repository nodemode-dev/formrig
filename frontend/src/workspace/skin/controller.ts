import * as THREE from 'three';
import type { ShellDeps } from '../../shell/deps';
import { confirmAction } from '../../ui/dialogs';
import { t } from '../../ui/i18n';
import type { RigController } from '../rig';
import type { DocSummary, JointInfo } from '../types';
import { BrushTool } from './brush';
import { PaintSurface, type Stroke } from './surface';
import { ALL_MESHES, WeightOps } from './weight-ops';
import type { BindResult, BindSettings, BrushMode, BrushSettings, DisplayMode, PaintHost, PartOverride, SkinPart, SkinReport, StrokeMesh, WeightData, ReportWorst } from './types';
import { fetchWeights } from './weight-data';
import { BASE_LAYER, decodeMask, readLayerList, readReply, CHANNEL_LABEL, type MeshLayers, type PaintChannel } from './layers';

const BIND_KEY = 'formrig.skin.bind';
const BRUSH_KEY = 'formrig.skin.brush';

export const DEFAULT_BIND: BindSettings = { method: 'voxel', max_influences: 4, resolution: 256, smooth: 2, prune: 0.01 };
export const DEFAULT_BRUSH: BrushSettings = { mode: 'replace', value: 1, radius: 48, strength: 1, falloff: 'smooth', mirror: false, normalize: 'interactive' };

export interface ToolSettings { smoothIterations: number; smoothStrength: number; pruneThreshold: number; limitMax: number }

const message = (err: unknown): string => (err instanceof Error ? err.message : String(err));

function load<T extends object>(key: string, base: T): T {
  try {
    const raw = localStorage.getItem(key);
    if (!raw) return { ...base };
    const parsed = JSON.parse(raw) as Partial<T>;
    return { ...base, ...parsed };
  } catch { return { ...base }; }
}

function save(key: string, value: object): void {
  try { localStorage.setItem(key, JSON.stringify(value)); } catch { return; }
}

export class SkinController {
  readonly surface = new PaintSurface();
  readonly ops = new WeightOps(this);
  summary: DocSummary | null = null;
  parts: SkinPart[] = [];
  overrides = new Map<number, PartOverride>();
  settings: BindSettings = load(BIND_KEY, DEFAULT_BIND);
  brush: BrushSettings = load(BRUSH_KEY, DEFAULT_BRUSH);
  tools: ToolSettings = { smoothIterations: 3, smoothStrength: 0.5, pruneThreshold: 0.01, limitMax: 4 };
  display: DisplayMode = 'joint';
  channel: PaintChannel = 'weights';
  layerMeshes: MeshLayers[] = [];
  maskHook: () => void = () => undefined;
  bindResult: BindResult | null = null;
  report: SkinReport | null = null;
  reportMode: 'quick' | 'rom' = 'quick';
  binding = false;
  reporting = false;
  working = 0;
  joint: number | null = null;
  filter = '';
  locks = new Set<number>();
  present = new Set<number>();
  hud = '';
  private host: PaintHost | null = null;
  private tool: BrushTool | null = null;
  private link: ((index: number | null) => void) | null = null;
  private jointData: WeightData | null = null;
  private domData: WeightData | null = null;
  private partsKey = '';
  private lastMode = 'view';
  private ticket = 0;
  private partsTicket = 0;
  private probe: HTMLElement | null = null;
  private readonly listeners = new Set<() => void>();

  commands: Set<string> | null = null;

  constructor(private readonly deps: ShellDeps, readonly rig: RigController) {
    rig.onChange(() => this.onRig());
    void deps.engine.catalogue().then((c) => { this.commands = new Set(c.commands.map((x) => x.id)); this.emit(); void this.refreshLayers(); }, () => undefined);
  }

  has(id: string): boolean { return this.commands !== null && this.commands.has(id); }

  onChange(cb: () => void): void { this.listeners.add(cb); }

  emit(): void { for (const cb of this.listeners) cb(); }

  get joints(): JointInfo[] { return this.summary?.skeleton?.joints ?? []; }

  get painting(): boolean { return this.rig.mode === 'paint'; }

  get ready(): boolean { return this.rig.stage === 'skeleton' || this.rig.stage === 'bound'; }

  get bound(): boolean { return this.rig.stage === 'bound'; }

  get busy(): boolean { return this.binding || this.working > 0; }

  jointName(i: number | null): string {
    return i === null ? '' : this.joints.find((j) => j.index === i)?.name ?? String(i);
  }

  attachHost(host: PaintHost, link: (index: number | null) => void): void {
    this.host = host;
    this.link = link;
    this.probe = document.createElement('span');
    this.probe.hidden = true;
    host.view.appendChild(this.probe);
    this.surface.onDirty = () => host.request();
    this.tool = new BrushTool(host, this);
  }

  screenPoint(x: number, y: number): number[] | null {
    const v = this.host?.view;
    if (!v) return null;
    const w = Math.max(1, v.clientWidth);
    const h = Math.max(1, v.clientHeight);
    return [((x / w) * 2 - 1) * (w / h), -(y / h) * 2 + 1];
  }

  screenView(): number[] | null {
    const cam = this.host?.camera;
    const view = this.host?.view;
    if (!cam || !view) return null;
    cam.updateMatrixWorld();
    const aspect = Math.max(1, view.clientWidth) / Math.max(1, view.clientHeight);
    return new THREE.Matrix4().makeScale(aspect, 1, 1).multiply(cam.projectionMatrix).multiply(cam.matrixWorldInverse).toArray();
  }

  tokenColor(name: string): THREE.Color {
    const c = new THREE.Color();
    if (!this.probe) return c;
    this.probe.style.color = '';
    this.probe.style.color = `var(${name})`;
    const raw = getComputedStyle(this.probe).color;
    const parts = raw.replace(/^(rgba?|color)\(/, '').replace(/\)$/, '').replace('srgb', '').split(/[\s,/]+/).filter(Boolean).map(Number);
    if (parts.length >= 3 && parts.slice(0, 3).every((n) => Number.isFinite(n))) {
      const scale = raw.startsWith('color(') ? 1 : 255;
      c.setRGB((parts[0] ?? 0) / scale, (parts[1] ?? 0) / scale, (parts[2] ?? 0) / scale, THREE.SRGBColorSpace);
    }
    return c;
  }

  setSummary(s: DocSummary | null): void {
    this.summary = s;
    this.surface.setCounts(s?.meshes.map((m) => m.vertices) ?? []);
    const stored = s?.skin_locks ?? s?.rig?.skin_locks;
    if (Array.isArray(stored)) this.locks = new Set(stored);
    const key = s ? `${s.meshes.map((m) => `${m.name}:${m.vertices}`).join('|')}#${this.joints.length}#${this.ready ? 1 : 0}` : '';
    if (key !== this.partsKey) {
      this.partsKey = key;
      this.overrides = new Map();
      this.ops.reset();
      void this.loadParts();
    }
    if (this.joint !== null && !this.joints.some((j) => j.index === this.joint)) this.joint = null;
    this.emit();
  }

  private async loadParts(): Promise<void> {
    const mine = ++this.partsTicket;
    if (!this.ready || !this.rig.hasMesh) { this.parts = []; this.emit(); return; }
    try {
      const r = await this.deps.engine.call<{ parts: SkinPart[] }>('skin.parts');
      if (mine !== this.partsTicket) return;
      this.parts = Array.isArray(r.parts) ? r.parts : [];
    } catch {
      if (mine !== this.partsTicket) return;
      this.parts = [];
    }
    this.emit();
  }

  partState(p: SkinPart): PartOverride {
    return this.overrides.get(p.component) ?? { mode: p.mode, joint: p.joint };
  }

  setPart(p: SkinPart, patch: Partial<PartOverride>): void {
    const cur = this.partState(p);
    const next = { ...cur, ...patch };
    if (next.mode === p.mode && next.joint === p.joint) this.overrides.delete(p.component);
    else this.overrides.set(p.component, next);
    this.emit();
  }

  setSettings(patch: Partial<BindSettings>): void {
    this.settings = { ...this.settings, ...patch };
    save(BIND_KEY, this.settings);
    this.emit();
  }

  setBrush(patch: Partial<BrushSettings>): void {
    this.brush = { ...this.brush, ...patch };
    save(BRUSH_KEY, this.brush);
    this.emit();
  }

  setTools(patch: Partial<ToolSettings>): void {
    this.tools = { ...this.tools, ...patch };
    this.emit();
  }

  private async run<T>(label: string, fn: () => Promise<T>): Promise<T | undefined> {
    const end = this.deps.status.working(label);
    this.working++;
    this.emit();
    try { return await fn(); } catch (err) {
      this.deps.toast(message(err), 'error');
      this.deps.status.setHint(message(err), true);
      return undefined;
    } finally {
      this.working--;
      end();
      this.emit();
    }
  }

  call<T>(label: string, name: string, args: object): Promise<T | undefined> {
    return this.run(label, () => this.deps.engine.call<T>(name, args));
  }

  ask<T>(name: string, args: object): Promise<T> {
    return this.deps.engine.call<T>(name, args);
  }

  async attempt<T>(label: string, name: string, args: object): Promise<{ value?: T; error?: string }> {
    const end = this.deps.status.working(label);
    this.working++;
    this.emit();
    try { return { value: await this.deps.engine.call<T>(name, args) }; } catch (err) { return { error: message(err) }; } finally {
      this.working--;
      end();
      this.emit();
    }
  }

  callMany<T>(label: string, name: string, list: object[]): Promise<T[] | undefined> {
    return this.run(label, async () => {
      const out: T[] = [];
      for (const args of list) out.push(await this.deps.engine.call<T>(name, args));
      return out;
    });
  }

  async bind(): Promise<void> {
    if (!this.ready || this.binding) return;
    if (this.bound && !(await confirmAction(t('Bind again'), t('Binding again replaces every weight, including painted edits.'), t('Bind'), true))) return;
    const overrides = this.parts
      .filter((p) => this.overrides.has(p.component))
      .map((p) => { const o = this.partState(p); return o.joint === null ? { component: p.component, mode: o.mode } : { component: p.component, mode: o.mode, joint: o.joint }; });
    const args: Record<string, unknown> = { ...this.settings };
    if (overrides.length) args.parts = overrides;
    this.binding = true;
    this.bindResult = null;
    this.emit();
    const end = this.deps.status.working('Binding skin');
    try {
      const r = await this.deps.engine.call<{ bind?: BindResult }>('skin.bind', args);
      this.bindResult = r.bind ?? null;
    } catch (err) {
      this.deps.toast(message(err), 'error');
      this.deps.status.setHint(message(err), true);
      this.binding = false;
      end();
      this.emit();
      return;
    }
    this.binding = false;
    end();
    this.emit();
    await this.runReport('quick');
  }

  async runReport(mode: 'quick' | 'rom' = this.reportMode): Promise<void> {
    if (!this.bound && !(this.summary?.meshes.some((m) => m.skinned))) return;
    this.reportMode = mode;
    this.reporting = true;
    this.emit();
    const end = this.deps.status.working('Skin report');
    try {
      this.report = await this.deps.engine.call<SkinReport>('skin.report', { poses: mode });
    } catch (err) {
      this.deps.toast(message(err), 'error');
    }
    this.reporting = false;
    end();
    this.emit();
  }

  frameVertex(w: ReportWorst): void {
    const p = this.surface.vertexPosition(w.mesh, w.vertex);
    if (p && this.host) this.host.frameSphere(p, 0.12);
    if (w.joint !== undefined && w.joint !== null) this.link?.(w.joint);
  }

  isLocked(j: number): boolean { return this.locks.has(j); }

  notify(text: string): void { this.deps.toast(text); }

  async setLock(joint: number, locked: boolean): Promise<void> {
    const prev = new Set(this.locks);
    if (locked) this.locks.add(joint); else this.locks.delete(joint);
    this.emit();
    const ok = await this.run('Lock joint', async () => {
      const r = await this.deps.engine.call<{ locks?: number[] }>('weights.lock', { joints: [joint], locked });
      if (Array.isArray(r?.locks)) this.locks = new Set(r.locks);
      return true;
    });
    if (!ok) { this.locks = prev; this.emit(); }
  }

  setJoint(index: number | null, notify = true): void {
    if (index === this.joint) return;
    this.joint = index;
    this.emit();
    if (notify) this.link?.(index);
    void this.refreshData();
  }

  followSelection(index: number | null): void {
    if (this.painting && index !== null && index !== this.joint) this.setJoint(index, false);
  }

  setDisplay(mode: DisplayMode): void {
    if (mode === this.display) return;
    this.display = mode;
    this.emit();
    this.pushData();
  }

  private pushData(): void {
    this.surface.setData(this.jointData, this.domData, this.display === 'dominant');
  }

  async prefetch(): Promise<void> {
    if (!this.painting) return;
    await this.fetchData();
    this.pushData();
  }

  private async fetchData(): Promise<void> {
    const blend = this.channel !== 'weights';
    const layers = this.refreshLayers();
    if (this.channel === 'mask') await layers;
    const [joint, dom] = await Promise.all([
      blend ? this.fetchBlend() : this.joint === null ? Promise.resolve(null) : fetchWeights(this.joint).catch(() => null),
      fetchWeights(-1).catch(() => null),
    ]);
    await layers;
    this.jointData = joint;
    this.domData = dom;
    const present = new Set<number>();
    if (dom) for (let i = 0; i < dom.data.length; i++) { const j = Math.round(dom.data[i] as number); if (j >= 0) present.add(j); }
    if (joint && this.joint !== null && !blend) { let any = false; for (let i = 0; i < joint.data.length; i++) if ((joint.data[i] as number) > 1e-4) { any = true; break; } if (any) present.add(this.joint); }
    this.present = present;
    this.emit();
  }

  private async refreshData(): Promise<void> {
    if (!this.painting) return;
    const mine = ++this.ticket;
    await this.fetchData();
    if (mine !== this.ticket) return;
    this.pushData();
  }

  private defaultJoint(): number | null {
    const list = this.joints;
    if (!list.length) return null;
    const pick = list.find((j) => /^(hips|pelvis|root)$/i.test(j.name)) ?? list[0];
    return pick ? pick.index : null;
  }

  private onRig(): void {
    const mode = this.rig.mode;
    if (mode === this.lastMode) return;
    const was = this.lastMode;
    this.lastMode = mode;
    if (mode === 'paint') void this.enter();
    else if (was === 'paint') this.leave();
  }

  private async enter(): Promise<void> {
    if (this.joint === null) { this.joint = this.defaultJoint(); this.link?.(this.joint); }
    this.surface.setZero(this.tokenColor('--text-muted').multiplyScalar(0.45));
    this.surface.selectColor.copy(this.tokenColor('--text-primary'));
    await this.fetchData();
    if (!this.painting) return;
    this.pushData();
    this.surface.setEnabled(true);
    this.host?.setPaintMouse(true);
    this.tool?.setActive(true);
    this.emit();
  }

  private leave(): void {
    this.ticket++;
    this.tool?.setActive(false);
    this.host?.setPaintMouse(false);
    this.surface.setEnabled(false);
    this.emit();
  }

  strokeBody(stroke: Stroke): StrokeMesh[] {
    const meshes: StrokeMesh[] = [];
    for (const [mesh, verts] of stroke) {
      const indices: number[] = [];
      const falloff: number[] = [];
      for (const [v, f] of verts) { indices.push(v); falloff.push(Math.round(f * 1000) / 1000); }
      if (indices.length) meshes.push({ mesh, indices, falloff });
    }
    return meshes;
  }

  async commitStroke(stroke: Stroke, mode: BrushMode): Promise<void> {
    const meshes = this.strokeBody(stroke);
    if (!meshes.length || this.joint === null) { this.surface.clearPreview(); return; }
    const b = this.brush;
    if (this.channel !== 'weights') { await this.commitChannel(meshes, mode); return; }
    const ok = await this.run('Painting weights', async () => {
      await this.deps.engine.call('weights.stroke', { joint: this.joint, mode, value: b.value, meshes, normalize: b.normalize, mirror: b.mirror });
      return true;
    });
    if (!ok) this.surface.clearPreview();
  }

  private async act(label: string, name: string, args: object): Promise<void> {
    await this.run(label, async () => {
      const r = await this.deps.engine.call<{ locks?: number[] }>(name, args);
      if (Array.isArray(r?.locks)) this.locks = new Set(r.locks);
      return true;
    });
  }

  flood(): Promise<void> {
    if (this.channel !== 'weights') return this.floodChannel();
    if (this.joint === null) return Promise.resolve();
    return this.act('Flood', 'weights.flood', { joint: this.joint, mode: this.brush.mode, value: this.brush.value });
  }

  smooth(all: boolean): Promise<void> {
    const args: Record<string, unknown> = { iterations: this.tools.smoothIterations, strength: this.tools.smoothStrength };
    if (!all && this.joint !== null) args.joint = this.joint;
    return this.act('Smooth weights', 'weights.smooth', args);
  }

  mirror(from: 'left' | 'right'): Promise<void> { return this.act('Mirror weights', 'weights.mirror', { from }); }

  prune(): Promise<void> { return this.act('Prune weights', 'weights.prune', { threshold: this.tools.pruneThreshold }); }

  limit(): Promise<void> { return this.act('Limit influences', 'weights.limit', { max: this.tools.limitMax }); }

  normalize(): Promise<void> { return this.act('Normalise weights', 'weights.normalize', {}); }

  resetJoint(): Promise<void> {
    if (this.joint === null) return Promise.resolve();
    return this.act('Reset joint', 'weights.reset', { joint: this.joint });
  }

  async weightsAt(mesh: number, vertex: number): Promise<Array<{ joint: number; name: string; weight: number }>> {
    const r = await this.deps.engine.call<{ influences: Array<{ joint: number; name: string; weight: number }> }>('weights.at', { mesh, vertex });
    return r.influences ?? [];
  }

  paintLabel(): string {
    return t(CHANNEL_LABEL[this.channel]);
  }

  layersOf(mesh: number): MeshLayers | null {
    return this.layerMeshes.find((m) => m.mesh === mesh) ?? null;
  }

  skinnedMeshes(): number[] {
    return (this.summary?.meshes ?? []).map((m, i) => (m.skinned ? i : -1)).filter((i) => i >= 0);
  }

  maskReady(): boolean {
    return this.scopeMeshes().some((m) => (this.layersOf(m)?.active ?? BASE_LAYER) >= 0);
  }

  private scopeMeshes(): number[] {
    const m = this.ops.activeMesh;
    const all = this.skinnedMeshes();
    return m === ALL_MESHES ? all : all.filter((x) => x === m);
  }

  async refreshLayers(): Promise<void> {
    if (!this.has('layers.list') || !this.skinnedMeshes().length) {
      if (this.layerMeshes.length) { this.layerMeshes = []; this.emit(); }
      return;
    }
    try { this.layerMeshes = readLayerList(await this.deps.engine.call<unknown>('layers.list', {})); } catch { this.layerMeshes = []; }
    this.emit();
  }

  private async fetchBlend(): Promise<WeightData | null> {
    const meshes = this.summary?.meshes ?? [];
    const layer = this.channel === 'mask';
    if (!meshes.length || !this.has(layer ? 'layers.get' : 'dq.get')) return null;
    const total = meshes.reduce((n, m) => n + m.vertices, 0);
    const data = new Float32Array(total);
    if (layer) data.fill(1);
    let offset = 0;
    for (let i = 0; i < meshes.length; i++) {
      const count = meshes[i]?.vertices ?? 0;
      const above = this.layersOf(i)?.active ?? BASE_LAYER;
      if (meshes[i]?.skinned && (!layer || above >= 0)) {
        try {
          const r = await this.deps.engine.call<{ mask?: string }>(layer ? 'layers.get' : 'dq.get', layer ? { mesh: i, layer: above } : { mesh: i });
          const values = typeof r.mask === 'string' ? decodeMask(r.mask) : null;
          if (values && values.length === count) data.set(values, offset);
        } catch { offset += count; continue; }
      }
      offset += count;
    }
    return { epoch: 0, counts: meshes.map((m) => m.vertices), data };
  }

  setChannel(next: PaintChannel): void {
    if (next === this.channel) return;
    this.channel = next;
    if (next !== 'weights' && (this.brush.mode === 'smooth' || this.brush.mode === 'sharpen')) this.setBrush({ mode: 'replace' });
    this.emit();
    void this.refreshData();
  }

  private blendMode(): string {
    const m = this.brush.mode;
    return m === 'smooth' || m === 'sharpen' ? 'replace' : m;
  }

  private async commitChannel(meshes: StrokeMesh[], mode: BrushMode): Promise<void> {
    const b = this.brush;
    const blend = this.channel === 'blend';
    const list: Array<{ name: string; args: object }> = [];
    for (const m of meshes) {
      if (blend) list.push({ name: 'dq.paint', args: { mesh: m.mesh, indices: m.indices, falloff: m.falloff, value: b.value, mode: mode === 'smooth' || mode === 'sharpen' ? 'replace' : mode } });
      else {
        const layer = this.layersOf(m.mesh)?.active ?? BASE_LAYER;
        if (layer >= 0) list.push({ name: 'layers.mask', args: { mesh: m.mesh, layer, op: 'paint', value: b.value, indices: m.indices, falloff: m.falloff } });
      }
    }
    if (!list.length) { this.surface.clearPreview(); this.notify(t('Choose a layer above the base to paint its mask')); return; }
    const ok = await this.run(blend ? 'Painting the blend mask' : 'Painting the layer mask', async () => {
      for (const c of list) this.absorb(await this.deps.engine.call<unknown>(c.name, c.args));
      return true;
    });
    if (!ok) this.surface.clearPreview();
  }

  private async floodChannel(): Promise<void> {
    const blend = this.channel === 'blend';
    const value = this.brush.value;
    const list: Array<{ name: string; args: object }> = [];
    for (const mesh of this.scopeMeshes()) {
      if (blend) list.push({ name: 'dq.flood', args: { mesh, value, mode: this.blendMode() } });
      else {
        const layer = this.layersOf(mesh)?.active ?? BASE_LAYER;
        if (layer >= 0) list.push({ name: 'layers.mask', args: { mesh, layer, op: 'flood', value } });
      }
    }
    if (!list.length) { this.notify(t('Choose a layer above the base to paint its mask')); return; }
    await this.run(blend ? 'Flooding the blend mask' : 'Flooding the layer mask', async () => {
      for (const c of list) this.absorb(await this.deps.engine.call<unknown>(c.name, c.args));
      return true;
    });
  }

  async blendAction(kind: 'smooth' | 'clear'): Promise<void> {
    const list = this.scopeMeshes().map((mesh) => (kind === 'clear'
      ? { name: 'dq.clear', args: { mesh } }
      : { name: 'dq.smooth', args: { mesh, iterations: this.tools.smoothIterations, strength: this.tools.smoothStrength } }));
    if (!list.length) return;
    await this.run(kind === 'clear' ? 'Clearing the blend mask' : 'Smoothing the blend mask', async () => {
      for (const c of list) this.absorb(await this.deps.engine.call<unknown>(c.name, c.args));
      return true;
    });
  }

  async layerCall(label: string, name: string, args: object): Promise<boolean> {
    const done = await this.run(label, async () => {
      if (!this.absorb(await this.deps.engine.call<unknown>(name, args))) await this.refreshLayers();
      return true;
    });
    return done === true;
  }

  private absorb(reply: unknown): boolean {
    const fresh = readReply(reply);
    if (!fresh) return false;
    this.maskHook();
    this.layerMeshes = [...this.layerMeshes.filter((m) => m.mesh !== fresh.mesh), fresh].sort((a, b) => a.mesh - b.mesh);
    return true;
  }
}
