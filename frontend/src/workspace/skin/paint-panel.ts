import { el, patchList, q, setClass, setDisabled, setHidden, setStyleVar, setText, setValue } from '../../ui/dom';
import { icon } from '../../ui/icons';
import { onLanguage, t } from '../../ui/i18n';
import type { JointInfo } from '../types';
import type { SkinController } from './controller';
import { applyLabels, opt, row } from './labels';
import { jointColor } from './surface';
import { WeightTools } from './weight-tools';
import { WeightFiles } from './weight-files';
import { LayersPanel } from './layers-panel';
import { BRUSH_MODES, FALLOFFS, NORMALIZES, type BrushMode, type FalloffShape, type NormalizeMode } from './types';

const MODE_LABEL: Record<BrushMode, string> = { replace: 'Replace', add: 'Add', subtract: 'Subtract', scale: 'Scale', smooth: 'Smooth', sharpen: 'Sharpen' };
const FALL_LABEL: Record<FalloffShape, string> = { smooth: 'Smooth', linear: 'Linear', constant: 'Constant' };
const NORM_LABEL: Record<NormalizeMode, string> = { interactive: 'Interactive', post: 'Post', off: 'Off' };

const range = (id: string, min: number, max: number, step: number): string => `<input type="range" class="frg-ws-range" data-rng="${id}" min="${min}" max="${max}" step="${step}"><span class="frg-ws-item-meta frg-ws-out" data-out="${id}"></span>`;
const rrow = (label: string, id: string, min: number, max: number, step: number): string => `<label class="frg-ws-kv frg-ws-rng"><span class="frg-ws-k" data-t="${label}"></span>${range(id, min, max, step)}</label>`;
const num = (id: string, min: number, max: number, step: number): string => `<input type="number" class="cv-input frg-ws-num" data-pnum="${id}" min="${min}" max="${max}" step="${step}">`;

const TOOLS = [
  { id: 'flood', label: 'Flood' },
  { id: 'smooth', label: 'Smooth joint' },
  { id: 'smoothAll', label: 'Smooth all' },
  { id: 'mirrorLR', label: 'Mirror L to R' },
  { id: 'mirrorRL', label: 'Mirror R to L' },
  { id: 'prune', label: 'Prune' },
  { id: 'limit', label: 'Limit' },
  { id: 'normalize', label: 'Normalise' },
  { id: 'reset', label: 'Reset joint' },
] as const;

interface JointRow { joint: JointInfo; depth: number }

export class PaintPanel {
  private readonly active: HTMLElement;
  private readonly filter: HTMLInputElement;
  private readonly list: HTMLElement;
  private readonly modeSel: HTMLSelectElement;
  private readonly fallSel: HTMLSelectElement;
  private readonly normSel: HTMLSelectElement;
  private readonly mirror: HTMLButtonElement;
  private readonly ranges = new Map<string, HTMLInputElement>();
  private readonly outs = new Map<string, HTMLElement>();
  private readonly nums = new Map<string, HTMLInputElement>();
  private readonly views = new Map<string, HTMLButtonElement>();
  private readonly tools = new Map<string, HTMLButtonElement>();
  private rows: JointRow[] = [];
  private rowsKey = '';
  private lastJoint: number | null = null;

