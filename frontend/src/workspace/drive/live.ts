import type * as THREE from 'three';
import type { ShellDeps } from '../../shell/deps';
import type { Player } from '../pose/player';
import type { JointInfo } from '../types';
import type { Viewport } from '../viewport';
import { applyPose, PoseTargets, type PoseResult } from './apply-pose';
import type { DriveController } from './controller';

const MORPH_TRACK = '.morphTargetInfluences';

interface Cached { clip: number; result: PoseResult }

export class DriveLive {
  private model: THREE.Object3D | null = null;
  private targets: PoseTargets | null = null;
  private targetsRev = -1;
  private cache: Cached | null = null;
  private key = '';
  private flight = false;
  private lastClip = -2;
  private broken = -1;
  private tracked = new Map<number, Set<number>>();
  private joints: JointInfo[] = [];

  constructor(private readonly deps: ShellDeps, private readonly drive: DriveController, private readonly player: Player, private readonly viewport: Viewport) {
    const prevModel = viewport.onModel;
    viewport.onModel = (root, clips, joints) => { prevModel?.(root, clips, joints); this.attach(root, joints); };
    const prevFrame = viewport.onFrame;
    viewport.onFrame = () => this.frame(prevFrame?.() ?? false);
    drive.previewHook = () => { this.applyPreview(); this.viewport.redraw(); };
    drive.onChange(() => this.onDrive());
  }

  private attach(root: THREE.Object3D | null, joints: JointInfo[]): void {
    this.model = root;
    this.joints = joints;
    this.targets = null;
    this.targetsRev = -1;
    this.cache = null;
    this.key = '';
    this.tracked = new Map();
    this.flight = false;
  }

  private ensure(): PoseTargets | null {
    if (!this.model) return null;
    if (!this.targets || this.targetsRev !== this.drive.rev) {
      this.targets = new PoseTargets(this.model, this.joints, this.drive.summary?.meshes ?? []);
      this.targetsRev = this.drive.rev;
    }
    return this.targets;
  }

  private onDrive(): void {
    this.viewport.redraw();
  }

  private meshIndex(m: number | string): number {
    if (typeof m === 'number') return m;
    return this.drive.summary?.meshes.findIndex((x) => x.name === m) ?? -1;
  }

  private trackedJoints(index: number): Set<number> {
    const have = this.tracked.get(index);
    if (have) return have;
    const names = new Set<string>();
    for (const tr of this.player.clips[index]?.tracks ?? []) names.add(tr.name.slice(0, tr.name.lastIndexOf('.')));
    const set = new Set<number>();
    this.joints.forEach((j, i) => { if (names.has(j.name) || names.has(encodeURIComponent(j.name))) set.add(i); });
    this.tracked.set(index, set);
    return set;
  }

  applyPreview(): void {
    const t = this.ensure();
    if (!t || this.player.state.playing) return;
    for (const c of this.drive.correctives) {
      const v = this.drive.preview.get(c.name);
      if (v === undefined) continue;
      for (const g of this.drive.corrTargets.get(c.name) ?? []) {
        const mesh = this.meshIndex(g.mesh);
        t.setWeight(mesh, t.morphIndex(mesh, g.morph), v);
      }
    }
  }

  private frame(animating: boolean): boolean {
    const now = this.player.active ? this.player.index : -1;
    if (now !== this.lastClip) { this.lastClip = now; this.drive.emit(); }
    const t = this.ensure();
    if (!t || !this.drive.live || this.broken === this.drive.rev) return animating;
    const idx = this.player.active ? this.player.index : -1;
    const clip = idx >= 0 ? this.player.clips[idx] : undefined;
    if (clip && clip.tracks.some((tr) => tr.name.includes(MORPH_TRACK))) return animating;
    if (this.cache && this.cache.clip === idx) {
      applyPose(t, this.cache.result, idx >= 0 ? this.trackedJoints(idx) : undefined);
      this.applyPreview();
    }
    const key = `${this.drive.rev}|${this.drive.stateRev}|${idx}|${idx >= 0 ? this.player.state.time.toFixed(4) : ''}`;
    if (key !== this.key && !this.flight) void this.solve(idx, key);
    return animating || this.flight;
  }

  private async solve(idx: number, key: string): Promise<void> {
    this.flight = true;
    const rev = this.drive.rev;
    const time = this.player.state.time;
    try {
      const result = await this.deps.engine.call<PoseResult>('pose.solve', idx >= 0 ? { clip: idx, time } : {});
      if (rev !== this.drive.rev || !this.model) { this.flight = false; return; }
      this.cache = { clip: idx, result };
      this.key = key;
      const t = this.ensure();
      if (t) { applyPose(t, result, idx >= 0 ? this.trackedJoints(idx) : undefined); this.applyPreview(); }
      const pos = this.player.follow?.update();
      if (pos && this.player.active) this.viewport.setLive(pos);
    } catch (err) {
      this.broken = rev;
      this.deps.toast(err instanceof Error ? err.message : String(err), 'error');
    }
    this.flight = false;
    this.viewport.redraw();
  }
}
