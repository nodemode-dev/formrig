import './motion.css';
import { el, patchList, q, setClass, setDisabled, setHidden, setText, setTitle, setValue } from '../../ui/dom';
import { onLanguage, t, tn } from '../../ui/i18n';
import { applyLabels, opt, row } from '../skin/labels';
import type { MotionController } from './controller';
import { chainValue, JIGGLE_PRESETS, PARAM_SPECS, type ParamId, type SpringChain } from './types';

interface Pair { value: string; label: string }

const short = (name: string): string => name.replace(/^[^:]+:/, '');

function fill(select: HTMLSelectElement, items: Pair[], key: string): void {
  if (select.dataset.k === key) return;
  select.dataset.k = key;
  const keepValue = select.value;
  select.textContent = '';
  for (const it of items) select.add(new Option(it.label, it.value));
  if (items.some((i) => i.value === keepValue)) select.value = keepValue;
}

const num = (v: number, d: number): string => v.toFixed(d);

export class MotionPane {
  private readonly rootEl: HTMLElement;
  private readonly count: HTMLElement;
  private readonly note: HTMLElement;
  private readonly previewBtn: HTMLButtonElement;
  private readonly showBtn: HTMLButtonElement;
  private readonly resetBtn: HTMLButtonElement;
  private readonly autoBtn: HTMLButtonElement;
  private readonly colCount: HTMLElement;
  private readonly colList: HTMLElement;
  private readonly colNote: HTMLElement;
  private readonly root: HTMLSelectElement;
  private readonly tip: HTMLSelectElement;
  private readonly name: HTMLInputElement;
  private readonly addJoints: HTMLButtonElement;
  private readonly mesh: HTMLSelectElement;
  private readonly part: HTMLSelectElement;
  private readonly segs: HTMLInputElement;
  private readonly addPart: HTMLButtonElement;
  private readonly chainCount: HTMLElement;
  private readonly chainList: HTMLElement;
  private readonly chainNote: HTMLElement;
  private readonly status: HTMLElement;
  private readonly gridCount: HTMLElement;
  private readonly cols: HTMLInputElement;
  private readonly rows: HTMLInputElement;
  private readonly loop: HTMLButtonElement;
  private readonly addGrid: HTMLButtonElement;
  private readonly gridList: HTMLElement;
  private readonly gridNote: HTMLElement;
  private readonly fitList: HTMLElement;
  private readonly fitNote: HTMLElement;
  private readonly fitWarn: HTMLElement;
  private readonly gridWarn: HTMLElement;
  private readonly jigCount: HTMLElement;
  private readonly jJoint: HTMLSelectElement;
  private readonly jPreset: HTMLSelectElement;
  private readonly addJiggle: HTMLButtonElement;
  private readonly jigList: HTMLElement;
  private readonly jigNote: HTMLElement;
  private readonly budgetBtn: HTMLButtonElement;
  private readonly budgetText: HTMLElement;