  constructor(root: HTMLElement, private readonly ctl: SkinController) {
    root.insertAdjacentHTML('beforeend',
      '<div class="frg-ws-block frg-ws-activebox"><div class="frg-ws-kv"><span class="frg-ws-k" data-t="Active joint"></span><span class="frg-ws-v frg-ws-mono" data-active></span></div></div>' +
      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="Influences"></span></div>' +
      `<div class="frg-ws-filter">${icon('search', 14)}<input type="text" class="frg-ws-filter-input" spellcheck="false" autocomplete="off" data-ph="Filter joints"></div>` +
      '<div class="frg-ws-list frg-ws-infl" role="listbox"></div>' +
      '<div data-host="layers"></div>' +
      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="Brush"></span></div>' +
      '<div class="frg-ws-block frg-ws-brushset">' +
      row('Mode', `<select class="cv-input" data-sel="mode" aria-label="Mode">${BRUSH_MODES.map((m) => opt(m, MODE_LABEL[m])).join('')}</select>`) +
      rrow('Value', 'value', 0, 1, 0.01) +
      rrow('Radius', 'radius', 4, 400, 1) +
      rrow('Strength', 'strength', 0.01, 1, 0.01) +
      row('Falloff', `<select class="cv-input" data-sel="falloff" aria-label="Falloff">${FALLOFFS.map((m) => opt(m, FALL_LABEL[m])).join('')}</select>`) +
      row('Normalise', `<select class="cv-input" data-sel="normalize" aria-label="Normalise">${NORMALIZES.map((m) => opt(m, NORM_LABEL[m])).join('')}</select>`) +
      '<div class="frg-ws-kv"><span class="frg-ws-k" data-t="Mirror"></span><button type="button" class="frg-ws-mini" data-pmirror aria-pressed="false"><span data-mirror-l></span></button></div>' +
      '</div>' +
      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="Display"></span></div>' +
      '<div class="frg-ws-seg"><button type="button" class="frg-ws-segbtn" data-view="joint" data-t="Active joint"></button><button type="button" class="frg-ws-segbtn" data-view="dominant" data-t="All influences"></button></div>' +
      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="Tools"></span></div>' +
      `<div class="frg-ws-actions frg-ws-tools2">${TOOLS.map((x) => `<button type="button" class="frg-ws-mini" data-ptool="${x.id}" data-t="${x.label}"></button>`).join('')}</div>` +
      '<div class="frg-ws-block frg-ws-toolset">' +
      row('Smooth passes', num('smoothIterations', 1, 50, 1)) +
      row('Smooth strength', num('smoothStrength', 0, 1, 0.05)) +
      row('Prune below', num('pruneThreshold', 0, 0.2, 0.005)) +
      row('Limit to', num('limitMax', 1, 8, 1)) +
      '</div>');
    this.active = q(root, '[data-active]');
    this.filter = q(root, '.frg-ws-filter-input');
    this.list = q(root, '.frg-ws-infl');
    this.modeSel = q(root, '[data-sel="mode"]');
    this.fallSel = q(root, '[data-sel="falloff"]');
    this.normSel = q(root, '[data-sel="normalize"]');
    this.mirror = q(root, '[data-pmirror]');
    root.querySelectorAll<HTMLInputElement>('[data-rng]').forEach((n) => this.ranges.set(n.dataset.rng ?? '', n));
    root.querySelectorAll<HTMLElement>('[data-out]').forEach((n) => this.outs.set(n.dataset.out ?? '', n));
    root.querySelectorAll<HTMLInputElement>('[data-pnum]').forEach((n) => this.nums.set(n.dataset.pnum ?? '', n));
    root.querySelectorAll<HTMLButtonElement>('[data-view]').forEach((n) => this.views.set(n.dataset.view ?? '', n));
    root.querySelectorAll<HTMLButtonElement>('[data-ptool]').forEach((n) => this.tools.set(n.dataset.ptool ?? '', n));

    new LayersPanel(q(root, '[data-host="layers"]'), ctl);
    new WeightTools(root, ctl);
    new WeightFiles(root, ctl);

    this.filter.addEventListener('input', () => { ctl.filter = this.filter.value.trim().toLowerCase(); this.paint(); });
    this.list.addEventListener('click', (e) => this.onList(e));
    this.modeSel.addEventListener('change', () => ctl.setBrush({ mode: this.modeSel.value as BrushMode }));
    this.fallSel.addEventListener('change', () => ctl.setBrush({ falloff: this.fallSel.value as FalloffShape }));
    this.normSel.addEventListener('change', () => ctl.setBrush({ normalize: this.normSel.value as NormalizeMode }));
    this.mirror.addEventListener('click', () => ctl.setBrush({ mirror: !ctl.brush.mirror }));
    for (const [id, r] of this.ranges) r.addEventListener('input', () => ctl.setBrush({ [id]: Number(r.value) }));
    for (const [id, n] of this.nums) {
      n.addEventListener('change', () => {
        const v = Number(n.value);
        if (!Number.isFinite(v)) { this.paint(); return; }
        const lo = Number(n.min);
        const hi = Number(n.max);
        const whole = id === 'smoothIterations' || id === 'limitMax';
        ctl.setTools({ [id]: Math.min(hi, Math.max(lo, whole ? Math.round(v) : v)) });
      });
    }
    for (const [id, b] of this.views) b.addEventListener('click', () => ctl.setDisplay(id === 'dominant' ? 'dominant' : 'joint'));
    for (const [id, b] of this.tools) b.addEventListener('click', () => { void this.runTool(id); });

    ctl.onChange(() => this.paint());
    ctl.rig.onChange(() => this.paint());
    onLanguage(() => { this.labels(root); this.paint(); });
    this.labels(root);
    this.paint();
  }

  private labels(root: HTMLElement): void {
    applyLabels(root);
    this.filter.placeholder = t(this.filter.dataset.ph ?? '');
  }

  private runTool(id: string): Promise<void> {
    const c = this.ctl;
    switch (id) {
      case 'flood': return c.flood();
      case 'smooth': return c.smooth(false);
      case 'smoothAll': return c.smooth(true);
      case 'mirrorLR': return c.mirror('left');
      case 'mirrorRL': return c.mirror('right');
      case 'prune': return c.prune();
      case 'limit': return c.limit();
      case 'normalize': return c.normalize();
      default: return c.resetJoint();
    }
  }

