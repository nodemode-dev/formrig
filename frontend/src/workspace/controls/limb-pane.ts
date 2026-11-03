import { el, patchList, q, setClass, setDisabled, setText, setTitle, setValue } from '../../ui/dom';
import { onLanguage, t, tn } from '../../ui/i18n';
import { applyLabels, opt, row } from '../skin/labels';
import type { ControlsController } from './controller';
import { DEFAULT_LIMB, type EyeRecord, type LimbRecord, type LimbSettings, type PistonRecord } from './types';

const SOLVER_LABEL: Record<string, string> = { two_bone: 'Two bone', leg3: 'Three bone leg', spline: 'Spline', fk: 'FK only' };
const FIT_LABEL: Record<string, string> = { fixed: 'Fixed length', stretch: 'Stretch', blend: 'Blend' };
const CURVE_LABEL: Record<string, string> = { bezier: 'Bezier', catmull_rom: 'Catmull-Rom', bspline: 'B-spline' };
const EASE_LABEL: Record<string, string> = { linear: 'Linear', ease_in: 'Ease in', ease_out: 'Ease out', ease_in_out: 'Ease in and out' };
const MODE_LABEL: Record<string, string> = { fixed: 'Sliding rod', stretch: 'Stretch' };
const DRAG_LABEL: Record<string, string> = { off: 'Off', fabrik: 'FABRIK' };
const UP_LABEL: Record<string, string> = { none: 'None', scene_up: 'Scene up', vector: 'Vector', object: 'Object', object_rotation: 'Object rotation' };
const AXIS_LABEL: Record<string, string> = { x: 'X', y: 'Y', z: 'Z', '-x': '-X', '-y': '-Y', '-z': '-Z' };

const rng = (id: string, min: number, max: number, step: number): string => `<input type="range" class="frg-ws-range" data-f="${id}" min="${min}" max="${max}" step="${step}"><span class="frg-ws-item-meta frg-ws-out" data-out="${id}"></span>`;
const rrow = (label: string, id: string, min: number, max: number, step: number): string => `<label class="frg-ws-kv frg-ws-rng"><span class="frg-ws-k" data-t="${label}"></span>${rng(id, min, max, step)}</label>`;
const nrow = (label: string, id: string, min: number, max: number, step: number): string => row(label, `<input type="number" class="cv-input frg-ws-num" data-f="${id}" min="${min}" max="${max}" step="${step}">`);
const srow = (label: string, id: string, options: string): string => row(label, `<select class="cv-input frg-ws-sel" data-native data-f="${id}" aria-label="${label}">${options}</select>`);
const trow = (label: string, id: string): string => `<div class="frg-ws-kv"><span class="frg-ws-k" data-t="${label}"></span><button type="button" class="frg-ws-toggle" data-f="${id}" aria-pressed="false"><span></span></button></div>`;
const head = (label: string): string => `<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="${label}"></span></div>`;

export class LimbPane {
  private readonly nodes = new Map<string, HTMLInputElement | HTMLSelectElement | HTMLButtonElement>();
  private readonly outs = new Map<string, HTMLElement>();
  private readonly limbSel: HTMLSelectElement;
  private readonly legBlock: HTMLElement;
  private readonly splineBlock: HTMLElement;
  private readonly chainBlock: HTMLElement;
  private upChoices: string[] = [];
  private readonly reachBlock: HTMLElement;
  private readonly eyeBlock: HTMLElement;
  private readonly eyeNote: HTMLElement;
  private readonly fitBtn: HTMLButtonElement;
  private readonly fitNote: HTMLElement;
  private readonly pList: HTMLElement;
  private readonly pForm: HTMLElement;
  private readonly addBtn: HTMLButtonElement;
  private readonly addLabel: HTMLElement;
  private readonly delBtn: HTMLButtonElement;
  private readonly hold = new Set<string>();
  private limb = '';
  private seenSel: string | null = null;
  private limbKey = '';
  private jointKey = '';
  private fitText = '';
  private pistonSel = '';
  private formFor = '';

