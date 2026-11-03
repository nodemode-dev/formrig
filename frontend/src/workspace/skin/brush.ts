import * as THREE from 'three';
import { anyDialogOpen } from '../../ui/dialogs';
import { q, setHidden, setStyleVar, setText } from '../../ui/dom';
import { t, tn } from '../../ui/i18n';
import type { SkinController } from './controller';
import type { Stroke } from './surface';
import type { BrushMode, Hit, PaintHost } from './types';

const MIN_RADIUS = 4;
const MAX_RADIUS = 400;

export class BrushTool {
  private active = false;
  private readonly ring: HTMLElement;
  private readonly twin: HTMLElement;
  private readonly hud: HTMLElement;
  private readonly raycaster = new THREE.Raycaster();
  private stroke: Stroke | null = null;
  private mode: BrushMode = 'replace';
  private removing = false;
  private pointer = -1;
  private last: { x: number; y: number } | null = null;
  private at: { x: number; y: number } | null = null;
  private pending: PointerEvent | null = null;
  private raf = 0;
  private infoTimer = 0;
  private infoTicket = 0;

  constructor(private readonly host: PaintHost, private readonly ctl: SkinController) {
    host.view.insertAdjacentHTML('beforeend', '<div class="frg-ws-brush" hidden></div><div class="frg-ws-brush is-twin" hidden></div><div class="frg-ws-hud" hidden></div>');
    const rings = host.view.querySelectorAll<HTMLElement>('.frg-ws-brush');
    this.ring = rings[0] as HTMLElement;
    this.twin = rings[1] as HTMLElement;
    this.hud = q(host.view, '.frg-ws-hud');
    const c = host.canvas;
    c.addEventListener('pointerdown', (e) => this.onDown(e), true);
    c.addEventListener('pointermove', (e) => this.onMove(e));
    c.addEventListener('pointerup', (e) => this.onUp(e));
    c.addEventListener('pointercancel', (e) => this.onUp(e));
    c.addEventListener('pointerleave', () => { if (!this.stroke) this.hideRings(); });
    document.addEventListener('keydown', (e) => this.onKey(e));
    ctl.onChange(() => this.syncSize());
  }

  setActive(on: boolean): void {
    this.active = on;
    if (!on) { this.stroke = null; this.hideRings(); setHidden(this.hud, true); }
    else this.syncSize();
  }

  private hideRings(): void {
    setHidden(this.ring, true);
    setHidden(this.twin, true);
    setHidden(this.hud, true);
    this.at = null;
  }

  private syncSize(): void {
    if (!this.active) return;
    const d = `${this.ctl.brush.radius * 2}px`;
    setStyleVar(this.ring, '--d', d);
    setStyleVar(this.twin, '--d', d);
    if (this.at) this.place(this.ring, this.at.x, this.at.y);
  }

  private place(node: HTMLElement, x: number, y: number): void {
    const r = this.ctl.brush.radius;
    node.style.transform = `translate(${Math.round(x - r)}px, ${Math.round(y - r)}px)`;
  }

  private resolve(e: { shiftKey: boolean; ctrlKey: boolean; metaKey: boolean }): BrushMode {
    const base = this.ctl.brush.mode;
    if (e.ctrlKey || e.metaKey) return 'smooth';
    if (e.shiftKey) return base === 'add' ? 'subtract' : base === 'subtract' ? 'add' : base;
    return base;
  }

  private onDown(e: PointerEvent): void {
    if (!this.active || e.button !== 0 || e.altKey || this.host.canvas.dataset.tool !== 'select') return;
    const joint = this.ctl.joint;
    if (joint === null) return;
    e.stopImmediatePropagation();
    e.preventDefault();
    if (this.ctl.ops.picking) {
      const rect = this.host.canvas.getBoundingClientRect();
      const at = this.ctl.screenPoint(e.clientX - rect.left, e.clientY - rect.top);
      if (at) this.ctl.ops.pick(at);
      return;
    }
    const selecting = this.ctl.ops.selecting;
    this.removing = selecting && (this.ctl.ops.selectMode === 'remove' || e.shiftKey);
    if (!selecting && this.ctl.channel === 'weights' && this.ctl.isLocked(joint)) { this.ctl.notify(`${this.ctl.jointName(joint)}: ${t('Joint is locked')}`); return; }
    this.host.canvas.setPointerCapture(e.pointerId);
    this.pointer = e.pointerId;
    this.stroke = new Map();
    this.mode = this.resolve(e);
    this.last = null;
    this.queue(e);
  }

  private onMove(e: PointerEvent): void {
    if (!this.active || this.host.canvas.dataset.tool !== 'select') return;
    if (!this.stroke && e.buttons !== 0) return;
    this.queue(e);
  }

