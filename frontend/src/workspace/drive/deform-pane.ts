import { el, patchList, q, setClass, setDisabled, setHidden, setText, setTitle, setValue } from '../../ui/dom';
import { onLanguage, t, tn } from '../../ui/i18n';
import { applyLabels, opt, row } from '../skin/labels';
import type { CorrectiveRec, DriveController, DriverRec, HelperSettings, Measure, Parameter } from './controller';
import { TWIST_LIMITS } from './controller';
import { deformStore, type DeformMethod } from '../deform';
import { ITERATION_RANGE, STEP_RANGE } from '../deform/store';

const PREVIEW_METHODS: Array<[string, string]> = [['lbs', 'Linear blend'], ['dqs', 'Dual quaternion'], ['blended', 'Blend mask mix'], ['delta_mush', 'Delta mush']];

interface Pair { value: string; label: string }

const TWIST_ROWS: Array<{ id: keyof HelperSettings['twist']; label: string }> = [
  { id: 'upper_arm', label: 'Upper arm twist' },
  { id: 'forearm', label: 'Forearm twist' },
  { id: 'thigh', label: 'Thigh twist' },
  { id: 'shin', label: 'Shin twist' },
];
const VOLUME_ROWS: Array<{ id: keyof HelperSettings['volume']; label: string }> = [
  { id: 'hips', label: 'Hips' },
  { id: 'knees', label: 'Knees' },
  { id: 'elbows', label: 'Elbows' },
  { id: 'shoulders', label: 'Shoulders' },
  { id: 'wrists', label: 'Wrists' },
];
const AXES = ['x', 'y', 'z', 'swing'];
const METHODS: Array<[string, string]> = [['dqs', 'Dual quaternion'], ['deltamush', 'Delta mush'], ['volume', 'Volume']];
const KINDS: Array<[string, string]> = [
  ['joint_to_morph', 'Joint to morph'],
  ['parameter_to_morph', 'Parameter to morph'],
  ['parameter_to_joint', 'Parameter to joint'],
  ['joint_to_parameter', 'Joint to parameter'],
];
const SRC_CHANNELS = ['twist', 'swing', 'x', 'y', 'z', 'all'];
const TGT_CHANNELS = ['rotation', 'twist', 'translation', 'scale'];

const short = (name: string): string => name.replace(/^[^:]+:/, '');
const num = (v: number, d = 3): string => String(Math.round(v * 10 ** d) / 10 ** d);

function fill(select: HTMLSelectElement, items: Pair[], key: string): void {
  if (select.dataset.k === key) return;
  select.dataset.k = key;
  const keep = select.value;
  select.textContent = '';
  for (const it of items) select.add(new Option(it.label, it.value));
  if (items.some((i) => i.value === keep)) select.value = keep;
}

export class DeformPane {
  private readonly rootEl: HTMLElement;
  private readonly twist = new Map<string, HTMLInputElement>();
  private readonly volume = new Map<string, HTMLButtonElement>();
  private readonly addBtn: HTMLButtonElement;
  private readonly rmBtn: HTMLButtonElement;
  private readonly helperN: HTMLElement;
  private readonly cmp: Record<string, HTMLElement> = {};
  private readonly cmpLabel: HTMLElement;
  private readonly cJoint: HTMLSelectElement;
  private readonly cAxis: HTMLSelectElement;
  private readonly cToward: HTMLSelectElement;
  private readonly cAngle: HTMLInputElement;
  private readonly cMethod: HTMLSelectElement;
  private readonly cGen: HTMLButtonElement;
  private readonly cList: HTMLElement;
  private readonly cNote: HTMLElement;
  private readonly pList: HTMLElement;
  private readonly pNote: HTMLElement;
  private readonly pName: HTMLInputElement;
  private readonly pNums: Record<string, HTMLInputElement> = {};
  private readonly pAdd: HTMLButtonElement;
  private readonly dList: HTMLElement;
  private readonly dNote: HTMLElement;
  private readonly dKind: HTMLSelectElement;
  private readonly dSrc: HTMLSelectElement;
  private readonly dSrcCh: HTMLSelectElement;
  private readonly dTgt: HTMLSelectElement;
  private readonly dTgtCh: HTMLSelectElement;
  private readonly dNums: Record<string, HTMLInputElement> = {};
  private readonly dAdd: HTMLButtonElement;
  private readonly bake: HTMLButtonElement;
  private readonly status: HTMLElement;
  private readonly prog: HTMLElement;
  private readonly vMethod: HTMLSelectElement;
  private readonly vIter: HTMLInputElement;
  private readonly vStep: HTMLInputElement;
  private readonly vHeat: HTMLButtonElement;
  private readonly vNote: HTMLElement;

