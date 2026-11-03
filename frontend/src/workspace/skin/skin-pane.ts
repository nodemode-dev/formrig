import { el, patchList, q, setClass, setDisabled, setHidden, setText, setTitle, setValue } from '../../ui/dom';
import { onLanguage, t, tn } from '../../ui/i18n';
import type { SkinController } from './controller';
import { applyLabels, opt, row } from './labels';
import { PaintPanel } from './paint-panel';
import { BIND_METHODS, PART_MODES, type BindMethod, type PartMode, type ReportSection, type SkinPart } from './types';

const WORST_SLOTS = 5;
const METHOD_LABEL: Record<BindMethod, string> = { voxel: 'Voxel', closest: 'Closest', hierarchy: 'Hierarchy', heat: 'Heat' };
const MODE_LABEL: Record<PartMode, string> = { body: 'Body', rigid: 'Rigid', cloth: 'Cloth', hair: 'Hair', ignore: 'Ignore' };

export class SkinPane {
  private readonly subSkin: HTMLElement;
  private readonly subPaint: HTMLElement;
  private readonly parts: HTMLElement;
  private readonly partsNote: HTMLElement;
  private readonly partsCount: HTMLElement;
  private readonly method: HTMLSelectElement;
  private readonly maxInf: HTMLSelectElement;
  private readonly nums = new Map<string, HTMLInputElement>();
  private readonly bindBtn: HTMLButtonElement;
  private readonly bindLabel: HTMLElement;
  private readonly status: HTMLElement;
  private readonly prog: HTMLElement;
  private readonly runBtn: HTMLButtonElement;
  private readonly modes = new Map<string, HTMLButtonElement>();
  private readonly score: HTMLElement;
  private readonly scoreNum: HTMLElement;
  private readonly scoreMeta: HTMLElement;
  private readonly cards: HTMLElement;
  private readonly reportNote: HTMLElement;
  private jointsKey = '';

  constructor(root: HTMLElement, private readonly ctl: SkinController) {
    const nums = [
      { id: 'resolution', label: 'Resolution', min: 64, max: 512, step: 16 },
      { id: 'smooth', label: 'Smoothing', min: 0, max: 20, step: 1 },
      { id: 'prune', label: 'Prune below', min: 0, max: 0.2, step: 0.005 },
    ];
    root.insertAdjacentHTML('beforeend',
      '<div class="frg-ws-skin-sub" data-sub="skin">' +
      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="Parts"></span><span class="frg-ws-item-meta" data-parts-n></span></div>' +
      '<div class="frg-ws-parts-wrap"><div class="frg-ws-list frg-ws-parts"></div><div class="frg-ws-note frg-ws-parts-note"></div></div>' +
      '<div class="frg-ws-block frg-ws-bindset">' +
      row('Method', `<select class="cv-input" data-sel="method" aria-label="Method">${BIND_METHODS.map((m) => opt(m, METHOD_LABEL[m])).join('')}</select>`) +
      row('Max influences', `<select class="cv-input" data-sel="max" aria-label="Max influences">${opt('4', '4')}${opt('8', '8')}</select>`) +
      nums.map((n) => row(n.label, `<input type="number" class="cv-input frg-ws-num" data-num="${n.id}" min="${n.min}" max="${n.max}" step="${n.step}">`)).join('') +
      '</div>' +
      '<button type="button" class="frg-ws-act is-primary frg-ws-bindbtn" data-act="bind"><span data-bind-l></span></button>' +
      '<div class="frg-ws-prog"></div>' +
      '<div class="frg-ws-bindstatus"></div>' +
      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="Quality report"></span>' +
      '<span class="frg-ws-seg frg-ws-reportmode"><button type="button" class="frg-ws-segbtn" data-rmode="quick" data-t="Quick"></button><button type="button" class="frg-ws-segbtn" data-rmode="rom" data-t="ROM"></button></span></div>' +
      '<button type="button" class="frg-ws-act frg-ws-runbtn" data-act="report"><span data-t="Run report"></span></button>' +
      '<div class="frg-ws-score"><span class="frg-ws-score-n"></span><span class="frg-ws-score-l" data-t="Score"></span><span class="frg-ws-item-meta frg-ws-score-meta"></span></div>' +
      '<div class="frg-ws-cards"></div>' +
      '<div class="frg-ws-note frg-ws-report-note"></div>' +
      '</div>' +
      '<div class="frg-ws-skin-sub" data-sub="paint" hidden></div>');
    this.subSkin = q(root, '[data-sub="skin"]');
    this.subPaint = q(root, '[data-sub="paint"]');
    this.parts = q(root, '.frg-ws-parts');
    this.partsNote = q(root, '.frg-ws-parts-note');
    this.partsCount = q(root, '[data-parts-n]');
    this.method = q(root, '[data-sel="method"]');
    this.maxInf = q(root, '[data-sel="max"]');
    root.querySelectorAll<HTMLInputElement>('[data-num]').forEach((n) => this.nums.set(n.dataset.num ?? '', n));
    this.bindBtn = q(root, '[data-act="bind"]');
    this.bindLabel = q(root, '[data-bind-l]');
    this.status = q(root, '.frg-ws-bindstatus');
    this.prog = q(root, '.frg-ws-prog');
    this.runBtn = q(root, '[data-act="report"]');
    root.querySelectorAll<HTMLButtonElement>('[data-rmode]').forEach((b) => this.modes.set(b.dataset.rmode ?? '', b));
    this.score = q(root, '.frg-ws-score');
    this.scoreNum = q(root, '.frg-ws-score-n');
    this.scoreMeta = q(root, '.frg-ws-score-meta');
    this.cards = q(root, '.frg-ws-cards');
    this.reportNote = q(root, '.frg-ws-report-note');
    new PaintPanel(this.subPaint, ctl);

    this.method.addEventListener('change', () => ctl.setSettings({ method: this.method.value as BindMethod }));
    this.maxInf.addEventListener('change', () => ctl.setSettings({ max_influences: this.maxInf.value === '8' ? 8 : 4 }));
    for (const [id, n] of this.nums) {
      n.addEventListener('change', () => {
        const v = Number(n.value);
        if (!Number.isFinite(v)) { this.paintSettings(); return; }
        const lim = { resolution: [64, 512], smooth: [0, 20], prune: [0, 0.2] }[id] ?? [0, 1];
        const clamped = Math.min(lim[1] as number, Math.max(lim[0] as number, id === 'prune' ? v : Math.round(v)));
        ctl.setSettings({ [id]: clamped });
      });
    }
    this.bindBtn.addEventListener('click', () => { void ctl.bind(); });
    this.runBtn.addEventListener('click', () => { void ctl.runReport(); });
    for (const [id, b] of this.modes) b.addEventListener('click', () => { void ctl.runReport(id === 'rom' ? 'rom' : 'quick'); });
    this.parts.addEventListener('change', (e) => this.onPartChange(e));
    this.cards.addEventListener('click', (e) => this.onCardClick(e));

    ctl.onChange(() => this.paint());
    ctl.rig.onChange(() => this.paint());
    onLanguage(() => { applyLabels(root); this.paint(); });
    applyLabels(root);
    this.paint();
  }

