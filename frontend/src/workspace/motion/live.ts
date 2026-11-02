import * as THREE from 'three';
import type { ShellDeps } from '../../shell/deps';
import type { Player } from '../pose/player';
import type { JointInfo, RigMode } from '../types';
import type { Viewport } from '../viewport';
import type { MotionController } from './controller';
import { ColliderOverlay } from './overlay';
import { readStep } from './types';

const SETTLE_MS = 2500;
const MIN_DT = 1 / 240;
const MAX_DT = 1 / 15;

interface Rest { p: THREE.Vector3; q: THREE.Quaternion; s: THREE.Vector3 }

const tmp = new THREE.Matrix4();

export class SpringLive {
  private model: THREE.Object3D | null = null;
  private joints: JointInfo[] = [];
  private names: string[] = [];
  private bones: Array<THREE.Object3D | null> = [];
  private byName = new Map<string, THREE.Object3D>();
  private rest: Array<Rest | null> = [];
  private springSet = new Set<number>();
  private cache: Array<{ index: number; local: number[] }> = [];
  private flight = false;
  private broken = -1;
  private sig = '';
  private settleUntil = 0;
  private lastStep = 0;
  private lastClip = -2;
  private applied = false;
  private lastPreview = true;
  private lastStateRev = -1;
  private lastShow = true;
  private overlay: ColliderOverlay | null = null;
  steps = 0;

  constructor(private readonly deps: ShellDeps, private readonly motion: MotionController, private readonly player: Player, private readonly viewport: Viewport, private readonly mode: () => RigMode, view: HTMLElement) {
    this.overlay = new ColliderOverlay(view, () => viewport.redraw());
    this.lastPreview = motion.preview;
    this.lastShow = motion.showColliders;
    const prevModel = viewport.onModel;
    viewport.onModel = (root, clips, joints) => { prevModel?.(root, clips, joints); this.attach(root, joints); };
    const prevFrame = viewport.onFrame;
    viewport.onFrame = () => this.frame(prevFrame?.() ?? false);
    motion.onChange(() => this.onMotion());
    motion.resetHook = () => { this.cache = []; this.applied = false; this.restoreRest(); this.viewport.redraw(); };
  }

  private attach(root: THREE.Object3D | null, joints: JointInfo[]): void {
    this.model = root;
    this.joints = joints;
    this.names = joints.map((j) => j.name);
    this.bones = [];
    this.rest = [];
    this.byName = new Map();
    this.cache = [];
    this.applied = false;
    this.flight = false;
    this.sig = '';
    this.lastClip = -2;
    this.lastStateRev = -1;
    this.overlay?.forget();
    if (root) {
      root.traverse((o) => {
        const have = this.byName.get(o.name);
        if (!have || (!(have as THREE.Bone).isBone && (o as THREE.Bone).isBone)) this.byName.set(o.name, o);
      });
      for (const j of joints) {
        const b = this.byName.get(THREE.PropertyBinding.sanitizeNodeName(j.name)) ?? null;
        this.bones.push(b);
        this.rest.push(b ? { p: b.position.clone(), q: b.quaternion.clone(), s: b.scale.clone() } : null);
      }
      for (const j of joints) {
        const b = this.bones[j.index];
        if (b) this.byName.set(j.name, b);
      }
    }
    this.syncSprings();
    this.syncOverlay();
    this.settleUntil = performance.now() + SETTLE_MS;
  }

  private syncSprings(): void {
    this.springSet = new Set();
    for (const c of this.motion.state.springs) for (const j of c.joints) {
      const i = this.names.indexOf(j.joint);
      if (i >= 0) this.springSet.add(i);
    }
  }

  private syncOverlay(): void {
    this.overlay?.sync(this.model, this.motion.state.colliders, this.byName, this.motion.showColliders);
    this.lastShow = this.motion.showColliders;
  }