  constructor(root: HTMLElement, private readonly ctl: ControlsController) {
    const solver = (o: Record<string, string>): string => Object.keys(o).map((k) => opt(k, o[k] ?? k)).join('');
    root.insertAdjacentHTML('beforeend',
      head('Limb solver') +
      '<div class="frg-ws-block frg-ws-adv-limb">' +
      srow('Limb', 'limb', '') +
      srow('Solver', 'solver', solver(SOLVER_LABEL)) +
      '</div>' +
      '<div class="frg-ws-block frg-ws-adv-leg">' +
      rrow('Coupling', 'coupling_k', 0.25, 1.5, 0.01) +
      nrow('Bias upper', 'bias0', 0, 4, 0.1) +
      nrow('Bias lower', 'bias1', 0, 4, 0.1) +
      nrow('Hock min (deg)', 'hock_min', 0, 180, 1) +
      nrow('Hock max (deg)', 'hock_max', 0, 180, 1) +
      '<div class="frg-ws-actions"><button type="button" class="frg-ws-mini" data-act="fit"><span data-t="Fit coupling from clip"></span></button></div>' +
      '<div class="frg-ws-note frg-ws-adv-fitnote"></div>' +
      '</div>' +
      '<div class="frg-ws-block frg-ws-adv-reach">' +
      rrow('Soft reach', 'soft_reach', 0.5, 1, 0.01) +
      trow('Stretch', 'stretch') +
      '</div>' +
      '<div class="frg-ws-block frg-ws-adv-spline">' +
      srow('Length', 'fit', solver(FIT_LABEL)) +
      rrow('Stretch amount', 'stretch_amount', 0, 1, 0.01) +
      srow('Curve', 'curve', solver(CURVE_LABEL)) +
      trow('Even spacing', 'even_divisions') +
      nrow('Twist start (deg)', 'twist_start', -360, 360, 1) +
      nrow('Twist end (deg)', 'twist_end', -360, 360, 1) +
      srow('Twist easing', 'twist_ease', solver(EASE_LABEL)) +
      '</div>' +
      '<div class="frg-ws-block frg-ws-adv-chain">' +
      srow('Tip drag', 'drag', solver(DRAG_LABEL)) +
      nrow('Cone (deg)', 'cone', 1, 180, 1) +
      nrow('Twist limit (deg)', 'twist_limit', 0, 180, 1) +
      srow('Up direction', 'up_mode', solver(UP_LABEL)) +
      row('Up vector', '<span class="frg-ws-xyz"><input type="number" class="cv-input frg-ws-num" data-f="upx" step="0.1" aria-label="Up vector X"><input type="number" class="cv-input frg-ws-num" data-f="upy" step="0.1" aria-label="Up vector Y"><input type="number" class="cv-input frg-ws-num" data-f="upz" step="0.1" aria-label="Up vector Z"></span>') +
      srow('Up object', 'up_object', '') +
      srow('Up object end', 'up_object_end', '') +
      srow('Up axis', 'up_axis', solver(AXIS_LABEL)) +
      '</div>' +
      head('Eyes') +
      '<div class="frg-ws-block frg-ws-adv-eyes">' +
      trow('Eye aim', 'eyes_enabled') +
      rrow('Convergence', 'convergence', 0, 1, 0.01) +
      rrow('Head follow', 'head_follow', 0, 1, 0.01) +
      nrow('Target distance (m)', 'distance', 0.15, 20, 0.05) +
      nrow('Inner limit (deg)', 'inner', 0, 90, 1) +
      nrow('Outer limit (deg)', 'outer', 0, 90, 1) +
      nrow('Up limit (deg)', 'up', 0, 90, 1) +
      nrow('Down limit (deg)', 'down', 0, 90, 1) +
      '<div class="frg-ws-note frg-ws-adv-eyenote"></div>' +
      '</div>' +
      head('Pistons') +
      '<div class="frg-ws-list frg-ws-adv-plist"></div>' +
      '<div class="frg-ws-block frg-ws-adv-piston">' +
      srow('Body joint', 'p_body', '') +
      srow('Rod joint', 'p_rod', '') +
      srow('Mode', 'p_mode', solver(MODE_LABEL)) +
      nrow('Stroke min (m)', 'p_min', 0, 20, 0.01) +
      nrow('Stroke max (m)', 'p_max', 0, 20, 0.01) +
      nrow('Max aim (deg)', 'p_aim', 0, 180, 1) +
      '<div class="frg-ws-actions"><button type="button" class="frg-ws-mini is-on" data-act="padd"><span data-padd-l></span></button><button type="button" class="frg-ws-mini" data-act="pdel"><span data-t="Remove piston"></span></button></div>' +
      '</div>');
    root.querySelectorAll<HTMLElement>('[data-f]').forEach((n) => this.nodes.set(n.dataset.f ?? '', n as HTMLInputElement));
    root.querySelectorAll<HTMLElement>('[data-out]').forEach((n) => this.outs.set(n.dataset.out ?? '', n));
    this.limbSel = this.nodes.get('limb') as HTMLSelectElement;
    this.legBlock = q(root, '.frg-ws-adv-leg');
    this.splineBlock = q(root, '.frg-ws-adv-spline');
    this.chainBlock = q(root, '.frg-ws-adv-chain');
    this.reachBlock = q(root, '.frg-ws-adv-reach');
    this.eyeBlock = q(root, '.frg-ws-adv-eyes');
    this.eyeNote = q(root, '.frg-ws-adv-eyenote');
    this.fitBtn = q(root, '[data-act="fit"]');
    this.fitNote = q(root, '.frg-ws-adv-fitnote');
    this.pList = q(root, '.frg-ws-adv-plist');
    this.pForm = q(root, '.frg-ws-adv-piston');
    this.addBtn = q(root, '[data-act="padd"]');
    this.addLabel = q(root, '[data-padd-l]');
    this.delBtn = q(root, '[data-act="pdel"]');
    this.setNum('p_min', 0);
    this.setNum('p_max', 0.2);
    this.setNum('p_aim', 35);

    root.addEventListener('input', (e) => this.onInput(e));
    root.addEventListener('change', (e) => this.onChange(e));
    root.addEventListener('click', (e) => this.onClick(e));
    this.fitBtn.addEventListener('click', () => { void this.fit(); });
    this.addBtn.addEventListener('click', () => { void this.addPiston(); });
    this.delBtn.addEventListener('click', () => { if (this.pistonSel) void ctl.removePiston(this.pistonSel); });
    this.pList.addEventListener('click', (e) => {
      const r = (e.target as HTMLElement).closest<HTMLElement>('.frg-ws-item');
      if (!r?.dataset.key) return;
      this.pistonSel = r.dataset.key === this.pistonSel ? '' : r.dataset.key;
      this.formFor = '';
      ctl.select(this.pistonSel || null);
      this.paint();
    });

    ctl.onChange(() => this.paint());
    onLanguage(() => { applyLabels(root); this.fitBtn.dataset.k = ''; this.paint(); });
    applyLabels(root);
    this.paint();
  }