  constructor(host: HTMLElement, private readonly drive: DriveController) {
    const sel = (id: string, label: string, items: Array<[string, string]> = []): string =>
      row(label, `<select class="cv-input frg-ws-dsel" data-native data-sel="${id}" aria-label="${label}">${items.map(([v, l]) => opt(v, l)).join('')}</select>`);
    const inp = (id: string, label: string, min: number, max: number, step: number, val: string): string =>
      row(label, `<input type="number" class="cv-input frg-ws-num" data-in="${id}" min="${min}" max="${max}" step="${step}" value="${val}" aria-label="${label}">`);
    host.insertAdjacentHTML('beforeend',
      '<div class="frg-ws-deform">' +
      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="Preview"></span></div>' +
      '<div class="frg-ws-block">' +
      sel('v-method', 'Deform method', PREVIEW_METHODS) +
      inp('v-iter', 'Smoothing passes', ITERATION_RANGE[0], ITERATION_RANGE[1], 1, '10') +
      inp('v-step', 'Smoothing step', STEP_RANGE[0], STEP_RANGE[1], 0.05, '0.5') +
      '</div>' +
      '<div class="frg-ws-vols"><button type="button" class="frg-ws-toggle" data-act="v-heat" aria-pressed="false" data-t="Stretch map"></button></div>' +
      '<div class="frg-ws-deformstatus" data-prev-note></div>' +
      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="Helpers"></span><span class="frg-ws-item-meta" data-helper-n></span></div>' +
      '<div class="frg-ws-block">' +
      TWIST_ROWS.map((r) => inp(`tw-${r.id}`, r.label, 0, TWIST_LIMITS[r.id], 1, '0')).join('') +
      `<div class="frg-ws-vols">${VOLUME_ROWS.map((r) => `<button type="button" class="frg-ws-toggle" data-vol="${r.id}" aria-pressed="false" data-t="${r.label}"></button>`).join('')}</div>` +
      '</div>' +
      '<div class="frg-ws-pair"><button type="button" class="frg-ws-act is-primary" data-act="helpers-add"><span data-t="Add helpers"></span></button>' +
      '<button type="button" class="frg-ws-act" data-act="helpers-remove"><span data-t="Remove"></span></button></div>' +
      '<div class="frg-ws-cmp"><span class="frg-ws-cmp-l" data-cmp-label></span><span class="frg-ws-item-meta" data-t="Before"></span><span class="frg-ws-item-meta" data-t="After"></span>' +
      ['Score', 'Range of motion', 'Worst'].map((k) => `<span class="frg-ws-k" data-t="${k}"></span><span class="frg-ws-v" data-cmp="${k}-b">-</span><span class="frg-ws-v" data-cmp="${k}-a">-</span>`).join('') +
      '</div>' +
      '<div class="frg-ws-cmp-detail"><div data-cmp-d="b"></div><div data-cmp-d="a"></div></div>' +

      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="Correctives"></span></div>' +
      '<div class="frg-ws-block">' +
      sel('c-joint', 'Joint') +
      sel('c-axis', 'Axis', AXES.map((a) => [a, a] as [string, string])) +
      sel('c-toward', 'Bend side', [['auto', 'Auto'], ['forward', 'Forward'], ['back', 'Back']]) +
      inp('c-angle', 'Angle', -180, 180, 5, '90') +
      sel('c-method', 'Method', METHODS) +
      '</div>' +
      '<button type="button" class="frg-ws-act is-primary frg-ws-wide" data-act="c-gen"><span data-t="Generate corrective"></span></button>' +
      '<div class="frg-ws-dwrap"><div class="frg-ws-list frg-ws-dlist" data-list="c"></div><div class="frg-ws-note frg-ws-dnote" data-note="c"></div></div>' +

      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="Parameters"></span></div>' +
      '<div class="frg-ws-dwrap"><div class="frg-ws-list frg-ws-dlist" data-list="p"></div><div class="frg-ws-note frg-ws-dnote" data-note="p"></div></div>' +
      '<div class="frg-ws-block">' +
      row('Name', '<input type="text" class="cv-input frg-ws-text" data-in="p-name" spellcheck="false" autocomplete="off" aria-label="Name">') +
      inp('p-min', 'Min', -1000, 1000, 0.1, '0') + inp('p-max', 'Max', -1000, 1000, 0.1, '1') + inp('p-def', 'Default', -1000, 1000, 0.1, '0') +
      '</div>' +
      '<button type="button" class="frg-ws-act frg-ws-wide" data-act="p-add"><span data-t="Add parameter"></span></button>' +

      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="Drivers"></span></div>' +
      '<div class="frg-ws-dwrap"><div class="frg-ws-list frg-ws-dlist" data-list="d"></div><div class="frg-ws-note frg-ws-dnote" data-note="d"></div></div>' +
      '<div class="frg-ws-block">' +
      sel('d-kind', 'Kind', KINDS) + sel('d-src', 'Source') + sel('d-srcch', 'From channel', SRC_CHANNELS.map((c) => [c, c] as [string, string])) +
      sel('d-tgt', 'Target') + sel('d-tgtch', 'To channel', TGT_CHANNELS.map((c) => [c, c] as [string, string])) +
      inp('d-in0', 'In from', -1000, 1000, 1, '0') + inp('d-in1', 'In to', -1000, 1000, 1, '90') +
      inp('d-out0', 'Out from', -1000, 1000, 0.1, '0') + inp('d-out1', 'Out to', -1000, 1000, 0.1, '1') +
      '</div>' +
      '<button type="button" class="frg-ws-act frg-ws-wide" data-act="d-add"><span data-t="Add driver"></span></button>' +

      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="Bake"></span></div>' +
      '<button type="button" class="frg-ws-act frg-ws-wide" data-act="bake"><span data-t="Bake drivers into the clip"></span></button>' +
      '<div class="frg-ws-prog"></div>' +
      '<div class="frg-ws-deformstatus"></div>' +
      '</div>');
    this.rootEl = q(host, '.frg-ws-deform');
    host.querySelectorAll<HTMLInputElement>('[data-in^="tw-"]').forEach((n) => this.twist.set((n.dataset.in ?? '').slice(3), n));
    host.querySelectorAll<HTMLButtonElement>('[data-vol]').forEach((b) => this.volume.set(b.dataset.vol ?? '', b));
    this.addBtn = q(host, '[data-act="helpers-add"]');
    this.rmBtn = q(host, '[data-act="helpers-remove"]');
    this.helperN = q(host, '[data-helper-n]');
    this.cmpLabel = q(host, '[data-cmp-label]');
    host.querySelectorAll<HTMLElement>('[data-cmp]').forEach((n) => { this.cmp[n.dataset.cmp ?? ''] = n; });
    host.querySelectorAll<HTMLElement>('[data-cmp-d]').forEach((n) => { this.cmp[`d-${n.dataset.cmpD ?? ''}`] = n; });
    this.cJoint = q(host, '[data-sel="c-joint"]');
    this.cAxis = q(host, '[data-sel="c-axis"]');
    this.cToward = q(host, '[data-sel="c-toward"]');
    this.cAngle = q(host, '[data-in="c-angle"]');
    this.cMethod = q(host, '[data-sel="c-method"]');
    this.cGen = q(host, '[data-act="c-gen"]');
    this.cList = q(host, '[data-list="c"]');
    this.cNote = q(host, '[data-note="c"]');
    this.pList = q(host, '[data-list="p"]');
    this.pNote = q(host, '[data-note="p"]');
    this.pName = q(host, '[data-in="p-name"]');
    for (const id of ['min', 'max', 'def']) this.pNums[id] = q(host, `[data-in="p-${id}"]`);
    this.pAdd = q(host, '[data-act="p-add"]');
    this.dList = q(host, '[data-list="d"]');
    this.dNote = q(host, '[data-note="d"]');
    this.dKind = q(host, '[data-sel="d-kind"]');
    this.dSrc = q(host, '[data-sel="d-src"]');
    this.dSrcCh = q(host, '[data-sel="d-srcch"]');
    this.dTgt = q(host, '[data-sel="d-tgt"]');
    this.dTgtCh = q(host, '[data-sel="d-tgtch"]');
    for (const id of ['in0', 'in1', 'out0', 'out1']) this.dNums[id] = q(host, `[data-in="d-${id}"]`);
    this.dAdd = q(host, '[data-act="d-add"]');
    this.bake = q(host, '[data-act="bake"]');
    this.status = q(host, '.frg-ws-deformstatus:not([data-prev-note])');
    this.prog = q(host, '.frg-ws-prog');
    this.vMethod = q(host, '[data-sel="v-method"]');
    this.vIter = q(host, '[data-in="v-iter"]');
    this.vStep = q(host, '[data-in="v-step"]');
    this.vHeat = q(host, '[data-act="v-heat"]');
    this.vNote = q(host, '[data-prev-note]');
    this.vMethod.addEventListener('change', () => deformStore.setMethod(this.vMethod.value as DeformMethod));
    this.vIter.addEventListener('change', () => { deformStore.setSettings({ iterations: Number(this.vIter.value) }); this.paintPreview(); });
    this.vStep.addEventListener('change', () => { deformStore.setSettings({ step: Number(this.vStep.value) }); this.paintPreview(); });
    this.vHeat.addEventListener('click', () => deformStore.setHeat(!deformStore.view.heat));
    deformStore.onChange(() => this.paintPreview());

    for (const [id, n] of this.twist) {
      n.addEventListener('change', () => {
        const lim = TWIST_LIMITS[id as keyof HelperSettings['twist']] ?? 3;
        const v = Math.min(lim, Math.max(0, Math.round(Number(n.value))));
        drive.setHelpers({ twist: { [id]: Number.isFinite(v) ? v : 0 } });
        this.paint();
      });
    }
    for (const [id, b] of this.volume) b.addEventListener('click', () => drive.setHelpers({ volume: { [id]: !drive.helpers.volume[id as keyof HelperSettings['volume']] } }));
    this.addBtn.addEventListener('click', () => { void drive.addHelpers(); });
    this.rmBtn.addEventListener('click', () => { void drive.removeHelpers(); });
    this.cGen.addEventListener('click', () => { void drive.generate(this.cJoint.value, this.cAxis.value, Number(this.cAngle.value) || 90, this.cMethod.value, this.cToward.value); });
    this.cAxis.addEventListener('change', () => this.paint());
    this.cList.addEventListener('input', (e) => this.onCorrSlide(e));
    this.cList.addEventListener('click', (e) => {
      const name = (e.target as HTMLElement).closest<HTMLElement>('.frg-ws-item')?.dataset.key;
      if ((e.target as HTMLElement).closest('[data-act="c-rm"]') && name) void drive.removeCorrective(name);
    });
    this.pList.addEventListener('input', (e) => this.onParamSlide(e, false));
    this.pList.addEventListener('change', (e) => this.onParamSlide(e, true));
    this.pAdd.addEventListener('click', () => { void this.addParameter(); });
    this.dKind.addEventListener('change', () => this.paintForm());
    this.dAdd.addEventListener('click', () => { void this.addDriver(); });
    this.dList.addEventListener('click', (e) => {
      const id = (e.target as HTMLElement).closest<HTMLElement>('.frg-ws-item')?.dataset.key;
      if ((e.target as HTMLElement).closest('[data-act="d-rm"]') && id) void drive.removeDriver(id);
    });
    this.bake.addEventListener('click', () => { void drive.bake(); });

    drive.onChange(() => this.paint());
    drive.skin.onChange(() => this.paint());
    onLanguage(() => { applyLabels(host); this.paint(); });
    applyLabels(host);
    this.paint();
  }