  constructor(host: HTMLElement, private readonly motion: MotionController) {
    host.insertAdjacentHTML('beforeend',
      '<div class="frg-ws-mot">' +
      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="Secondary motion"></span><span class="frg-ws-item-meta" data-count></span></div>' +
      '<div class="frg-ws-mot-note" data-note></div>' +
      '<div class="frg-ws-mot-trio">' +
      '<button type="button" class="frg-ws-toggle" data-act="preview" aria-pressed="false" data-t="Live preview"></button>' +
      '<button type="button" class="frg-ws-toggle" data-act="show" aria-pressed="false" data-t="Show colliders"></button>' +
      '<button type="button" class="frg-ws-mini" data-act="reset" data-t="Reset"></button></div>' +

      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="Colliders"></span><span class="frg-ws-item-meta" data-col-count></span></div>' +
      '<button type="button" class="frg-ws-act frg-ws-wide" data-act="auto"><span data-t="Auto colliders"></span></button>' +
      '<div class="frg-ws-dwrap"><div class="frg-ws-list frg-ws-dlist" data-list="col"></div><div class="frg-ws-note frg-ws-dnote" data-note-col></div></div>' +

      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="Chains"></span><span class="frg-ws-item-meta" data-chain-count></span></div>' +
      '<div class="frg-ws-block">' +
      row('Root', '<select class="cv-input frg-ws-dsel" data-native data-sel="root" aria-label="Root"></select>') +
      row('Tip', '<select class="cv-input frg-ws-dsel" data-native data-sel="tip" aria-label="Tip"></select>') +
      row('Name', '<input type="text" class="cv-input frg-ws-text" data-in="name" spellcheck="false" autocomplete="off" aria-label="Name">') +
      '</div>' +
      '<button type="button" class="frg-ws-act frg-ws-wide" data-act="add-joints"><span data-t="Add chain from joints"></span></button>' +
      '<div class="frg-ws-block">' +
      row('Mesh', '<select class="cv-input frg-ws-dsel" data-native data-sel="mesh" aria-label="Mesh"></select>') +
      row('Part', '<select class="cv-input frg-ws-dsel" data-native data-sel="part" aria-label="Part"></select>') +
      row('Joints', '<input type="number" class="cv-input frg-ws-num" data-in="segs" min="2" max="16" step="1" value="5" aria-label="Joints">') +
      '</div>' +
      '<button type="button" class="frg-ws-act frg-ws-wide" data-act="add-part"><span data-t="Add chain from part"></span></button>' +
      '<div class="frg-ws-dwrap"><div class="frg-ws-list frg-ws-dlist frg-ws-mot-chains" data-list="chain"></div><div class="frg-ws-note frg-ws-dnote" data-note-chain></div></div>' +
      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="Cloth grids"></span><span class="frg-ws-item-meta" data-grid-count></span></div>' +
      '<div class="frg-ws-mot-hint" data-t="Uses the mesh and part chosen above. Each column becomes one chain, linked sideways to its neighbours."></div>' +
      '<div class="frg-ws-block">' +
      row('Columns', '<input type="number" class="cv-input frg-ws-num" data-in="cols" min="3" max="48" step="1" value="12" aria-label="Columns">') +
      row('Rows', '<input type="number" class="cv-input frg-ws-num" data-in="rows" min="2" max="24" step="1" value="5" aria-label="Rows">') +
      row('Loop around', '<button type="button" class="frg-ws-toggle" data-act="loop" aria-pressed="true" data-t="Loop"></button>') +
      '</div>' +
      '<button type="button" class="frg-ws-act frg-ws-wide" data-act="add-grid"><span data-t="Add grid from part"></span></button>' +
      '<div class="frg-ws-dwrap frg-ws-mot-fixed"><div class="frg-ws-list frg-ws-dlist" data-list="grid"></div><div class="frg-ws-note frg-ws-dnote" data-note-grid></div></div>' +
      '<div class="frg-ws-dwrap frg-ws-mot-fixed"><div class="frg-ws-list frg-ws-dlist" data-list="fit"></div><div class="frg-ws-note frg-ws-dnote" data-note-fit></div></div>' +
      '<div class="frg-ws-mot-hint" data-fit-warn></div>' +
      '<div class="frg-ws-mot-hint is-warn frg-ws-mot-gridwarn" data-grid-warn></div>' +

      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="Jiggle bones"></span><span class="frg-ws-item-meta" data-jig-count></span></div>' +
      '<div class="frg-ws-block">' +
      row('Joint', '<select class="cv-input frg-ws-dsel" data-native data-sel="jjoint" aria-label="Joint"></select>') +
      row('Preset', `<select class="cv-input frg-ws-dsel" data-native data-sel="jpreset" aria-label="Preset">${JIGGLE_PRESETS.map(([v, l]) => opt(v, l)).join('')}</select>`) +
      '</div>' +
      '<button type="button" class="frg-ws-act frg-ws-wide" data-act="add-jiggle"><span data-t="Add jiggle bone"></span></button>' +
      '<div class="frg-ws-dwrap frg-ws-mot-fixed"><div class="frg-ws-list frg-ws-dlist" data-list="jiggle"></div><div class="frg-ws-note frg-ws-dnote" data-note-jiggle></div></div>' +

      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="VRChat limits"></span><button type="button" class="frg-ws-mini" data-act="budget" data-t="Check"></button></div>' +
      '<div class="frg-ws-mot-hint" data-budget></div>' +
      '<div class="frg-ws-mot-status"></div>' +
      '</div>');
    this.rootEl = q(host, '.frg-ws-mot');
    this.count = q(this.rootEl, '[data-count]');
    this.note = q(this.rootEl, '[data-note]');
    this.previewBtn = q(this.rootEl, '[data-act="preview"]');
    this.showBtn = q(this.rootEl, '[data-act="show"]');
    this.resetBtn = q(this.rootEl, '[data-act="reset"]');
    this.autoBtn = q(this.rootEl, '[data-act="auto"]');
    this.colCount = q(this.rootEl, '[data-col-count]');
    this.colList = q(this.rootEl, '[data-list="col"]');
    this.colNote = q(this.rootEl, '[data-note-col]');
    this.root = q(this.rootEl, '[data-sel="root"]');
    this.tip = q(this.rootEl, '[data-sel="tip"]');
    this.name = q(this.rootEl, '[data-in="name"]');
    this.addJoints = q(this.rootEl, '[data-act="add-joints"]');
    this.mesh = q(this.rootEl, '[data-sel="mesh"]');
    this.part = q(this.rootEl, '[data-sel="part"]');
    this.segs = q(this.rootEl, '[data-in="segs"]');
    this.addPart = q(this.rootEl, '[data-act="add-part"]');
    this.chainCount = q(this.rootEl, '[data-chain-count]');
    this.chainList = q(this.rootEl, '[data-list="chain"]');
    this.chainNote = q(this.rootEl, '[data-note-chain]');
    this.status = q(this.rootEl, '.frg-ws-mot-status');
    this.gridCount = q(this.rootEl, '[data-grid-count]');
    this.cols = q(this.rootEl, '[data-in="cols"]');
    this.rows = q(this.rootEl, '[data-in="rows"]');
    this.loop = q(this.rootEl, '[data-act="loop"]');
    this.addGrid = q(this.rootEl, '[data-act="add-grid"]');
    this.gridList = q(this.rootEl, '[data-list="grid"]');
    this.gridNote = q(this.rootEl, '[data-note-grid]');
    this.fitList = q(this.rootEl, '[data-list="fit"]');
    this.fitNote = q(this.rootEl, '[data-note-fit]');
    this.fitWarn = q(this.rootEl, '[data-fit-warn]');
    this.gridWarn = q(this.rootEl, '[data-grid-warn]');
    this.jigCount = q(this.rootEl, '[data-jig-count]');
    this.jJoint = q(this.rootEl, '[data-sel="jjoint"]');
    this.jPreset = q(this.rootEl, '[data-sel="jpreset"]');
    this.addJiggle = q(this.rootEl, '[data-act="add-jiggle"]');
    this.jigList = q(this.rootEl, '[data-list="jiggle"]');
    this.jigNote = q(this.rootEl, '[data-note-jiggle]');
    this.budgetBtn = q(this.rootEl, '[data-act="budget"]');
    this.budgetText = q(this.rootEl, '[data-budget]');

    this.loop.addEventListener('click', () => { const on = this.loop.getAttribute('aria-pressed') !== 'true'; this.loop.setAttribute('aria-pressed', String(on)); setClass(this.loop, 'is-on', on); });
    setClass(this.loop, 'is-on', true);
    this.addGrid.addEventListener('click', () => { void this.onAddGrid(); });
    this.addJiggle.addEventListener('click', () => { if (this.jJoint.value) void motion.addJiggle(this.jJoint.value, this.jPreset.value); });
    this.budgetBtn.addEventListener('click', () => { void motion.checkBudget(); });
    this.gridList.addEventListener('click', (e) => {
      const key = (e.target as HTMLElement).closest<HTMLElement>('.frg-ws-item')?.dataset.key;
      const act = (e.target as HTMLElement).closest<HTMLElement>('[data-act]')?.dataset.act;
      if (!key || !act) return;
      if (act === 'grid-rm') void motion.removeGrid(key);
      else if (act === 'grid-fit') void motion.fitGrid(key, false);
      else if (act === 'grid-apply') void motion.fitGrid(key, true);
    });
    this.jigList.addEventListener('click', (e) => {
      const key = (e.target as HTMLElement).closest<HTMLElement>('.frg-ws-item')?.dataset.key;
      if ((e.target as HTMLElement).closest('[data-act="jig-rm"]') && key) void motion.removeJiggle(key);
    });

    this.previewBtn.addEventListener('click', () => motion.setPreview(!motion.preview));
    this.showBtn.addEventListener('click', () => motion.setShowColliders(!motion.showColliders));
    this.resetBtn.addEventListener('click', () => { void motion.reset(); });
    this.autoBtn.addEventListener('click', () => { void motion.autoColliders(); });
    this.addJoints.addEventListener('click', () => { void this.onAddJoints(); });
    this.addPart.addEventListener('click', () => { void this.onAddPart(); });
    this.mesh.addEventListener('change', () => this.paint());
    this.colList.addEventListener('click', (e) => {
      const key = (e.target as HTMLElement).closest<HTMLElement>('.frg-ws-item')?.dataset.key;
      if ((e.target as HTMLElement).closest('[data-act="col-rm"]') && key) void motion.removeCollider(key);
    });
    this.chainList.addEventListener('input', (e) => this.onSlide(e, false));
    this.chainList.addEventListener('change', (e) => this.onSlide(e, true));
    this.chainList.addEventListener('click', (e) => {
      const key = (e.target as HTMLElement).closest<HTMLElement>('.frg-ws-item')?.dataset.key;
      if ((e.target as HTMLElement).closest('[data-act="chain-rm"]') && key) void motion.removeChain(key);
    });

    motion.onChange(() => this.paint());
    onLanguage(() => { applyLabels(host); this.paint(); });
    applyLabels(host);
    this.paint();
  }