  private get record(): LimbRecord | null {
    return this.ctl.state.limbs.find((l) => l.id === this.limb) ?? null;
  }

  private num(id: string): number {
    return Number((this.nodes.get(id) as HTMLInputElement).value);
  }

  private onInput(e: Event): void {
    const n = e.target as HTMLInputElement;
    const id = n.dataset.f;
    if (id && n.type === 'range') setText(this.outs.get(id) ?? null, Number(n.value).toFixed(2));
  }

  private onClick(e: MouseEvent): void {
    const b = (e.target as HTMLElement).closest<HTMLButtonElement>('.frg-ws-toggle');
    const id = b?.dataset.f;
    if (!b || !id) return;
    const next = b.getAttribute('aria-pressed') !== 'true';
    if (id === 'eyes_enabled') void this.ctl.setEyes({ enabled: next });
    else if (this.limb) void this.ctl.setLimb(this.limb, { [id]: id === 'stretch' ? (next ? 1 : 0) : next });
  }

  private onChange(e: Event): void {
    const n = e.target as HTMLInputElement | HTMLSelectElement;
    const id = n.dataset.f;
    if (!id) return;
    const v = n instanceof HTMLSelectElement ? n.value : Number(n.value);
    if (id === 'limb') { this.limb = String(v); this.fitText = ''; this.paint(); return; }
    if (id.startsWith('p_')) { this.formFor = '*'; this.paint(); return; }
    if (this.limb && (id === 'cone' || id === 'twist_limit')) {
      const raw = (n as HTMLInputElement).value.trim();
      const lo = Number(n.getAttribute('min'));
      const hi = Number(n.getAttribute('max'));
      const num = Number(raw);
      if (raw !== '' && !Number.isFinite(num)) { this.paint(); return; }
      void this.ctl.setLimb(this.limb, { [id]: raw === '' ? null : Math.min(hi, Math.max(lo, num)) });
      return;
    }
    if (this.limb && (id === 'upx' || id === 'upy' || id === 'upz')) {
      const vec = [this.num('upx'), this.num('upy'), this.num('upz')];
      if (vec.some((x) => !Number.isFinite(x)) || vec.every((x) => x === 0)) { this.paint(); return; }
      void this.ctl.setLimb(this.limb, { up_vector: vec });
      return;
    }
    if (this.limb && id === 'up_mode') {
      const s = this.record?.settings;
      const patch: Record<string, unknown> = { up_mode: v };
      if ((v === 'object' || v === 'object_rotation') && !s?.up_object) patch.up_object = this.upChoices[0] ?? '';
      void this.ctl.setLimb(this.limb, patch);
      return;
    }
    if (typeof v === 'number' && !Number.isFinite(v)) { this.paint(); return; }
    if (id === 'convergence' || id === 'head_follow' || id === 'distance') { void this.ctl.setEyes({ [id]: v }); return; }
    if (id === 'inner' || id === 'outer' || id === 'up' || id === 'down') {
      this.hold.add(id);
      void this.ctl.setEyes({ ranges: { inner: this.num('inner'), outer: this.num('outer'), up: this.num('up'), down: this.num('down') } }).finally(() => { this.hold.delete(id); this.paint(); });
      return;
    }
    if (!this.limb) return;
    if (id === 'hock_min' || id === 'hock_max') {
      const other = this.num(id === 'hock_min' ? 'hock_max' : 'hock_min');
      const fixed = id === 'hock_min' ? Math.min(Number(v), other) : Math.max(Number(v), other);
      if (fixed !== v) setValue(n as HTMLInputElement, String(fixed));
      void this.ctl.setLimb(this.limb, { [id]: fixed });
      return;
    }
    if (id === 'bias0' || id === 'bias1') void this.ctl.setLimb(this.limb, { bias: [this.num('bias0'), this.num('bias1')] });
    else void this.ctl.setLimb(this.limb, { [id]: v });
  }