  private onCorrSlide(e: Event): void {
    const r = e.target as HTMLInputElement;
    const name = r.closest<HTMLElement>('.frg-ws-item')?.dataset.key;
    if (!name || r.type !== 'range') return;
    this.drive.setPreview(name, Number(r.value));
  }

  private onParamSlide(e: Event, commit: boolean): void {
    const r = e.target as HTMLInputElement;
    const name = r.closest<HTMLElement>('.frg-ws-item')?.dataset.key;
    if (!name || r.type !== 'range') return;
    const out = r.closest<HTMLElement>('.frg-ws-item')?.querySelector<HTMLElement>('.frg-ws-val');
    setText(out ?? null, num(Number(r.value), 2));
    if (commit) void this.drive.setParameter(name, Number(r.value));
  }

  private async addParameter(): Promise<void> {
    const name = this.pName.value.trim();
    const min = Number(this.pNums.min?.value);
    const max = Number(this.pNums.max?.value);
    const def = Number(this.pNums.def?.value);
    if (!name || !Number.isFinite(min) || !Number.isFinite(max) || !Number.isFinite(def) || max <= min) {
      this.drive.note = t('Name and a valid range are needed');
      this.drive.emit();
      return;
    }
    if (await this.drive.addParameter(name, min, max, Math.min(max, Math.max(min, def)))) this.pName.value = '';
  }