  private async onAddJoints(): Promise<void> {
    if (!this.root.value) return;
    if (await this.motion.addChain(this.root.value, this.tip.value, this.name.value.trim())) this.name.value = '';
  }

  private async onAddPart(): Promise<void> {
    const mesh = Number(this.mesh.value);
    const component = Number(this.part.value);
    const n = Math.min(16, Math.max(2, Math.round(Number(this.segs.value) || 5)));
    if (!Number.isFinite(mesh) || !Number.isFinite(component) || !this.part.value) return;
    await this.motion.addChainFromPart(mesh, component, n);
  }

  private async onAddGrid(): Promise<void> {
    const mesh = Number(this.mesh.value);
    const component = Number(this.part.value);
    if (!Number.isFinite(mesh) || !Number.isFinite(component) || !this.part.value) return;
    const cols = Math.min(48, Math.max(3, Math.round(this.cols.valueAsNumber || 12)));
    const rows = Math.min(24, Math.max(2, Math.round(this.rows.valueAsNumber || 5)));
    await this.motion.addGridFromPart(mesh, component, cols, rows, this.loop.getAttribute('aria-pressed') === 'true');
  }

  private onSlide(e: Event, commit: boolean): void {
    const r = e.target as HTMLInputElement;
    if (r.type !== 'range') return;
    const rowEl = r.closest<HTMLElement>('[data-p]');
    const key = r.closest<HTMLElement>('.frg-ws-item')?.dataset.key;
    const id = rowEl?.dataset.p as ParamId | undefined;
    const spec = PARAM_SPECS.find((s) => s.id === id);
    if (!rowEl || !key || !id || !spec) return;
    setText(q(rowEl, '.frg-ws-out'), num(Number(r.value), spec.digits));
    if (commit) void this.motion.setChain(key, id, Number(r.value));
  }

