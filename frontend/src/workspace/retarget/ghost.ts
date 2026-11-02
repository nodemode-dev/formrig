import * as THREE from 'three';
import type { ShellDeps } from '../../shell/deps';
import type { PoseHost } from '../controls/overlay';
import type { Player } from '../pose/player';
import type { RetargetController } from './controller';

const STEP = 1e-3;

interface SourceReply { duration?: number; joints?: Array<{ name?: string; parent?: number | null; position?: number[] }> }
interface PoseReply { joints?: Array<{ name?: string; position?: number[] }> }

const HIPS = /(^|[^a-z])(hips?|pelvis)$/i;

function rootOf(names: string[], parents: Array<number | null | undefined>): number {
  const hips = names.findIndex((n) => HIPS.test(n));
  return hips >= 0 ? hips : Math.max(0, parents.findIndex((p) => typeof p !== 'number'));
}

export class GhostOverlay {
  private readonly line: THREE.LineSegments;
  private readonly probe: HTMLElement;
  private busy = false;
  private last = Number.NaN;
  private lastSource = '';
  private duration = 0;
  private dirty = true;

  constructor(private readonly host: PoseHost, private readonly deps: ShellDeps, private readonly player: Player, private readonly ctl: RetargetController) {
    this.line = new THREE.LineSegments(new THREE.BufferGeometry(), new THREE.LineBasicMaterial({ transparent: true, opacity: 0.75, depthTest: false }));
    this.line.frustumCulled = false;
    this.line.renderOrder = 9;
    this.line.visible = false;
    this.line.name = 'frg-retarget-ghost';
    host.scene.add(this.line);
    this.probe = document.createElement('span');
    this.probe.hidden = true;
    host.view.appendChild(this.probe);
    new MutationObserver(() => { this.dirty = true; host.request(); }).observe(document.documentElement, { attributes: true, attributeFilter: ['class', 'style', 'data-theme'] });
    ctl.onChange(() => { if (!ctl.ghostOn) this.hide(); else host.request(); });
  }

  private paintColor(): void {
    this.dirty = false;
    this.probe.style.color = '';
    this.probe.style.color = 'var(--warn)';
    const raw = getComputedStyle(this.probe).color;
    const parts = raw.replace(/^(rgba?|color)\(/, '').replace(/\)$/, '').replace('srgb', '').split(/[\s,/]+/).filter(Boolean).map(Number);
    if (parts.length >= 3 && parts.slice(0, 3).every((n) => Number.isFinite(n))) {
      const scale = raw.startsWith('color(') ? 1 : 255;
      (this.line.material as THREE.LineBasicMaterial).color.setRGB((parts[0] ?? 0) / scale, (parts[1] ?? 0) / scale, (parts[2] ?? 0) / scale, THREE.SRGBColorSpace);
    }
  }

  onModel(): void {
    this.last = Number.NaN;
    this.line.visible = false;
  }

  private hide(): void {
    if (this.line.visible) { this.line.visible = false; this.host.request(); }
    this.last = Number.NaN;
  }

  onFrame(): void {
    const source = this.ctl.ghostSource;
    if (!this.ctl.ghostOn || !source || !this.player.active) { this.hide(); return; }
    if (this.dirty) this.paintColor();
    const own = this.player.duration;
    const fraction = own > 0 ? this.player.state.time / own : 0;
    const time = Math.round(fraction * this.duration / STEP) * STEP;
    const clip = this.player.index;
    const at = Math.round(this.player.state.time / STEP) * STEP;
    const key = `${JSON.stringify(source)}|${clip}|${at}`;
    if (this.busy || (time === this.last && key === this.lastSource)) return;
    this.busy = true;
    this.last = time;
    this.lastSource = key;
    const mine = clip >= 0 ? this.deps.engine.call<PoseReply>('anim.pose', { clip, time: at }).catch(() => null) : Promise.resolve(null);
    void Promise.all([this.deps.engine.call<SourceReply>('anim.retarget.source_pose', { source, time }), mine]).then(([r, p]) => this.apply(r, p), () => { this.hide(); }).finally(() => {
      this.busy = false;
      if (this.ctl.ghostOn) this.host.request();
    });
  }

  private apply(reply: SourceReply, own: PoseReply | null): void {
    const joints = reply.joints ?? [];
    const k = this.ctl.ghostScale;
    const mine = own?.joints ?? [];
    const sr = rootOf(joints.map((j) => j.name ?? ''), joints.map((j) => j.parent));
    const tr = rootOf(mine.map((j) => j.name ?? ''), mine.map(() => null));
    const sp = joints[sr]?.position;
    const tp = mine[tr]?.position;
    const shift = sp && tp ? [(tp[0] ?? 0) - (sp[0] ?? 0) * k, (tp[1] ?? 0) - (sp[1] ?? 0) * k, (tp[2] ?? 0) - (sp[2] ?? 0) * k] : [0, 0, 0];
    this.duration = typeof reply.duration === 'number' ? reply.duration : 0;
    let segments = 0;
    for (const j of joints) if (typeof j.parent === 'number' && joints[j.parent]) segments++;
    let attr = this.line.geometry.getAttribute('position') as THREE.BufferAttribute | undefined;
    if (!attr || attr.count !== segments * 2) {
      this.line.geometry.dispose();
      attr = new THREE.BufferAttribute(new Float32Array(segments * 6), 3);
      this.line.geometry = new THREE.BufferGeometry().setAttribute('position', attr);
    }
    let o = 0;
    for (const j of joints) {
      const parent = typeof j.parent === 'number' ? joints[j.parent] : undefined;
      const a = parent?.position;
      const b = j.position;
      if (!parent || !a || !b) continue;
      attr.setXYZ(o++, (a[0] ?? 0) * k + (shift[0] ?? 0), (a[1] ?? 0) * k + (shift[1] ?? 0), (a[2] ?? 0) * k + (shift[2] ?? 0));
      attr.setXYZ(o++, (b[0] ?? 0) * k + (shift[0] ?? 0), (b[1] ?? 0) * k + (shift[1] ?? 0), (b[2] ?? 0) * k + (shift[2] ?? 0));
    }
    attr.needsUpdate = true;
    this.line.visible = this.ctl.ghostOn;
  }
}