  private async addDriver(): Promise<void> {
    const kind = this.dKind.value;
    const n = (id: string): number => Number(this.dNums[id]?.value);
    const vals = [n('in0'), n('in1'), n('out0'), n('out1')];
    if (!this.dSrc.value || !this.dTgt.value || vals.some((v) => !Number.isFinite(v)) || vals[0] === vals[1]) {
      this.drive.note = t('Pick a source, a target and a range');
      this.drive.emit();
      return;
    }
    const fromJoint = kind.startsWith('joint');
    const toKind = kind.split('_to_')[1] ?? '';
    const source = fromJoint ? { joint: this.dSrc.value, channel: this.dSrcCh.value } : { parameter: this.dSrc.value };
    let target: DriverRec['target'];
    if (toKind === 'morph') {
      const [mesh, ...rest] = this.dTgt.value.split('|');
      target = { morph: { mesh: Number(mesh), name: rest.join('|') } };
    } else if (toKind === 'joint') target = { joint: this.dTgt.value, channel: this.dTgtCh.value };
    else target = { parameter: this.dTgt.value };
    const driver: DriverRec & { combine: string } = {
      id: `user_${Date.now().toString(36)}`, group: 'user', kind, source, target,
      map: { type: 'linear', in: [vals[0] ?? 0, vals[1] ?? 1], out: [vals[2] ?? 0, vals[3] ?? 1], clamp: true },
      combine: 'add',
    };
    await this.drive.addDriver(driver);
  }