  private async fit(): Promise<void> {
    const p = this.ctl.currentPlayer;
    const clips = p?.clips ?? [];
    if (!this.limb || !clips.length) return;
    const r = await this.ctl.fitCoupling(this.limb, p?.active ? p.index : 0);
    const extra = r ? [
      r.rmsAll !== null ? `${t('All frames')} ${r.rmsAll.toFixed(1)} ${t('deg error')}` : '',
      r.saturated !== null ? tn(r.saturated, '{n} saturated frame', '{n} saturated frames') : '',
      r.outliers !== null ? tn(r.outliers, '{n} outlier frame', '{n} outlier frames') : '',
    ].filter(Boolean) : [];
    this.fitText = r ? [`${t('Fitted coupling')} ${r.k.toFixed(2)} · ${r.rms.toFixed(1)} ${t('deg error')}`, ...extra].join('\n') : this.ctl.fitRefusal;
    this.paint();
  }

  private async addPiston(): Promise<void> {
    const body = (this.nodes.get('p_body') as HTMLSelectElement).value;
    const rod = (this.nodes.get('p_rod') as HTMLSelectElement).value;
    if (!body || !rod || body === rod) return;
    const min = this.num('p_min');
    const max = this.num('p_max');
    await this.ctl.setPiston({
      body, rod, mode: (this.nodes.get('p_mode') as HTMLSelectElement).value,
      stroke_min: Math.min(min, max), stroke_max: Math.max(min, max), max_aim: this.num('p_aim'),
    });
    this.formFor = '';
    this.paint();
  }

