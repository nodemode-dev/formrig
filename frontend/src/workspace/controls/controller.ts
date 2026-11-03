import * as THREE from 'three';
import type { ShellDeps } from '../../shell/deps';
import { confirmAction } from '../../ui/dialogs';
import { t } from '../../ui/i18n';
import type { RigController } from '../rig';
import type { DocSummary, JointInfo } from '../types';
import type { Player } from '../pose/player';
import { ControlOverlay, type PoseHost } from './overlay';
import { applyPose, bindPoseModel, poseModel } from './pose-apply';
import { readState, type AttrInfo, type ControlInfo, type ControlState, type GizmoMode, type PoseArgs, type PoseResult } from './types';

export interface ViewApi {
  setLive(pos: Float32Array | null): void;
  redraw(): void;
}

const message = (err: unknown): string => (err instanceof Error ? err.message : String(err));
const EMPTY: ControlState = { exists: false, controls: [], layers: [], limbs: [], eyes: null, pistons: [] };

export interface FitResult { k: number; rms: number; rmsAll: number | null; saturated: number | null; outliers: number | null; samples: number | null }
export interface BuildOptions { eyes: boolean; spline_chains: boolean; digitigrade: 'auto' | 'on' | 'off' }

function numeric(attrs: Record<string, number | string | boolean>): Record<string, number | string> {
  const out: Record<string, number | string> = {};
  for (const [k, v] of Object.entries(attrs)) out[k] = typeof v === 'boolean' ? (v ? 1 : 0) : v;
  return out;
}

export class ControlsController {
  state: ControlState = EMPTY;
  summary: DocSummary | null = null;
  selected: string | null = null;
  busy = false;
  working = 0;
  restWorlds = new Map<string, number[]>();
  override: GizmoMode | null = null;
  buildOptions: BuildOptions = { eyes: true, spline_chains: true, digitigrade: 'auto' };
  fitRefusal = '';
  overlay: ControlOverlay | null = null;
  private host: PoseHost | null = null;
  private view: ViewApi | null = null;
  private player: (() => Player | null) | null = null;
  private last: PoseResult | null = null;
  private queued: PoseArgs | null = null;
  private flying = false;
  private warned = false;
  private lastMode = 'view';
  private stateKey = '';
  private ticket = 0;
  private paused = false;
  private lastBase = '';
  private entering: Promise<void> | null = null;
  private latest: { name: string; mode: GizmoMode; tr: number[]; rot: number[] } | null = null;
  private start: { name: string; p: THREE.Vector3; q: THREE.Quaternion; t: number[]; r: number[]; lin: THREE.Quaternion } | null = null;
  private readonly frames = new Map<string, THREE.Quaternion>();
  private readonly listeners = new Set<() => void>();

  constructor(private readonly deps: ShellDeps, readonly rig: RigController) {
    rig.onChange(() => this.onRig());
  }

  onChange(cb: () => void): void { this.listeners.add(cb); }

  emit(): void { for (const cb of this.listeners) cb(); }

  get joints(): JointInfo[] { return this.summary?.skeleton?.joints ?? []; }

  get active(): boolean { return this.rig.mode === 'pose'; }

  get bound(): boolean { return this.rig.stage === 'bound'; }

  get exists(): boolean { return this.state.exists; }

  get selectedInfo(): ControlInfo | null {
    return this.selected ? this.state.controls.find((c) => c.name === this.selected) ?? null : null;
  }

  get currentPlayer(): Player | null { return this.player?.() ?? null; }

  attach(host: PoseHost, view: ViewApi, player: () => Player | null): void {
    this.host = host;
    this.view = view;
    this.player = player;
    this.overlay = new ControlOverlay(host, {
      onPick: (name) => this.select(name),
      onDragStart: (name, mode, tr, rot) => this.dragStart(name, mode, tr, rot),
      onDrag: (name, mode, tr, rot) => this.drag(name, mode, tr, rot),
      onDragEnd: (name, mode, tr, rot) => { void this.dragEnd(name, mode, tr, rot); },
    });
  }

  gizmoFor(info: ControlInfo | null): GizmoMode {
    return this.override ?? info?.gizmo ?? 'translate';
  }

  setGizmo(mode: GizmoMode): void {
    this.override = mode;
    this.overlay?.setMode(mode);
    this.emit();
  }