  private paintForm(): void {
    const d = this.drive;
    const kind = this.dKind.value;
    const fromJoint = kind.startsWith('joint');
    const toKind = kind.split('_to_')[1] ?? '';
    const joints: Pair[] = d.joints.map((j) => ({ value: j.name, label: short(j.name) }));
    const params: Pair[] = d.parameters.map((p) => ({ value: p.name, label: p.name }));
    const morphs: Pair[] = d.morphs.flatMap((m) => m.morphs.map((x) => ({ value: `${m.mesh}|${x.name}`, label: d.morphs.length > 1 ? `${m.name} · ${x.name}` : x.name })));
    const src = fromJoint ? joints : params;
    fill(this.dSrc, src, `s|${kind}|${src.map((x) => x.value).join(',')}`);
    const tgt = toKind === 'morph' ? morphs : toKind === 'joint' ? joints : params;
    fill(this.dTgt, tgt, `t|${kind}|${tgt.map((x) => x.value).join(',')}`);
    setDisabled(this.dSrcCh, !fromJoint);
    setDisabled(this.dTgtCh, toKind !== 'joint');
  }

  private cLabel(c: CorrectiveRec): string {
    return `${c.joint} · ${c.axis} ${num(c.angle_deg, 0)} · ${c.method}`;
  }