  private paintChain(node: HTMLElement, c: SpringChain, off: boolean): void {
    setText(q(node, '.frg-ws-item-main'), c.name);
    setText(q(node, '[data-n]'), `${c.joints.length}`);
    setTitle(node, c.joints.map((j) => short(j.joint)).join(' > '));
    setText(q(node, '[data-act="chain-rm"]'), t('Remove'));
    for (const spec of PARAM_SPECS) {
      const rowEl = q(node, `[data-p="${spec.id}"]`);
      setText(q(rowEl, '.frg-ws-k'), t(spec.label));
      const r = q<HTMLInputElement>(rowEl, 'input');
      const v = chainValue(c, spec.id);
      setValue(r, String(v));
      if (document.activeElement !== r) setText(q(rowEl, '.frg-ws-out'), num(v, spec.digits));
      setDisabled(r, off);
    }
  }

  private chainNode(): HTMLElement {
    const rows = PARAM_SPECS.map((s) => `<label class="frg-ws-kv frg-ws-rng" data-p="${s.id}"><span class="frg-ws-k"></span><input type="range" class="frg-ws-range" min="${s.min}" max="${s.max}" step="${s.step}" aria-label="${s.label}"><span class="frg-ws-item-meta frg-ws-out"></span></label>`).join('');
    return el('<div class="frg-ws-item frg-ws-corr"><div class="frg-ws-part-top"><span class="frg-ws-item-main"></span><span class="frg-ws-item-meta" data-n></span><button type="button" class="frg-ws-mini" data-act="chain-rm"></button></div>' + rows + '</div>');
  }