  select(name: string | null): void {
    if (name === this.selected) return;
    this.selected = name;
    this.override = null;
    this.overlay?.select(name);
    this.overlay?.setMode(this.gizmoFor(this.selectedInfo));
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

  setSummary(s: DocSummary | null): void {
    this.summary = s;
    if (!s || !s.skeleton?.joints.length) {
      this.applyState(EMPTY);
      return;
    }
    void this.refreshState();
  }

  async refreshState(): Promise<void> {
    const mine = ++this.ticket;
    let next = EMPTY;
    try {
      next = readState(await this.deps.engine.call<unknown>('control.state'));
    } catch {
      next = EMPTY;
    }
    if (mine !== this.ticket) return;
    this.applyState(next);
    if (next.exists && this.active) this.solve({});
  }

  private applyState(next: ControlState): void {
    const key = JSON.stringify(next);
    if (key === this.stateKey) return;
    this.stateKey = key;
    this.state = next;
    if (!next.exists) { this.restWorlds = new Map(); this.last = null; }
    if (this.selected && !next.controls.some((c) => c.name === this.selected)) {
      this.selected = null;
      this.overlay?.select(null);
    }
    this.overlay?.sync(next.controls);
    this.overlay?.setLayers(next.layers);
    this.emit();
  }

  private onRig(): void {
    const mode = this.rig.mode;
    if (mode === this.lastMode) return;
    const was = this.lastMode;
    this.lastMode = mode;
    if (mode === 'pose') this.enter();
    else if (was === 'pose') this.leave();
  }

  private enter(): void {
    this.overlay?.setEnabled(true);
    this.overlay?.setMode(this.gizmoFor(this.selectedInfo));
    this.measure();
    void this.refreshState().then(() => { if (this.state.exists) this.solve({}); });
    this.emit();
  }

  private leave(): void {
    this.queued = null;
    this.overlay?.setEnabled(false);
    poseModel.targets?.restore();
    this.view?.setLive(null);
    const p = this.currentPlayer;
    if (p?.active) p.seek(p.state.time);
    this.view?.redraw();
    this.emit();
  }

  private measure(): void {
    const root = poseModel.targets?.root;
    if (!root || !this.overlay) return;
    const box = new THREE.Box3().setFromObject(root);
    if (!box.isEmpty()) this.overlay.setUnit(Math.max(box.getSize(new THREE.Vector3()).y, 0.1) * 0.035);
  }

  onModel(root: THREE.Object3D | null, joints: JointInfo[]): void {
    const targets = bindPoseModel(root, joints);
    if (!targets) return;
    this.measure();
    if (this.active && this.last && this.last.joints.length) {
      const live = applyPose(this.last, targets);
      if (live) this.view?.setLive(live);
    }
  }

  onFrame(): boolean {
    this.overlay?.beforeRender();
    if (!this.active || !this.exists) return false;
    const key = this.baseKey();
    if (key !== this.lastBase) {
      this.lastBase = key;
      this.solve({});
    }
    return false;
  }

  private baseKey(): string {
    const p = this.currentPlayer;
    return p?.active ? `${p.index}|${p.state.time.toFixed(4)}` : '';
  }

  solve(args: PoseArgs = {}): void {
    const p = this.currentPlayer;
    this.lastBase = this.baseKey();
    this.queued = p?.active ? { clip: p.index, time: p.state.time, ...args } : args;
    if (!this.flying) void this.pump();
  }

  private async pump(): Promise<void> {
    this.flying = true;
    try {
      while (this.queued) {
        const args = this.queued;
        this.queued = null;
        const r = await this.deps.engine.call<PoseResult>('pose.solve', args);
        this.accept(r);
      }
    } catch (err) {
      this.queued = null;
      if (!this.warned) { this.warned = true; this.deps.toast(message(err), 'error'); }
    } finally {
      this.flying = false;
    }
  }

  private accept(r: PoseResult): void {
    if (!r || !Array.isArray(r.joints)) return;
    this.last = r;
    if (!this.active) return;
    this.overlay?.setWorlds(r.controls ?? []);
    let grew = false;
    for (const c of r.controls ?? []) {
      if (!this.restWorlds.has(c.name)) { this.restWorlds.set(c.name, c.world); grew = true; }
      if (c.frame && c.frame.length >= 16) this.frames.set(c.name, new THREE.Quaternion().setFromRotationMatrix(new THREE.Matrix4().fromArray(c.frame)));
    }
    const live = applyPose(r);
    if (live) this.view?.setLive(live);
    this.host?.request();
    if (grew) this.emit();
  }

  private dragStart(name: string, _mode: GizmoMode, tr: number[], rot: number[]): void {
    const info = this.state.controls.find((c) => c.name === name);
    this.start = { name, p: new THREE.Vector3().fromArray(tr), q: new THREE.Quaternion().fromArray(rot), t: info?.t ?? [0, 0, 0], r: info?.r ?? [0, 0, 0, 1], lin: this.frames.get(name)?.clone() ?? new THREE.Quaternion() };
    this.latest = { name, mode: _mode, tr, rot };
    const want = info && (info.kind === 'ik' || info.kind === 'pole') ? 'ik' : info?.kind === 'fk' ? 'fk' : null;
    if (info && want && this.limbMode(info) !== null && this.limbMode(info) !== want) this.entering = this.switchMode(info, want);
  }

  private async switchMode(info: ControlInfo, to: 'ik' | 'fk'): Promise<void> {
    await this.snap(info.limb, to);
    const after = this.state.controls.find((c) => c.name === info.name);
    const d = this.latest;
    if (d && after && d.name === info.name) {
      this.start = { name: info.name, p: new THREE.Vector3().fromArray(d.tr), q: new THREE.Quaternion().fromArray(d.rot), t: after.t, r: after.r, lin: this.frames.get(info.name)?.clone() ?? new THREE.Quaternion() };
    }
    this.entering = null;
    if (d && this.overlay?.isDragging) this.drag(d.name, d.mode, d.tr, d.rot);
  }

  private patchFor(name: string, mode: GizmoMode, tr: number[], rot: number[]): { t?: number[]; r?: number[] } {
    const s = this.start;
    if (!s || s.name !== name) return mode === 'translate' ? { t: tr } : { r: rot };
    if (mode === 'translate') {
      const d = new THREE.Vector3(tr[0] ?? 0, tr[1] ?? 0, tr[2] ?? 0).sub(s.p).applyQuaternion(s.lin.clone().invert());
      return { t: [(s.t[0] ?? 0) + d.x, (s.t[1] ?? 0) + d.y, (s.t[2] ?? 0) + d.z] };
    }
    const r1 = new THREE.Quaternion().fromArray(s.r).multiply(s.q.clone().invert()).multiply(new THREE.Quaternion().fromArray(rot)).normalize();
    return { r: r1.toArray() };
  }

  private drag(name: string, mode: GizmoMode, tr: number[], rot: number[]): void {
    const p = this.currentPlayer;
    if (!this.paused && p?.state.playing) { p.pause(); this.paused = true; }
    this.latest = { name, mode, tr, rot };
    if (this.entering) return;
    this.solve({ controls: { [name]: this.patchFor(name, mode, tr, rot) } });
  }

  private async dragEnd(name: string, mode: GizmoMode, tr: number[], rot: number[]): Promise<void> {
    this.paused = false;
    if (this.entering) await this.entering;
    const patch = this.patchFor(name, mode, tr, rot);
    this.start = null;
    await this.set(name, patch);
  }

  async set(name: string, patch: { t?: number[]; r?: number[]; attrs?: Record<string, number | string | boolean> }): Promise<void> {
    const body: Record<string, unknown> = { name, ...patch };
    if (patch.attrs) body.attrs = numeric(patch.attrs);
    await this.run('Pose', async () => {
      await this.deps.engine.call('control.set', body);
      return true;
    });
    await this.refreshState();
    this.solve({});
  }

  previewAttr(name: string, attr: string, value: number | string | boolean): void {
    this.solve({ controls: { [name]: { attrs: numeric({ [attr]: value }) } } });
  }

  async build(): Promise<void> {
    if (!this.bound || this.working) return;
    if (this.exists && !(await confirmAction(t('Rebuild controls'), t('Rebuilding the control rig discards the stored pose.'), t('Rebuild'), true))) return;
    await this.run('Building controls', async () => {
      await this.deps.engine.call('control.build', { options: { ...this.buildOptions } });
      return true;
    });
    await this.refreshState();
    if (this.exists && this.rig.mode !== 'pose') this.rig.setMode('pose');
    this.solve({});
  }

  setBuildOptions(patch: Partial<BuildOptions>): void {
    this.buildOptions = { ...this.buildOptions, ...patch };
    this.emit();
  }

  async remove(): Promise<void> {
    if (!this.exists || this.working) return;
    if (!(await confirmAction(t('Remove controls'), t('This deletes the control rig and its stored pose.'), t('Remove'), true))) return;
    await this.run('Removing controls', async () => { await this.deps.engine.call('control.remove', {}); return true; });
    this.select(null);
    await this.refreshState();
    poseModel.targets?.restore();
    this.view?.setLive(null);
    this.view?.redraw();
  }

  async reset(names?: string[]): Promise<void> {
    if (!this.exists || this.working) return;
    await this.run('Reset pose', async () => {
      await this.deps.engine.call('control.reset', names && names.length ? { names } : {});
      return true;
    });
    await this.refreshState();
    this.solve({});
  }

  async snap(limb: string, to: 'ik' | 'fk'): Promise<void> {
    if (!limb || this.working) return;
    await this.run('Snap', async () => {
      await this.deps.engine.call('control.snap', { limb, to });
      return true;
    });
    await this.refreshState();
    this.solve({});
  }

  async setSpace(name: string, space: string): Promise<void> {
    await this.run('Space', async () => {
      await this.deps.engine.call('control.space', { name, space });
      return true;
    });
    await this.refreshState();
    this.solve({});
  }

  private async advanced(label: string, name: string, args: object): Promise<unknown> {
    const out = await this.run(label, async () => ({ r: await this.deps.engine.call<unknown>(name, args) }));
    await this.refreshState();
    this.solve({});
    return out?.r;
  }

  async setLimb(limb: string, settings: Record<string, unknown>): Promise<void> {
    if (!this.exists || !limb) return;
    await this.advanced('Limb settings', 'control.limb', { limb, settings });
  }

  async setEyes(patch: Record<string, unknown>): Promise<void> {
    if (!this.exists) return;
    await this.advanced('Eyes', 'control.eyes', patch);
  }

  async setPiston(args: Record<string, unknown>): Promise<void> {
    if (!this.exists) return;
    await this.advanced('Piston', 'control.piston', args);
  }

  async removePiston(name: string): Promise<void> {
    if (!this.exists || !name) return;
    if (this.selected === name) this.select(null);
    await this.advanced('Piston', 'control.piston_remove', { name });
  }

  async fitCoupling(limb: string, clip: number): Promise<FitResult | null> {
    if (!this.exists || !limb) return null;
    this.fitRefusal = '';
    const end = this.deps.status.working('Fit coupling');
    this.working++;
    this.emit();
    let r: unknown = null;
    try { r = await this.deps.engine.call<unknown>('control.fit_coupling', { limb, clip }); } catch (err) { this.fitRefusal = message(err); } finally {
      this.working--;
      end();
    }
    await this.refreshState();
    this.solve({});
    this.emit();
    const rec = r && typeof r === 'object' ? (r as Record<string, unknown>) : {};
    const k = Number(rec.k);
    const rms = Number(rec.rms_hock_error_deg ?? rec.rms_deg ?? rec.rms);
    const opt = (v: unknown): number | null => (typeof v === 'number' && Number.isFinite(v) ? v : null);
    return Number.isFinite(k) ? { k, rms: Number.isFinite(rms) ? rms : 0, rmsAll: opt(rec.rms_all_frames_deg), saturated: opt(rec.saturated_frames), outliers: opt(rec.outlier_frames), samples: opt(rec.samples) } : null;
  }

  async setLayer(layer: string, visible: boolean): Promise<void> {
    this.state = { ...this.state, layers: this.state.layers.map((l) => (l.name === layer ? { ...l, visible } : l)) };
    this.overlay?.setLayers(this.state.layers);
    this.emit();
    await this.run('Layers', async () => {
      await this.deps.engine.call('control.layers', { layer, visible });
      return true;
    });
    await this.refreshState();
  }

  async key(target: string, time: number | null): Promise<void> {
    if (!this.exists || this.working) return;
    const p = this.currentPlayer;
    const clips = p?.clips ?? [];
    const existing = target === '' ? -1 : clips.findIndex((c) => c.name === target);
    const at = time ?? (existing >= 0 && p?.index === existing ? p.state.time : 0);
    let created = '';
    const args: Record<string, unknown> = { time: Math.max(0, at) };
    if (existing >= 0) args.clip = existing;
    else {
      let n = clips.length + 1;
      while (clips.some((c) => c.name === `${t('Pose')} ${n}`)) n++;
      created = `${t('Pose')} ${n}`;
      args.name = created;
    }
    const ok = await this.run('Key pose', async () => {
      await this.deps.engine.call('control.key', args);
      return true;
    });
    if (ok) {
      this.deps.toast(`${t('Keyed')} ${created || target} · ${Math.max(0, at).toFixed(2)} s`);
      if (created && p) p.request(created);
    }
  }

  attrsFor(info: ControlInfo | null): Array<{ owner: string; attr: AttrInfo }> {
    if (!info) return [];
    const out = info.attrs.map((attr) => ({ owner: info.name, attr }));
    const props = info.kind === 'props' || !info.limb ? undefined : this.state.controls.find((c) => c.kind === 'props' && c.limb === info.limb);
    if (props) for (const attr of props.attrs) out.push({ owner: props.name, attr });
    return out;
  }

  private limbMode(info: ControlInfo | undefined): 'ik' | 'fk' | null {
    if (!info || !info.limb) return null;
    const props = this.state.controls.find((c) => c.kind === 'props' && c.limb === info.limb);
    const ik = props?.attrs.find((a) => a.name === 'ik');
    if (!ik) return null;
    return Number(ik.value) >= 0.5 ? 'ik' : 'fk';
  }
}