  private paintMeasure(side: 'b' | 'a', m: Measure | null): void {
    setText(this.cmp[`Score-${side}`] ?? null, m ? num(m.score, 1) : '-');
    setText(this.cmp[`Range of motion-${side}`] ?? null, m && m.rom !== null ? num(m.rom) : '-');
    setText(this.cmp[`d-${side}`] ?? null, m && m.detail ? `${t(side === 'b' ? 'Before' : 'After')}: ${m.detail}` : '');
    const worst = this.cmp[`Worst-${side}`];
    setText(worst ?? null, m && m.worst !== null ? num(m.worst) : '-');
    if (worst) setTitle(worst, m ? short(m.worstJoint) : '');
  }

  private paint(): void {
    const d = this.drive;
    setHidden(this.rootEl, d.skin.painting);
    if (d.skin.painting) return;
    const busy = d.working > 0 || d.skin.busy || d.skin.reporting;
    const ready = d.hasSkeleton && d.bound;
    for (const [id, n] of this.twist) { setValue(n, String(d.helpers.twist[id as keyof HelperSettings['twist']])); setDisabled(n, busy); }
    for (const [id, b] of this.volume) {
      const on = d.helpers.volume[id as keyof HelperSettings['volume']];
      setClass(b, 'is-on', on);
      b.setAttribute('aria-pressed', on ? 'true' : 'false');
      setDisabled(b, busy);
    }
    setText(this.helperN, d.helperJoints.length ? tn(d.helperJoints.length, '{n} helper joint', '{n} helper joints') : '');
    setDisabled(this.addBtn, busy || !ready);
    setDisabled(this.rmBtn, busy || !ready || d.helperJoints.length === 0);
    setText(this.cmpLabel, d.compare.label ? t(d.compare.label) : '');
    this.paintMeasure('b', d.compare.before);
    this.paintMeasure('a', d.compare.after);

    fill(this.cJoint, d.joints.map((j) => ({ value: j.name, label: short(j.name) })), d.joints.map((j) => j.name).join('|'));
    if (!this.cJoint.dataset.picked && d.joints.length) {
      const guess = d.joints.find((j) => /left.*(forearm|lowerarm)|(forearm|lowerarm).*(left|_l|\.l)/i.test(j.name)) ?? d.joints.find((j) => /forearm|lowerarm|elbow/i.test(j.name));
      if (guess) { this.cJoint.value = guess.name; this.cJoint.dataset.picked = '1'; }
    }
    for (const n of [this.cJoint, this.cAxis, this.cAngle, this.cMethod, this.cGen]) setDisabled(n, busy || !ready);
    setDisabled(this.cToward, busy || !ready || this.cAxis.value !== 'swing');

    patchList(this.cList, d.correctives, {
      key: (c) => c.name,
      create: () => el('<div class="frg-ws-item frg-ws-corr"><div class="frg-ws-part-top"><span class="frg-ws-item-main"></span><button type="button" class="frg-ws-mini" data-act="c-rm"></button></div>' +
        '<div class="frg-ws-slide"><input type="range" min="0" max="1" step="0.01" value="0" aria-label="Weight"><span class="frg-ws-item-meta frg-ws-val"></span></div></div>'),
      update: (node, c) => {
        setText(q(node, '.frg-ws-item-main'), c.name);
        setTitle(node, this.cLabel(c));
        setText(q(node, '[data-act="c-rm"]'), t('Remove'));
        const r = q<HTMLInputElement>(node, 'input');
        const v = d.preview.get(c.name) ?? 0;
        setValue(r, String(v));
        setText(q(node, '.frg-ws-val'), num(v, 2));
        setDisabled(r, busy);
      },
    });
    setHidden(this.cNote, d.correctives.length > 0);
    setText(this.cNote, ready ? t('No correctives yet') : t('Bind the skin to add correctives'));

    patchList(this.pList, d.parameters, {
      key: (p) => p.name,
      create: () => el('<div class="frg-ws-item frg-ws-corr"><div class="frg-ws-part-top"><span class="frg-ws-item-main"></span></div>' +
        '<div class="frg-ws-slide"><input type="range" aria-label="Value"><span class="frg-ws-item-meta frg-ws-val"></span></div></div>'),
      update: (node, p: Parameter) => {
        setText(q(node, '.frg-ws-item-main'), p.name);
        const r = q<HTMLInputElement>(node, 'input');
        const step = String((p.max - p.min) / 200 || 0.01);
        if (r.min !== String(p.min)) r.min = String(p.min);
        if (r.max !== String(p.max)) r.max = String(p.max);
        if (r.step !== step) r.step = step;
        setValue(r, String(p.value));
        setText(q(node, '.frg-ws-val'), num(p.value, 2));
        setDisabled(r, busy);
      },
    });
    setHidden(this.pNote, d.parameters.length > 0);
    setText(this.pNote, t('No parameters yet'));
    for (const n of [this.pName, ...Object.values(this.pNums), this.pAdd]) setDisabled(n, busy || !d.hasSkeleton);

    patchList(this.dList, d.drivers, {
      key: (x) => x.id,
      create: () => el('<div class="frg-ws-item"><span class="frg-ws-item-main"></span><span class="frg-ws-item-meta"></span><button type="button" class="frg-ws-mini" data-act="d-rm"></button></div>'),
      update: (node, x) => {
        const from = x.source?.joint ?? x.source?.parameter ?? '';
        const to = x.target?.joint ?? x.target?.morph?.name ?? x.target?.parameter ?? '';
        setText(q(node, '.frg-ws-item-main'), `${short(from)} > ${short(to)}`);
        setText(q(node, '.frg-ws-item-meta'), t(x.group));
        setTitle(node, `${x.kind} · ${from} > ${to}`);
        const rm = q<HTMLButtonElement>(node, '[data-act="d-rm"]');
        setText(rm, t('Remove'));
        setHidden(rm, x.group !== 'user');
        setDisabled(rm, busy);
      },
    });
    setHidden(this.dNote, d.drivers.length > 0);
    setText(this.dNote, t('No drivers yet'));
    this.paintForm();
    for (const n of [this.dKind, this.dSrc, this.dTgt, ...Object.values(this.dNums), this.dAdd]) setDisabled(n, busy || !d.hasSkeleton);

    setDisabled(this.bake, busy || !ready || d.clipIndex() < 0 || !d.live);
    setClass(this.prog, 'is-run', d.working > 0);
    setText(this.status, d.note);
    this.paintPreview();
  }