  private onPartChange(e: Event): void {
    const target = e.target as HTMLSelectElement;
    const node = target.closest<HTMLElement>('.frg-ws-part');
    const part = this.ctl.parts.find((p) => String(p.component) === node?.dataset.key);
    if (!part) return;
    if (target.dataset.role === 'mode') this.ctl.setPart(part, { mode: target.value as PartMode });
    else if (target.dataset.role === 'joint') this.ctl.setPart(part, { joint: target.value === '' ? null : Number(target.value) });
  }

  private onCardClick(e: MouseEvent): void {
    const b = (e.target as HTMLElement).closest<HTMLButtonElement>('.frg-ws-worst-item');
    const card = b?.closest<HTMLElement>('.frg-ws-rcard');
    if (!b || !card) return;
    const section = this.ctl.report?.sections.find((s) => s.id === card.dataset.key);
    const w = section?.worst[Number(b.dataset.at)];
    if (w) this.ctl.frameVertex(w);
  }

  private paintSettings(): void {
    const s = this.ctl.settings;
    setValue(this.method, s.method);
    setValue(this.maxInf, String(s.max_influences));
    setValue(this.nums.get('resolution') as HTMLInputElement, String(s.resolution));
    setValue(this.nums.get('smooth') as HTMLInputElement, String(s.smooth));
    setValue(this.nums.get('prune') as HTMLInputElement, String(s.prune));
  }

  private partNode(): HTMLElement {
    return el('<div class="frg-ws-item frg-ws-part"><div class="frg-ws-part-top"><span class="frg-ws-item-main"></span><span class="frg-ws-item-meta"></span></div>' +
      `<div class="frg-ws-part-sel"><select class="cv-input frg-ws-sel" data-native data-role="mode" aria-label="Mode">${PART_MODES.map((m) => opt(m, MODE_LABEL[m])).join('')}</select>` +
      '<select class="cv-input frg-ws-sel" data-native data-role="joint" aria-label="Joint"></select></div></div>');
  }

  private paintPart(node: HTMLElement, p: SkinPart): void {
    const s = this.ctl.partState(p);
    setText(q(node, '.frg-ws-item-main'), `${p.mesh} · ${p.kind}`);
    setText(q(node, '.frg-ws-item-meta'), p.vertices.toLocaleString());
    setTitle(node, p.reason ?? '');
    const mode = q<HTMLSelectElement>(node, '[data-role="mode"]');
    const joint = q<HTMLSelectElement>(node, '[data-role="joint"]');
    if (!mode.dataset.l) { mode.dataset.l = '1'; applyLabels(mode); }
    if (joint.dataset.k !== this.jointsKey) {
      joint.dataset.k = this.jointsKey;
      joint.textContent = '';
      joint.add(new Option(t('None'), ''));
      for (const j of this.ctl.joints) joint.add(new Option(j.name, String(j.index)));
    }
    setValue(mode, s.mode);
    setValue(joint, s.joint === null ? '' : String(s.joint));
    setDisabled(joint, s.mode !== 'rigid');
    setClass(node, 'is-edited', this.ctl.overrides.has(p.component));
  }