  private setNum(id: string, v: number): void {
    if (this.hold.size) return;
    setValue(this.nodes.get(id) as HTMLInputElement, String(Math.round(v * 1000) / 1000));
  }

  private setRng(id: string, v: number): void {
    const r = this.nodes.get(id) as HTMLInputElement;
    setValue(r, String(v));
    if (document.activeElement !== r) setText(this.outs.get(id) ?? null, v.toFixed(2));
  }

  private setTog(id: string, on: boolean, off: boolean): void {
    const b = this.nodes.get(id) as HTMLButtonElement;
    setClass(b, 'is-on', on);
    const s = on ? 'true' : 'false';
    if (b.getAttribute('aria-pressed') !== s) b.setAttribute('aria-pressed', s);
    setText(q(b, 'span'), on ? t('On') : t('Off'));
    setDisabled(b, off);
  }

  private fillSelect(sel: HTMLSelectElement, items: Array<[string, string]>, key: string): void {
    if (sel.dataset.k === key) return;
    sel.dataset.k = key;
    sel.textContent = '';
    for (const [v, l] of items) sel.add(new Option(l, v));
  }

  private paintLimb(): void {
    const c = this.ctl;
    const busy = c.working > 0 || !c.exists;
    const limbs = c.state.limbs;
    const sel = c.selectedInfo?.limb ?? null;
    if (sel !== this.seenSel) { this.seenSel = sel; if (sel && limbs.some((l) => l.id === sel)) { this.limb = sel; this.fitText = ''; } }
    if (!limbs.some((l) => l.id === this.limb)) this.limb = limbs[0]?.id ?? '';
    const lk = limbs.map((l) => `${l.id}:${l.name}`).join('|');
    if (lk !== this.limbKey) { this.limbKey = lk; this.fillSelect(this.limbSel, limbs.map((l): [string, string] => [l.id, l.name || l.id]), lk); }
    setValue(this.limbSel, this.limb);
    setDisabled(this.limbSel, busy || limbs.length < 2);
    const rec = this.record;
    const s: LimbSettings | null = rec?.settings ?? null;
    const solver = rec?.solver ?? 'two_bone';
    const solverSel = this.nodes.get('solver') as HTMLSelectElement;
    setValue(solverSel, solver);
    setDisabled(solverSel, busy || !rec);
    const leg = solver === 'leg3';
    const spline = solver === 'spline';
    const reach = solver === 'two_bone' || leg;
    if (s) {
      this.setRng('coupling_k', s.coupling_k);
      this.setNum('bias0', s.bias[0]);
      this.setNum('bias1', s.bias[1]);
      this.setNum('hock_min', s.hock_min);
      this.setNum('hock_max', s.hock_max);
      this.setRng('soft_reach', s.soft_reach);
      this.setTog('stretch', s.stretch, busy || !reach);
      setValue(this.nodes.get('fit') as HTMLSelectElement, s.fit);
      this.setRng('stretch_amount', s.stretch_amount);
      setValue(this.nodes.get('curve') as HTMLSelectElement, s.curve);
      this.setTog('even_divisions', s.even_divisions, busy || !spline);
      this.setNum('twist_start', s.twist_start);
      this.setNum('twist_end', s.twist_end);
      setValue(this.nodes.get('twist_ease') as HTMLSelectElement, s.twist_ease);
    }
    for (const id of ['coupling_k', 'bias0', 'bias1', 'hock_min', 'hock_max']) setDisabled(this.nodes.get(id) as HTMLInputElement, busy || !leg);
    setDisabled(this.nodes.get('soft_reach') as HTMLInputElement, busy || !reach);
    for (const id of ['fit', 'stretch_amount', 'curve', 'twist_start', 'twist_end', 'twist_ease']) setDisabled(this.nodes.get(id) as HTMLInputElement, busy || !spline);
    this.paintChain(busy, s, spline);
    const clips = c.currentPlayer?.clips ?? [];
    setDisabled(this.fitBtn, busy || !leg || !clips.length);
    setTitle(this.fitBtn, clips.length ? '' : t('Import or key an animation to fit from'));
    setText(this.fitNote, this.fitText);
    setClass(this.legBlock, 'is-idle', !leg);
    setClass(this.splineBlock, 'is-idle', !spline);
    setClass(this.reachBlock, 'is-idle', !reach);
  }