  private paintPreview(): void {
    const s = deformStore;
    const on = this.drive.hasSkeleton && this.drive.bound;
    const float = s.floatTargets;
    setValue(this.vMethod, s.view.method);
    const mush = this.vMethod.querySelector<HTMLOptionElement>('option[value="delta_mush"]');
    if (mush && mush.disabled !== !float) mush.disabled = !float;
    setDisabled(this.vMethod, !on);
    setDisabled(this.vIter, !on || !float || s.view.method !== 'delta_mush');
    setDisabled(this.vStep, !on || !float || s.view.method !== 'delta_mush');
    setValue(this.vIter, String(s.settings.iterations));
    setValue(this.vStep, String(s.settings.step));
    setDisabled(this.vHeat, !on || !float);
    setClass(this.vHeat, 'is-on', s.view.heat && float);
    this.vHeat.setAttribute('aria-pressed', s.view.heat && float ? 'true' : 'false');
    let note = '';
    if (!float) note = t('No float render targets here, so delta mush and the stretch map are off');
    else if (s.notice === 'preparing') note = t('Preparing the preview');
    else if (s.notice === 'mismatch') note = t('The preview data does not match the mesh');
    else if (s.notice === 'failed') note = t('The preview data could not be read');
    else if (s.view.method === 'dqs' && s.scaledBones > 0) note = t('Scaled bones blend linearly, because dual quaternion cannot show scale');
    setText(this.vNote, note);
  }
}