  private onMotion(): void {
    if (this.motion.stateRev !== this.lastStateRev) {
      this.lastStateRev = this.motion.stateRev;
      this.syncSprings();
      this.syncOverlay();
      this.cache = [];
      this.applied = false;
      this.broken = -1;
      this.settleUntil = performance.now() + SETTLE_MS;
    } else if (this.motion.showColliders !== this.lastShow) this.syncOverlay();
    if (this.motion.preview !== this.lastPreview) {
      this.lastPreview = this.motion.preview;
      if (!this.motion.preview) { this.restoreRest(); this.cache = []; }
      else this.settleUntil = performance.now() + SETTLE_MS;
    }
    this.viewport.redraw();
  }

  private restoreRest(): void {
    for (const i of this.springSet) {
      const b = this.bones[i];
      const r = this.rest[i];
      if (!b || !r) continue;
      b.position.copy(r.p);
      b.quaternion.copy(r.q);
      b.scale.copy(r.s);
    }
    this.model?.updateMatrixWorld(true);
  }

  private signature(): string {
    let a = 0;
    let b = 0;
    for (let i = 0; i < this.bones.length; i++) {
      if (this.springSet.has(i)) continue;
      const o = this.bones[i];
      if (!o) continue;
      const p = o.position;
      const q = o.quaternion;
      a += (p.x * 3.1 + p.y * 5.3 + p.z * 7.7) * (i + 1);
      b += (q.x * 2.3 + q.y * 4.1 + q.z * 6.7 + q.w * 8.9) * (i + 1);
    }
    return `${a.toFixed(5)}|${b.toFixed(5)}`;
  }

  private locals(): number[][] {
    return this.bones.map((b, i) => {
      const r = this.rest[i];
      if (this.springSet.has(i) && r) return tmp.compose(r.p, r.q, r.s).toArray();
      if (b) return tmp.compose(b.position, b.quaternion, b.scale).toArray();
      return this.joints[i]?.local ?? [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];
    });
  }

  private applyCache(): void {
    for (const j of this.cache) {
      const b = this.bones[j.index];
      if (!b) continue;
      tmp.fromArray(j.local);
      tmp.decompose(b.position, b.quaternion, b.scale);
    }
    this.applied = this.cache.length > 0;
  }

  private frame(animating: boolean): boolean {
    this.overlay?.beforeRender();
    const m = this.motion;
    if (!this.model || !m.available || !m.preview || this.springSet.size === 0 || this.broken === m.stateRev) return animating;
    const idx = this.player.active ? this.player.index : -1;
    if (idx !== this.lastClip) {
      if (this.lastClip !== -2) { this.cache = []; this.restoreRest(); void this.deps.engine.call('spring.reset', {}).catch(() => undefined); }
      this.lastClip = idx;
    }
    const now = performance.now();
    const sig = this.signature();
    if (sig !== this.sig) { this.sig = sig; this.settleUntil = now + SETTLE_MS; }
    if (this.cache.length) this.applyCache();
    const live = now < this.settleUntil;
    if (live && !this.flight) void this.step(now, idx);
    return animating || live || this.flight;
  }

  private async step(now: number, idx: number): Promise<void> {
    this.flight = true;
    const rev = this.motion.stateRev;
    const dt = Math.min(MAX_DT, Math.max(MIN_DT, this.lastStep ? (now - this.lastStep) / 1000 : 1 / 60));
    this.lastStep = now;
    const args: Record<string, unknown> = { dt };
    if (this.mode() === 'pose') args.locals = this.locals();
    else if (idx >= 0) { args.clip = idx; args.time = this.player.state.time; }
    try {
      const raw = await this.deps.engine.call<unknown>('spring.step', args);
      if (rev !== this.motion.stateRev || !this.model) { this.flight = false; return; }
      this.cache = readStep(raw, this.names).filter((j) => this.springSet.has(j.index));
      this.steps++;
      this.applyCache();
      const pos = this.player.follow?.update();
      if (pos && this.player.active) this.viewport.setLive(pos);
    } catch (err) {
      this.broken = rev;
      this.deps.toast(err instanceof Error ? err.message : String(err), 'error');
    }
    this.flight = false;
    this.viewport.redraw();
  }

  get active(): boolean { return this.applied; }

  worldOf(name: string): THREE.Vector3 | null {
    const b = this.byName.get(name);
    if (!b || !this.model) return null;
    this.model.updateMatrixWorld(true);
    return new THREE.Vector3().setFromMatrixPosition(b.matrixWorld);
  }
}