  private onUp(e: PointerEvent): void {
    const stroke = this.stroke;
    if (!stroke || e.pointerId !== this.pointer) return;
    this.stroke = null;
    this.last = null;
    if (this.host.canvas.hasPointerCapture(e.pointerId)) this.host.canvas.releasePointerCapture(e.pointerId);
    if (this.ctl.ops.selecting) this.ctl.ops.commit(stroke, this.removing);
    else void this.ctl.commitStroke(stroke, this.mode);
  }

  private onKey(e: KeyboardEvent): void {
    if (!this.active || e.defaultPrevented || anyDialogOpen() || e.ctrlKey || e.metaKey || e.altKey) return;
    const tag = (e.target as HTMLElement | null)?.tagName;
    if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') return;
    if (e.key !== '[' && e.key !== ']') return;
    e.preventDefault();
    const r = this.ctl.brush.radius;
    const next = e.key === '[' ? Math.max(MIN_RADIUS, Math.round(r * 0.88)) : Math.min(MAX_RADIUS, Math.round(r * 1.14) + 1);
    this.ctl.setBrush({ radius: next });
  }

  private queue(e: PointerEvent): void {
    this.pending = e;
    if (this.raf) return;
    this.raf = requestAnimationFrame(() => { this.raf = 0; this.sample(); });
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

  private sample(): void {
    const e = this.pending;
    this.pending = null;
    if (!e || !this.active) return;
    const rect = this.host.canvas.getBoundingClientRect();
    const x = e.clientX - rect.left;
    const y = e.clientY - rect.top;
    this.at = { x, y };
    this.place(this.ring, x, y);
    setHidden(this.ring, false);
    if (this.stroke) this.stamp(x, y);
    else this.hover(x, y);
  }

  private stamp(x: number, y: number): void {
    const stroke = this.stroke;
    if (!stroke) return;
    const b = this.ctl.brush;
    const from = this.last;
    const steps = from ? Math.max(1, Math.min(10, Math.ceil(Math.hypot(x - from.x, y - from.y) / (b.radius * 0.35)))) : 1;
    for (let k = 1; k <= steps; k++) {
      const px = from ? from.x + ((x - from.x) * k) / steps : x;
      const py = from ? from.y + ((y - from.y) * k) / steps : y;
      const hit = this.ctl.surface.raycast(this.ray(px, py));
      if (hit) this.ctl.surface.collect(stroke, hit, b.radius * this.unit(hit.t), b.falloff, b.strength);
    }
    this.last = { x, y };
    if (this.ctl.ops.selecting) this.ctl.ops.live(stroke, this.removing);
    else if (this.ctl.channel !== 'mask') this.ctl.surface.preview(stroke, this.mode, b.value);
    this.mirrorRing(this.ctl.surface.raycast(this.ray(x, y)), x, y);
  }

  private mirrorRing(hit: Hit | null, x: number, y: number): void {
    if (!this.ctl.brush.mirror || !hit) { setHidden(this.twin, true); return; }
    const p = hit.point.clone();
    p.x = -p.x;
    p.project(this.host.camera);
    const w = this.host.view.clientWidth;
    const h = this.host.view.clientHeight;
    this.place(this.twin, ((p.x + 1) / 2) * w, ((1 - p.y) / 2) * h);
    setHidden(this.twin, Math.abs(x - ((p.x + 1) / 2) * w) < 2 && Math.abs(y - ((1 - p.y) / 2) * h) < 2);
  }

  private hover(x: number, y: number): void {
    const hit = this.ctl.surface.raycast(this.ray(x, y));
    this.mirrorRing(hit, x, y);
    if (!hit) { setHidden(this.hud, true); return; }
    const w = this.ctl.channel === 'mask' ? null : this.ctl.surface.valueAt(hit.mesh, hit.vertex);
    const name = this.ctl.channel === 'weights' ? this.ctl.jointName(this.ctl.joint) : this.ctl.paintLabel();
    this.showHud(`${name} · ${w === null ? '-' : w.toFixed(3)}`);
    window.clearTimeout(this.infoTimer);
    const mine = ++this.infoTicket;
    this.infoTimer = window.setTimeout(() => {
      void this.ctl.weightsAt(hit.mesh, hit.vertex).then((list) => {
        if (mine !== this.infoTicket || this.stroke) return;
        const sum = list.reduce((a, i) => a + i.weight, 0);
        this.showHud(`${name} · ${w === null ? '-' : w.toFixed(3)} · ${tn(list.length, '{n} influence', '{n} influences')} ·${t('sum')} ${sum.toFixed(3)}`);
      }).catch(() => undefined);
    }, 160);
  }

  private showHud(text: string): void {
    setText(this.hud, text);
    setHidden(this.hud, false);
  }
}