  private paintExtras(ready: boolean, busy: boolean, hasPart: boolean, joints: Pair[]): void {
    const m = this.motion;
    const grids = ready ? m.state.grids : [];
    const gridOk = m.has('spring.grid.from_part');
    setText(this.gridCount, grids.length ? String(grids.length) : '');
    for (const n of [this.cols, this.rows, this.loop]) setDisabled(n, !ready || busy || !gridOk);
    setDisabled(this.addGrid, !ready || busy || !gridOk || !hasPart);
    patchList(this.gridList, grids, {
      key: (g) => g.name,
      create: () => el('<div class="frg-ws-item"><span class="frg-ws-item-main"></span><span class="frg-ws-item-meta" data-links></span><button type="button" class="frg-ws-mini" data-act="grid-fit"></button><button type="button" class="frg-ws-mini" data-act="grid-apply"></button><button type="button" class="frg-ws-mini" data-act="grid-rm"></button></div>'),
      update: (node, g) => {
        setText(q(node, '.frg-ws-item-main'), g.name);
        setText(q(node, '[data-links]'), tn(g.links, '{n} link', '{n} links'));
        setTitle(node, `${tn(g.chains.length, '{n} chain', '{n} chains')} · ${tn(g.links, '{n} link', '{n} links')}`);
        setText(q(node, '[data-act="grid-fit"]'), t('Check'));
        setText(q(node, '[data-act="grid-apply"]'), t('Apply'));
        setText(q(node, '[data-act="grid-rm"]'), t('Remove'));
        for (const b of node.querySelectorAll<HTMLButtonElement>('button')) setDisabled(b, busy || (b.dataset.act !== 'grid-rm' && !m.has('spring.grid.fit')));
      },
    });
    setHidden(this.gridNote, grids.length > 0);
    setText(this.gridNote, t('No grids yet'));
    const fit = m.fit;
    patchList(this.fitList, fit?.columns ?? [], {
      key: (c) => c.name,
      create: () => el('<div class="frg-ws-item"><span class="frg-ws-item-main"></span><span class="frg-ws-item-meta"></span></div>'),
      update: (node, c) => {
        setText(q(node, '.frg-ws-item-main'), c.name);
        setText(q(node, '.frg-ws-item-meta'), `${c.percent.toFixed(1)} %`);
        setClass(node, 'is-warn', c.flagged);
      },
    });
    setHidden(this.fitNote, (fit?.columns.length ?? 0) > 0);
    setText(this.fitNote, t('Check a grid to see how far each chain strays'));
    setText(this.fitWarn, fit?.warning ? t('Sideways links are not kept in VRM files. Each column becomes its own chain.') : '');
    setText(this.gridWarn, ready ? m.gridWarnings.join('\n') : '');

    const jiggle = ready ? m.state.jiggle : [];
    const jigOk = m.has('spring.jiggle.add');
    setText(this.jigCount, jiggle.length ? String(jiggle.length) : '');
    fill(this.jJoint, joints, joints.map((j) => j.value).join('|'));
    for (const n of [this.jJoint, this.jPreset]) setDisabled(n, !ready || busy || !jigOk);
    setDisabled(this.addJiggle, !ready || busy || !jigOk || !this.jJoint.value);
    patchList(this.jigList, jiggle, {
      key: (j) => j.name,
      create: () => el('<div class="frg-ws-item"><span class="frg-ws-item-main"></span><span class="frg-ws-item-meta"></span><button type="button" class="frg-ws-mini" data-act="jig-rm"></button></div>'),
      update: (node, j) => {
        setText(q(node, '.frg-ws-item-main'), j.name);
        const label = JIGGLE_PRESETS.find(([v]) => v === j.preset)?.[1];
        setText(q(node, '.frg-ws-item-meta'), label ? t(label) : short(j.joint));
        setText(q(node, '[data-act="jig-rm"]'), t('Remove'));
        setDisabled(q<HTMLButtonElement>(node, '[data-act="jig-rm"]'), busy);
      },
    });
    setHidden(this.jigNote, jiggle.length > 0);
    setText(this.jigNote, t('No jiggle bones yet'));

    setDisabled(this.budgetBtn, !ready || busy || !m.has('spring.physbones'));
    const b = m.budget;
    setText(this.budgetText, !b ? '' : b.ok ? `${t('Within the limits')} · ${b.transforms} / 128 ${t('joints')} · ${b.colliders} / 4 ${t('colliders')}` : `${t('Over the limits')}: ${b.over.join(', ')}`);
    setClass(this.budgetText, 'is-warn', !!b && !b.ok);
  }