  private paintReport(): void {
    const r = this.ctl.report;
    setText(this.scoreNum, r ? String(Math.round(r.score)) : '-');
    setText(this.scoreMeta, r ? `${tn(r.poses, '{n} pose', '{n} poses')} ·${r.seconds.toFixed(1)} s` : '');
    this.score.dataset.band = !r ? 'none' : r.score >= 80 ? 'pass' : r.score >= 55 ? 'warn' : 'fail';
    patchList(this.cards, r?.sections ?? [], {
      key: (s) => s.id,
      create: () => {
        const slots = Array.from({ length: WORST_SLOTS }, (_, i) => `<button type="button" class="frg-ws-worst-item" data-at="${i}" hidden></button>`).join('');
        return el(`<div class="frg-ws-rcard"><div class="frg-ws-rcard-head"><span class="frg-ws-badge"></span><span class="frg-ws-rcard-title"></span><span class="frg-ws-item-meta frg-ws-rcard-val"></span></div><div class="frg-ws-rcard-detail"></div><div class="frg-ws-worst">${slots}</div></div>`);
      },
      update: (node, s: ReportSection) => {
        node.dataset.status = s.status;
        setText(q(node, '.frg-ws-badge'), t(s.status === 'pass' ? 'Pass' : s.status === 'warn' ? 'Warn' : 'Fail'));
        setText(q(node, '.frg-ws-rcard-title'), s.title);
        setText(q(node, '.frg-ws-rcard-val'), typeof s.value === 'number' ? String(Math.round(s.value * 1000) / 1000) : String(s.value));
        setText(q(node, '.frg-ws-rcard-detail'), s.detail);
        const buttons = node.querySelectorAll<HTMLButtonElement>('.frg-ws-worst-item');
        buttons.forEach((b, i) => {
          const w = s.worst[i];
          setHidden(b, !w);
          if (!w) return;
          const jn = w.joint !== undefined && w.joint !== null ? ` · ${this.ctl.jointName(w.joint)}` : '';
          setText(b, `${t('Vertex')} ${w.vertex}${jn} · ${Math.round(w.value * 1000) / 1000}`);
        });
        setHidden(q(node, '.frg-ws-worst'), s.worst.length === 0);
      },
    });
    setHidden(this.score, !r);
    setHidden(this.reportNote, !!r);
    setText(this.reportNote, this.ctl.reporting ? t('Running report') : this.ctl.bound ? t('Run the report to score this skin') : t('Bind the skin to get a report'));
    for (const [id, b] of this.modes) { const on = id === this.ctl.reportMode; setClass(b, 'is-on', on); b.setAttribute('aria-pressed', on ? 'true' : 'false'); }
    setDisabled(this.runBtn, !this.ctl.bound || this.ctl.reporting);
    for (const b of this.modes.values()) setDisabled(b, this.ctl.reporting);
  }

  private paint(): void {
    const c = this.ctl;
    setHidden(this.subSkin, c.painting);
    setHidden(this.subPaint, !c.painting);
    if (c.painting) return;
    const key = c.joints.map((j) => j.name).join('|');
    if (key !== this.jointsKey) this.jointsKey = key;
    this.paintSettings();
    patchList(this.parts, c.parts, { key: (p) => String(p.component), create: () => this.partNode(), update: (n, p) => this.paintPart(n, p) });
    setText(this.partsCount, c.parts.length ? String(c.parts.length) : '');
    setHidden(this.partsNote, c.parts.length > 0);
    setText(this.partsNote, !c.rig.hasMesh ? t('Import a character first') : !c.ready ? t('Build a skeleton first') : t('No parts found'));
    const lock = !c.ready || c.binding || c.rig.busy;
    setDisabled(this.bindBtn, lock);
    for (const n of [this.method, this.maxInf, ...this.nums.values()]) setDisabled(n, c.binding);
    setText(this.bindLabel, c.binding ? t('Binding') : c.bound ? t('Bind again') : t('Bind'));
    setClass(this.prog, 'is-run', c.binding);
    const r = c.bindResult;
    const lines = c.binding
      ? [`${t('Binding')} · ${t(METHOD_LABEL[c.settings.method])}`]
      : r ? [`${t('Bound')} · ${t(METHOD_LABEL[r.method as BindMethod] ?? r.method)} · ${r.seconds.toFixed(1)} s`, ...(r.warnings ?? [])] : [c.bound ? t('Skin is bound') : c.ready ? t('Choose settings and bind') : ''];
    setText(this.status, lines.join('\n'));
    this.paintReport();
  }
}