  private paintChain(busy: boolean, s: LimbSettings | null, spline: boolean): void {
    const c = this.ctl;
    const kind = this.record?.kind ?? '';
    const draggable = spline && (kind === 'tail' || kind === 'tentacle' || kind === 'neck');
    const d = s ?? DEFAULT_LIMB;
    const names = [...c.joints.map((j) => j.name), ...c.state.controls.map((x) => x.name)];
    const key = names.join('|');
    this.upChoices = names;
    const upSel = this.nodes.get('up_object') as HTMLSelectElement;
    const endSel = this.nodes.get('up_object_end') as HTMLSelectElement;
    if (upSel.dataset.k !== `${key}#a`) {
      upSel.dataset.k = `${key}#a`;
      upSel.textContent = '';
      for (const nm of names) upSel.add(new Option(nm, nm));
      endSel.dataset.k = `${key}#a`;
      endSel.textContent = '';
      endSel.add(new Option(t('None'), ''));
      for (const nm of names) endSel.add(new Option(nm, nm));
    }
    setValue(this.nodes.get('drag') as HTMLSelectElement, d.drag);
    this.setOpt('cone', d.cone);
    this.setOpt('twist_limit', d.twist_limit);
    setValue(this.nodes.get('up_mode') as HTMLSelectElement, d.up_mode);
    this.setNum('upx', d.up_vector[0]);
    this.setNum('upy', d.up_vector[1]);
    this.setNum('upz', d.up_vector[2]);
    setValue(upSel, d.up_object);
    setValue(endSel, d.up_object_end);
    setValue(this.nodes.get('up_axis') as HTMLSelectElement, d.up_axis);
    const obj = d.up_mode === 'object' || d.up_mode === 'object_rotation';
    const dragOn = d.drag === 'fabrik';
    const off = busy || !spline;
    setDisabled(this.nodes.get('drag') as HTMLSelectElement, off || !draggable);
    setDisabled(this.nodes.get('cone') as HTMLInputElement, off || !draggable || !dragOn);
    setDisabled(this.nodes.get('twist_limit') as HTMLInputElement, off || !draggable || !dragOn);
    setDisabled(this.nodes.get('up_mode') as HTMLSelectElement, off);
    for (const id of ['upx', 'upy', 'upz']) setDisabled(this.nodes.get(id) as HTMLInputElement, off || d.up_mode !== 'vector');
    setDisabled(upSel, off || !obj);
    setDisabled(endSel, off || !obj);
    setDisabled(this.nodes.get('up_axis') as HTMLSelectElement, off || d.up_mode !== 'object_rotation');
    setClass(this.chainBlock, 'is-idle', !spline);
    setTitle(this.nodes.get('drag') as HTMLSelectElement, spline && !draggable ? t('Drag works on a tail, tentacle or neck') : '');
  }

  private setOpt(id: string, v: number | null): void {
    const n = this.nodes.get(id) as HTMLInputElement;
    if (this.hold.size) return;
    setValue(n, v === null ? '' : String(Math.round(v * 1000) / 1000));
    if (n.placeholder !== t('Auto')) n.placeholder = t('Auto');
  }