  private onList(e: MouseEvent): void {
    const node = (e.target as HTMLElement).closest<HTMLElement>('.frg-ws-infl-row');
    if (!node?.dataset.key) return;
    const index = Number(node.dataset.key);
    if ((e.target as HTMLElement).closest('.frg-ws-lock')) { void this.ctl.setLock(index, !this.ctl.isLocked(index)); return; }
    this.ctl.setJoint(index);
  }

  private buildRows(): void {
    const joints = this.ctl.joints;
    const key = joints.map((j) => `${j.index}:${j.parent ?? -1}:${j.name}`).join('|');
    if (key === this.rowsKey) return;
    this.rowsKey = key;
    const depth = new Map<number, number>();
    const by = new Map(joints.map((j) => [j.index, j]));
    const depthOf = (j: JointInfo): number => {
      const known = depth.get(j.index);
      if (known !== undefined) return known;
      const p = j.parent === null ? undefined : by.get(j.parent);
      const d = p ? depthOf(p) + 1 : 0;
      depth.set(j.index, d);
      return d;
    };
    this.rows = joints.map((j) => ({ joint: j, depth: depthOf(j) }));
  }

  paint(): void {
    const c = this.ctl;
    if (!c.painting) return;
    this.buildRows();
    const q0 = c.filter;
    const shown = q0 ? this.rows.filter((r) => r.joint.name.toLowerCase().includes(q0)) : this.rows;
    patchList(this.list, shown, {
      key: (r) => String(r.joint.index),
      create: () => el(`<div class="frg-ws-item frg-ws-infl-row" role="option"><span class="frg-ws-swatch"></span><span class="frg-ws-item-main"></span><span class="frg-ws-dot"></span><button type="button" class="frg-ws-lock" tabindex="-1" aria-pressed="false">${icon('unlock', 12)}${icon('lock', 12)}</button></div>`),
      update: (node, r) => {
        const i = r.joint.index;
        setStyleVar(node, '--depth', String(q0 ? 0 : r.depth));
        setText(q(node, '.frg-ws-item-main'), r.joint.name);
        const sw = q(node, '.frg-ws-swatch');
        if (sw.dataset.j !== String(i)) { sw.dataset.j = String(i); sw.style.background = `#${jointColor(i).getHexString()}`; }
        const has = c.present.has(i);
        const locked = c.isLocked(i);
        setClass(node, 'is-selected', i === c.joint);
        setClass(node, 'is-locked', locked);
        setClass(q(node, '.frg-ws-dot'), 'is-on', has);
        node.setAttribute('aria-selected', i === c.joint ? 'true' : 'false');
        q(node, '.frg-ws-lock').setAttribute('aria-pressed', locked ? 'true' : 'false');
      },
    });
    if (c.joint !== this.lastJoint) {
      this.lastJoint = c.joint;
      if (c.joint !== null) this.list.querySelector<HTMLElement>(`[data-key="${c.joint}"]`)?.scrollIntoView({ block: 'nearest' });
    }
    setText(this.active, c.joint === null ? '-' : c.jointName(c.joint));
    const b = c.brush;
    setValue(this.modeSel, b.mode);
    for (const o of Array.from(this.modeSel.options)) { const off = c.channel !== 'weights' && (o.value === 'smooth' || o.value === 'sharpen'); if (o.disabled !== off) o.disabled = off; }
    setValue(this.fallSel, b.falloff);
    setValue(this.normSel, b.normalize);
    setText(q(this.mirror, '[data-mirror-l]'), b.mirror ? t('On') : t('Off'));
    setClass(this.mirror, 'is-on', b.mirror);
    this.mirror.setAttribute('aria-pressed', b.mirror ? 'true' : 'false');
    const vals: Record<string, [number, string]> = { value: [b.value, b.value.toFixed(2)], radius: [b.radius, `${b.radius} px`], strength: [b.strength, b.strength.toFixed(2)] };
    for (const [id, r] of this.ranges) { const v = vals[id]; if (v) { setValue(r, String(v[0])); setText(this.outs.get(id) ?? null, v[1]); } }
    for (const [id, n] of this.nums) setValue(n, String((c.tools as unknown as Record<string, number>)[id]));
    for (const [id, vb] of this.views) { const on = (id === 'dominant') === (c.display === 'dominant'); setClass(vb, 'is-on', on); vb.setAttribute('aria-pressed', on ? 'true' : 'false'); }
    const idle = !c.bound || c.busy;
    const noJoint = c.joint === null;
    for (const [id, tb] of this.tools) setDisabled(tb, idle || ((id === 'flood' || id === 'smooth' || id === 'reset') && noJoint));
    setHidden(this.list, false);
  }
}