  private paint(): void {
    const m = this.motion;
    const ready = m.available && m.hasSkeleton;
    const busy = m.working > 0;
    this.rootEl.dataset.off = ready ? '0' : '1';
    setText(this.count, ready ? `${m.state.springs.length}` : '');
    setText(this.note, !m.available ? t('Secondary motion is not available in this engine') : !m.hasSkeleton ? t('Import a character with a skeleton first') : m.state.springs.length === 0 ? t('Add a chain from joints or from a part, then play a clip') : t('Hair, tails and cloth follow the body while a clip plays or you pose'));
    setClass(this.previewBtn, 'is-on', m.preview);
    this.previewBtn.setAttribute('aria-pressed', m.preview ? 'true' : 'false');
    setClass(this.showBtn, 'is-on', m.showColliders);
    this.showBtn.setAttribute('aria-pressed', m.showColliders ? 'true' : 'false');
    setDisabled(this.previewBtn, !ready);
    setDisabled(this.showBtn, !ready);
    setDisabled(this.resetBtn, !ready || m.state.springs.length === 0);
    setDisabled(this.autoBtn, !ready || busy);

    setText(this.colCount, ready ? `${m.state.colliders.length}` : '');
    patchList(this.colList, m.state.colliders, {
      key: (c) => c.name,
      create: () => el('<div class="frg-ws-item"><span class="frg-ws-item-main"></span><span class="frg-ws-item-meta"></span><button type="button" class="frg-ws-mini" data-act="col-rm"></button></div>'),
      update: (node, c) => {
        setText(q(node, '.frg-ws-item-main'), c.name);
        setText(q(node, '.frg-ws-item-meta'), `${t(c.shape.kind === 'sphere' ? 'Sphere' : 'Capsule')} · ${short(c.joint)}`);
        setText(q(node, '[data-act="col-rm"]'), t('Remove'));
        setDisabled(q<HTMLButtonElement>(node, '[data-act="col-rm"]'), busy);
      },
    });
    setHidden(this.colNote, m.state.colliders.length > 0);
    setText(this.colNote, t('No colliders yet'));

    const joints: Pair[] = m.joints.map((j) => ({ value: j.name, label: short(j.name) }));
    fill(this.root, joints, joints.map((j) => j.value).join('|'));
    fill(this.tip, [{ value: '', label: t('Whole chain') }, ...joints], `${t('Whole chain')}|${joints.map((j) => j.value).join('|')}`);
    for (const n of [this.root, this.tip, this.name]) setDisabled(n, !ready || busy);
    setDisabled(this.addJoints, !ready || busy || !this.root.value);

    const meshes: Pair[] = m.meshes.map((x) => ({ value: String(x.index), label: x.name }));
    fill(this.mesh, meshes, meshes.map((x) => `${x.value}:${x.label}`).join('|'));
    const parts = m.parts.filter((p) => String(p.mesh) === this.mesh.value);
    const partItems: Pair[] = parts.map((p) => ({ value: String(p.component), label: `${p.component} · ${p.kind} · ${p.vertices}` }));
    fill(this.part, partItems, `${this.mesh.value}|${partItems.map((x) => x.label).join('|')}`);
    if (!this.part.dataset.picked && partItems.length) {
      const hair = parts.find((p) => /hair|tail|cloth/i.test(p.kind));
      if (hair) { this.part.value = String(hair.component); this.part.dataset.picked = '1'; }
    }
    for (const n of [this.mesh, this.part, this.segs]) setDisabled(n, !ready || busy);
    setDisabled(this.addPart, !ready || busy || partItems.length === 0);

    setText(this.chainCount, ready ? `${m.state.springs.length}` : '');
    patchList(this.chainList, m.state.springs, {
      key: (c) => c.name,
      create: () => this.chainNode(),
      update: (node, c) => this.paintChain(node, c, !ready),
    });
    setHidden(this.chainNote, m.state.springs.length > 0);
    setText(this.chainNote, t('No chains yet'));
    this.paintExtras(ready, busy, partItems.length > 0, joints);
    setText(this.status, m.note);
  }
}