  private paintEyes(): void {
    const c = this.ctl;
    const e: EyeRecord | null = c.state.eyes;
    const has = Boolean(e && e.present);
    const busy = c.working > 0 || !c.exists || !has;
    const v = e ?? { present: false, enabled: true, convergence: 1, head_follow: 0, distance: 1, ranges: { inner: 20, outer: 30, up: 20, down: 25 } };
    this.setTog('eyes_enabled', v.enabled && has, busy);
    this.setRng('convergence', v.convergence);
    this.setRng('head_follow', v.head_follow);
    this.setNum('distance', v.distance);
    this.setNum('inner', v.ranges.inner);
    this.setNum('outer', v.ranges.outer);
    this.setNum('up', v.ranges.up);
    this.setNum('down', v.ranges.down);
    for (const id of ['convergence', 'head_follow', 'distance', 'inner', 'outer', 'up', 'down']) setDisabled(this.nodes.get(id) as HTMLInputElement, busy || !v.enabled);
    setClass(this.eyeBlock, 'is-idle', !has);
    setText(this.eyeNote, !c.exists ? t('Build the control rig first') : has ? '' : t('This character has no eye joints'));
  }

  private paintPistons(): void {
    const c = this.ctl;
    const busy = c.working > 0 || !c.exists;
    const joints = c.joints;
    const jk = joints.map((j) => j.name).join('|');
    if (jk !== this.jointKey) {
      this.jointKey = jk;
      for (const id of ['p_body', 'p_rod']) this.fillSelect(this.nodes.get(id) as HTMLSelectElement, joints.map((j): [string, string] => [j.name, j.name]), jk);
      if (joints[1]) (this.nodes.get('p_rod') as HTMLSelectElement).value = joints[1].name;
    }
    const list = c.state.pistons;
    if (this.pistonSel && !list.some((p) => p.name === this.pistonSel)) this.pistonSel = '';
    if (c.selected && list.some((p) => p.name === c.selected) && c.selected !== this.pistonSel) { this.pistonSel = c.selected; this.formFor = ''; }
    const cur = list.find((p) => p.name === this.pistonSel);
    if (this.formFor !== (cur?.name ?? '') && this.formFor !== '*') {
      this.formFor = cur?.name ?? '';
      if (cur) this.loadForm(cur);
    }
    patchList(this.pList, list, {
      key: (p) => p.name,
      create: () => el('<div class="frg-ws-item frg-ws-ctl-item"><span class="frg-ws-item-main"></span><span class="frg-ws-item-meta"></span></div>'),
      update: (node, p) => {
        setText(q(node, '.frg-ws-item-main'), `${p.body} · ${p.rod}`);
        setText(q(node, '.frg-ws-item-meta'), t(MODE_LABEL[p.mode] ?? p.mode));
        setClass(node, 'is-selected', p.name === this.pistonSel);
      },
    });
    const body = (this.nodes.get('p_body') as HTMLSelectElement).value;
    const rod = (this.nodes.get('p_rod') as HTMLSelectElement).value;
    const same = list.find((p) => p.body === body && p.rod === rod);
    setText(this.addLabel, same ? t('Update piston') : t('Add piston'));
    for (const id of ['p_body', 'p_rod', 'p_mode', 'p_min', 'p_max', 'p_aim']) setDisabled(this.nodes.get(id) as HTMLInputElement, busy);
    setDisabled(this.addBtn, busy || !body || !rod || body === rod);
    setDisabled(this.delBtn, busy || !this.pistonSel);
    setClass(this.pForm, 'is-idle', !c.exists);
  }

  private loadForm(p: PistonRecord): void {
    setValue(this.nodes.get('p_body') as HTMLSelectElement, p.body);
    setValue(this.nodes.get('p_rod') as HTMLSelectElement, p.rod);
    setValue(this.nodes.get('p_mode') as HTMLSelectElement, p.mode);
    this.setNum('p_min', p.stroke_min);
    this.setNum('p_max', p.stroke_max);
    this.setNum('p_aim', p.max_aim);
  }

  private paint(): void {
    this.paintLimb();
    this.paintEyes();
    this.paintPistons();
  }
}
