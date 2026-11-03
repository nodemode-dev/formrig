import { el, patchList, q, setClass, setDisabled, setHidden, setText, setTitle, setValue } from '../../../ui/dom';
import { promptName } from '../../../ui/dialogs';
import { onLanguage, t } from '../../../ui/i18n';
import { applyLabels, opt, row } from '../../skin/labels';
import type { ShapesController } from './controller';
import { ARKIT_COUNT, GROUP_LABEL, GROUP_ORDER, groupOf, rankOf, type GroupId } from './groups';
import { keyOf } from './preview';
import { BRUSH_KINDS, FALLOFFS, LOOKS, TONGUES, type BrushKind, type ExprRec, type Falloff, type MorphEntry } from './types';
import './shapes.css';

type Item = { kind: 'group'; id: GroupId; count: number } | { kind: 'shape'; entry: MorphEntry; id: GroupId };

const BRUSH_LABEL: Record<BrushKind, string> = { grab: 'Grab', push: 'Push', smooth: 'Smooth', erase: 'Erase', inflate: 'Inflate' };
const FALLOFF_LABEL: Record<string, string> = { smooth: 'Smooth', linear: 'Linear', sharp: 'Sharp', constant: 'Constant' };
const QA_SLOTS = 6;
const GEN_SLOTS = 10;
const num = (v: number, d = 2): string => String(Math.round(v * 10 ** d) / 10 ** d);

function fill(select: HTMLSelectElement, items: Array<{ value: string; label: string }>, key: string): void {
  if (select.dataset.k === key) return;
  select.dataset.k = key;
  const keep = select.value;
  select.textContent = '';
  for (const it of items) select.add(new Option(it.label, it.value));
  if (items.some((i) => i.value === keep)) select.value = keep;
}

export class ShapesPane {
  private readonly rootEl: HTMLElement;
  private readonly count: HTMLElement;
  private readonly set: HTMLSelectElement;
  private readonly profile: HTMLSelectElement;
  private readonly replace: HTMLButtonElement;
  private readonly rotate: HTMLButtonElement;
  private readonly gen: HTMLButtonElement;
  private readonly prog: HTMLElement;
  private readonly meshSel: HTMLSelectElement;
  private readonly filter: HTMLInputElement;
  private readonly clear: HTMLButtonElement;
  private readonly list: HTMLElement;
  private readonly listNote: HTMLElement;
  private readonly selName: HTMLElement;
  private readonly scaleIn: HTMLInputElement;
  private readonly smoothIn: HTMLInputElement;
  private readonly acts = new Map<string, HTMLButtonElement>();
  private readonly brushBtns = new Map<BrushKind, HTMLButtonElement>();
  private readonly radius: HTMLInputElement;
  private readonly strength: HTMLInputElement;
  private readonly falloff: HTMLSelectElement;
  private readonly mirrorBtn: HTMLButtonElement;
  private readonly sculptBtn: HTMLButtonElement;
  private readonly exprList: HTMLElement;
  private readonly exprNote: HTMLElement;
  private readonly exName: HTMLInputElement;
  private readonly exMorph: HTMLSelectElement;
  private readonly exWeight: HTMLInputElement;
  private readonly exRows: HTMLElement;
  private readonly exRowsNote: HTMLElement;
  private readonly exBinary: HTMLButtonElement;
  private readonly qaList: HTMLElement;
  private readonly qaNote: HTMLElement;
  private readonly qaSummary: HTMLElement;
  private readonly status: HTMLElement;
  private readonly tongue: HTMLSelectElement;
  private readonly look: HTMLSelectElement;
  private readonly lookDeg: HTMLInputElement;
  private readonly jawIn: HTMLInputElement;
  private readonly genCard: HTMLElement;
  private readonly genReason: HTMLElement;
  private draft: ExprRec | null = null;
  private draftOf: string | null = null;
  private query = '';
  private items: Item[] = [];
  private itemsKey = '';
  private blank = 0;

  constructor(host: HTMLElement, private readonly ctl: ShapesController) {
    const num2 = (id: string, label: string, min: number, max: number, step: number, val: string): string =>
      row(label, `<input type="number" class="cv-input frg-ws-num" data-in="${id}" min="${min}" max="${max}" step="${step}" value="${val}" aria-label="${label}">`);
    const slider = (id: string, label: string, min: number, max: number, step: number): string =>
      row(label, `<span class="frg-ws-slide"><input type="range" data-rng="${id}" min="${min}" max="${max}" step="${step}" aria-label="${label}"><span class="frg-ws-item-meta frg-ws-val" data-val="${id}"></span></span>`);
    host.insertAdjacentHTML('beforeend',
      '<div class="frg-fs">' +
      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="Face shapes"></span><span class="frg-ws-item-meta" data-n></span></div>' +
      '<div class="frg-ws-block">' +
      row('Set', `<select class="cv-input frg-ws-dsel" data-native data-sel="set" aria-label="Set">${opt('arkit', 'ARKit 52')}${opt('all', 'All shapes')}</select>`) +
      row('Profile', `<select class="cv-input frg-ws-dsel" data-native data-sel="profile" aria-label="Profile">${opt('shapes', 'Shapes')}${opt('hybrid', 'Hybrid')}</select>`) +
      row('Replace existing', '<button type="button" class="frg-ws-toggle" data-act="replace" aria-pressed="false" data-t="Replace"></button>') +
      row('Jaw angle limit (deg)', '<input type="number" class="cv-input frg-ws-num" data-in="jaw" min="10" max="60" step="1" value="40" aria-label="Jaw angle limit (deg)">') +
      row('Lower face follows the jaw', '<button type="button" class="frg-ws-toggle is-on" data-act="rotate" aria-pressed="true" data-t="Turn with the jaw"></button>') +
      row('Tongue', `<select class="cv-input frg-ws-dsel" data-native data-sel="tongue" aria-label="Tongue">${TONGUES.map(([v, l]) => opt(v, l)).join('')}</select>`) +
      row('Eye look', `<select class="cv-input frg-ws-dsel" data-native data-sel="look" aria-label="Eye look">${LOOKS.map(([v, l]) => opt(v, l)).join('')}</select>`) +
      row('Look angle (deg)', '<input type="number" class="cv-input frg-ws-num" data-in="lookdeg" min="5" max="23" step="1" value="20" aria-label="Look angle (deg)">') +
      '</div>' +
      '<button type="button" class="frg-ws-act is-primary frg-ws-wide" data-act="gen"><span data-t="Generate shapes"></span></button>' +
      '<div class="frg-ws-prog"></div>' +
      `<div class="frg-ws-block frg-fs-qa is-gen" data-gen-card>${'<span class="frg-ws-k"></span><span class="frg-ws-v"></span>'.repeat(GEN_SLOTS)}</div>` +
      '<div class="frg-ws-note frg-fs-reason"></div>' +

      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="Shapes"></span><select class="cv-input frg-ws-dsel frg-fs-mesh" data-native data-sel="mesh" aria-label="Mesh"></select></div>' +
      '<div class="frg-fs-bar"><div class="frg-ws-filter"><input type="text" class="frg-ws-filter-input" data-filter spellcheck="false" autocomplete="off"></div>' +
      '<button type="button" class="frg-ws-mini" data-act="clear"><span data-t="Clear weights"></span></button></div>' +
      '<div class="frg-fs-listwrap"><div class="frg-ws-list frg-fs-list" data-list="shapes"></div><div class="frg-ws-note frg-fs-note" data-note="shapes"></div></div>' +

      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="Edit shape"></span><span class="frg-ws-item-meta frg-fs-sel" data-sel-name></span></div>' +
      '<div class="frg-ws-block">' +
      `<div class="frg-fs-line">${num2('scale', 'Scale factor', 0, 4, 0.05, '1')}<button type="button" class="frg-ws-mini" data-act="scale"><span data-t="Scale"></span></button></div>` +
      `<div class="frg-fs-line">${num2('smooth', 'Passes', 1, 20, 1, '2')}<button type="button" class="frg-ws-mini" data-act="smooth"><span data-t="Smooth"></span></button></div>` +
      '</div>' +
      '<div class="frg-fs-grid">' +
      ['mirror-lr:Mirror left to right', 'mirror-rl:Mirror right to left', 'reset:Reset', 'rename:Rename', 'duplicate:Duplicate', 'remove:Remove']
        .map((s) => { const [id, label] = s.split(':'); return `<button type="button" class="frg-ws-mini" data-act="${id}"><span data-t="${label}"></span></button>`; }).join('') +
      '</div>' +

      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="Sculpt"></span></div>' +
      '<button type="button" class="frg-ws-toggle frg-ws-wide" data-act="sculpt" aria-pressed="false"><span data-t="Sculpt in the viewport"></span></button>' +
      `<div class="frg-ws-seg frg-fs-brushes">${BRUSH_KINDS.map((k) => `<button type="button" class="frg-ws-segbtn" data-brush="${k}" data-t="${BRUSH_LABEL[k]}"></button>`).join('')}</div>` +
      '<div class="frg-ws-block">' +
      slider('radius', 'Radius', 4, 400, 1) + slider('strength', 'Strength', 0.05, 1, 0.05) +
      row('Falloff', `<select class="cv-input frg-ws-dsel" data-native data-sel="falloff" aria-label="Falloff">${FALLOFFS.map((f) => opt(f, FALLOFF_LABEL[f] ?? f)).join('')}</select>`) +
      row('Mirror strokes', '<button type="button" class="frg-ws-toggle" data-act="bmirror" aria-pressed="false" data-t="Mirror"></button>') +
      '</div>' +

      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="Expressions"></span></div>' +
      '<div class="frg-fs-listwrap is-mid"><div class="frg-ws-list frg-fs-list" data-list="expr"></div><div class="frg-ws-note frg-fs-note" data-note="expr"></div></div>' +
      '<div class="frg-ws-block frg-fs-editor">' +
      row('Name', '<input type="text" class="cv-input frg-ws-text" data-in="ex-name" spellcheck="false" autocomplete="off" aria-label="Name">') +
      '<div class="frg-fs-listwrap is-mini"><div class="frg-ws-list frg-fs-list" data-list="ex-rows"></div><div class="frg-ws-note frg-fs-note" data-note="ex-rows"></div></div>' +
      `<div class="frg-fs-line"><select class="cv-input frg-ws-dsel frg-fs-pick" data-native data-sel="ex-morph" aria-label="Shape"></select><input type="number" class="cv-input frg-ws-num" data-in="ex-weight" min="-1" max="1" step="0.05" value="1" aria-label="Weight"><button type="button" class="frg-ws-mini" data-act="ex-add"><span data-t="Add"></span></button></div>` +
      '<div class="frg-fs-grid">' +
      ['ex-new:New', 'ex-save:Save', 'ex-binary:Binary', 'ex-bake:Bake to shape', 'ex-remove:Remove']
        .map((s) => { const [id, label] = s.split(':'); return `<button type="button" class="frg-ws-mini" data-act="${id}"${id === 'ex-binary' ? ' aria-pressed="false"' : ''}><span data-t="${label}"></span></button>`; }).join('') +
      '</div></div>' +

      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="Shape check"></span><button type="button" class="frg-ws-mini" data-act="qa"><span data-t="Run check"></span></button></div>' +
      `<div class="frg-ws-block frg-fs-qa" data-qa-summary>${'<span class="frg-ws-k"></span><span class="frg-ws-v"></span>'.repeat(QA_SLOTS)}</div>` +
      '<div class="frg-fs-listwrap is-short"><div class="frg-ws-list frg-fs-list" data-list="qa"></div><div class="frg-ws-note frg-fs-note" data-note="qa"></div></div>' +
      '<div class="frg-ws-deformstatus frg-fs-status"></div>' +
      '</div>');
    this.rootEl = q(host, '.frg-fs');
    this.count = q(host, '[data-n]');
    this.set = q(host, '[data-sel="set"]');
    this.profile = q(host, '[data-sel="profile"]');
    this.replace = q(host, '[data-act="replace"]');
    this.rotate = q(host, '[data-act="rotate"]');
    this.gen = q(host, '[data-act="gen"]');
    this.prog = q(host, '.frg-ws-prog');
    this.meshSel = q(host, '[data-sel="mesh"]');
    this.filter = q(host, '[data-filter]');
    this.clear = q(host, '[data-act="clear"]');
    this.list = q(host, '[data-list="shapes"]');
    this.listNote = q(host, '[data-note="shapes"]');
    this.selName = q(host, '[data-sel-name]');
    this.scaleIn = q(host, '[data-in="scale"]');
    this.smoothIn = q(host, '[data-in="smooth"]');
    host.querySelectorAll<HTMLButtonElement>('[data-act]').forEach((b) => this.acts.set(b.dataset.act ?? '', b));
    host.querySelectorAll<HTMLButtonElement>('[data-brush]').forEach((b) => this.brushBtns.set(b.dataset.brush as BrushKind, b));
    this.radius = q(host, '[data-rng="radius"]');
    this.strength = q(host, '[data-rng="strength"]');
    this.falloff = q(host, '[data-sel="falloff"]');
    this.mirrorBtn = q(host, '[data-act="bmirror"]');
    this.sculptBtn = q(host, '[data-act="sculpt"]');
    this.exprList = q(host, '[data-list="expr"]');
    this.exprNote = q(host, '[data-note="expr"]');
    this.exName = q(host, '[data-in="ex-name"]');
    this.exMorph = q(host, '[data-sel="ex-morph"]');
    this.exWeight = q(host, '[data-in="ex-weight"]');
    this.exRows = q(host, '[data-list="ex-rows"]');
    this.exRowsNote = q(host, '[data-note="ex-rows"]');
    this.exBinary = q(host, '[data-act="ex-binary"]');
    this.qaList = q(host, '[data-list="qa"]');
    this.qaNote = q(host, '[data-note="qa"]');
    this.qaSummary = q(host, '[data-qa-summary]');
    this.status = q(host, '.frg-fs-status');
    this.tongue = q(host, '[data-sel="tongue"]');
    this.look = q(host, '[data-sel="look"]');
    this.lookDeg = q(host, '[data-in="lookdeg"]');
    this.jawIn = q(host, '[data-in="jaw"]');
    this.genCard = q(host, '[data-gen-card]');
    this.genReason = q(host, '.frg-fs-reason');

    this.wire();
    ctl.onChange(() => this.paint());
    onLanguage(() => { applyLabels(host); this.filter.placeholder = t('Filter shapes'); this.itemsKey = ''; this.paint(); });
    applyLabels(host);
    this.filter.placeholder = t('Filter shapes');
    this.paint();
  }

  private wire(): void {
    const c = this.ctl;
    this.replace.addEventListener('click', () => { const on = this.replace.getAttribute('aria-pressed') !== 'true'; this.replace.setAttribute('aria-pressed', String(on)); setClass(this.replace, 'is-on', on); });
    this.rotate.addEventListener('click', () => { const on = this.rotate.getAttribute('aria-pressed') !== 'true'; this.rotate.setAttribute('aria-pressed', String(on)); setClass(this.rotate, 'is-on', on); });
    this.gen.addEventListener('click', () => {
      const deg = (n: HTMLInputElement, d: number): number => (Number.isFinite(n.valueAsNumber) ? n.valueAsNumber : d);
      void c.generate({
        set: this.set.value, profile: this.profile.value, replace: this.replace.getAttribute('aria-pressed') === 'true',
        tongue: this.tongue.value, look: this.look.value, lookDegrees: deg(this.lookDeg, 20), jawMax: deg(this.jawIn, 40),
        rotate: this.rotate.getAttribute('aria-pressed') === 'true',
      });
    });
    this.profile.addEventListener('change', () => this.paint());
    this.look.addEventListener('change', () => this.paint());
    this.meshSel.addEventListener('change', () => c.setMesh(Number(this.meshSel.value)));
    this.filter.addEventListener('input', () => { this.query = this.filter.value.trim().toLowerCase(); this.paintFilter(); });
    this.clear.addEventListener('click', () => { c.preview.clearAll(); this.paintWeights(); });
    this.list.addEventListener('input', (e) => {
      const r = e.target as HTMLInputElement;
      const name = r.closest<HTMLElement>('.frg-ws-item')?.dataset.name;
      if (!name || r.type !== 'range') return;
      c.setWeight(c.mesh, name, Number(r.value));
      setText(r.closest('.frg-ws-item')?.querySelector<HTMLElement>('.frg-ws-val') ?? null, num(Number(r.value)));
      this.paintRowActive(r.closest<HTMLElement>('.frg-ws-item'), Number(r.value));
    });
    this.list.addEventListener('dblclick', (e) => {
      const r = e.target as HTMLInputElement;
      if (r.type !== 'range') return;
      r.value = '0';
      r.dispatchEvent(new Event('input', { bubbles: true }));
    });
    this.list.addEventListener('click', (e) => {
      const node = (e.target as HTMLElement).closest<HTMLElement>('.frg-ws-item');
      if (!node?.dataset.name || (e.target as HTMLElement).closest('input')) return;
      c.select(node.dataset.name === c.selected ? null : node.dataset.name);
    });
    const act = (id: string, fn: () => void): void => { this.acts.get(id)?.addEventListener('click', fn); };
    act('scale', () => { const v = Number(this.scaleIn.value); if (Number.isFinite(v)) void c.scale(v); });
    act('smooth', () => { const v = Math.round(Number(this.smoothIn.value)); if (Number.isFinite(v) && v > 0) void c.smooth(v); });
    act('mirror-lr', () => { void this.mirror('left'); });
    act('mirror-rl', () => { void this.mirror('right'); });
    act('reset', () => { void c.reset(); });
    act('rename', () => { void this.rename(); });
    act('duplicate', () => { void this.duplicate(); });
    act('remove', () => { void c.remove(); });
    act('sculpt', () => c.setSculpt(!c.sculpting));
    act('bmirror', () => c.setBrush({ mirror: !c.brush.mirror }));
    for (const [k, b] of this.brushBtns) b.addEventListener('click', () => c.setBrush({ kind: k }));
    this.radius.addEventListener('input', () => c.setBrush({ radius: Number(this.radius.value) }));
    this.strength.addEventListener('input', () => c.setBrush({ strength: Number(this.strength.value) }));
    this.falloff.addEventListener('change', () => c.setBrush({ falloff: this.falloff.value as Falloff }));

    this.exprList.addEventListener('input', (e) => {
      const r = e.target as HTMLInputElement;
      const name = r.closest<HTMLElement>('.frg-ws-item')?.dataset.name;
      if (!name || r.type !== 'range') return;
      c.preview.setExpr(name, Number(r.value));
      setText(r.closest('.frg-ws-item')?.querySelector<HTMLElement>('.frg-ws-val') ?? null, num(Number(r.value)));
    });
    this.exprList.addEventListener('click', (e) => {
      const node = (e.target as HTMLElement).closest<HTMLElement>('.frg-ws-item');
      if (!node?.dataset.name || (e.target as HTMLElement).closest('input')) return;
      c.selectExpr(node.dataset.name);
    });
    this.exName.addEventListener('input', () => { if (this.draft) this.draft.name = this.exName.value.trim(); });
    this.exRows.addEventListener('change', (e) => {
      const r = e.target as HTMLInputElement;
      const key = r.closest<HTMLElement>('.frg-ws-item')?.dataset.key;
      const m = this.draft?.morphs.find((x) => keyOf(x.mesh, x.name) === key);
      if (m && r.type === 'number' && Number.isFinite(Number(r.value))) m.weight = Math.max(-1, Math.min(1, Number(r.value)));
    });
    this.exRows.addEventListener('click', (e) => {
      const key = (e.target as HTMLElement).closest<HTMLElement>('.frg-ws-item')?.dataset.key;
      if (!key || !(e.target as HTMLElement).closest('[data-act="row-rm"]') || !this.draft) return;
      this.draft.morphs = this.draft.morphs.filter((x) => keyOf(x.mesh, x.name) !== key);
      this.paintDraft();
    });
    act('ex-add', () => {
      const [mesh, ...rest] = this.exMorph.value.split('|');
      const name = rest.join('|');
      if (!name) return;
      if (!this.draft) this.newDraft(this.exName.value.trim() || undefined);
      const d = this.draft as ExprRec;
      const w = Number(this.exWeight.value);
      const have = d.morphs.find((x) => x.mesh === Number(mesh) && x.name === name);
      if (have) have.weight = Number.isFinite(w) ? w : 1;
      else d.morphs.push({ mesh: Number(mesh), name, weight: Number.isFinite(w) ? w : 1 });
      this.paintDraft();
    });
    act('ex-new', () => { c.expr = null; this.newDraft(); this.paint(); });
    act('ex-binary', () => { if (this.draft) { this.draft.binary = !this.draft.binary; this.paintDraft(); } });
    act('ex-save', () => {
      const d = this.draft;
      if (!d || !d.name || d.morphs.length === 0) { c.note = t('Name the expression and add a shape'); c.emit(); return; }
      void c.saveExpression(d).then((ok) => { if (ok) c.expr = d.name; });
    });
    act('ex-remove', () => { const n = c.expr; if (n) void c.removeExpression(n); });
    act('ex-bake', () => { void this.bake(); });
    act('qa', () => { void c.runQa(); });
  }

  private newDraft(name?: string): void {
    this.blank++;
    this.draft = { name: name ?? `custom_${this.blank}`, kind: 'custom', morphs: [], binary: false, rest: {} };
    this.draftOf = null;
    this.exName.value = this.draft.name;
  }

  private async mirror(from: 'left' | 'right'): Promise<void> {
    const name = this.ctl.selected ?? '';
    if (/Left|Right|[_.][LR](?![a-z])/.test(name)) { await this.ctl.mirror(from); return; }
    const to = await promptName(t('Name of the mirrored shape'), `${name}_mirror`, t('Mirror'));
    if (to) await this.ctl.mirror(from, to);
  }

  private async rename(): Promise<void> {
    const s = this.ctl.selected;
    if (!s) return;
    const name = await promptName(t('Rename shape'), s, t('Rename'));
    if (name && name !== s) await this.ctl.rename(name);
  }

  private async duplicate(): Promise<void> {
    const s = this.ctl.selected;
    if (!s) return;
    const name = await promptName(t('Duplicate shape'), `${s}_copy`, t('Duplicate'));
    if (name && name !== s) await this.ctl.duplicate(name);
  }

  private async bake(): Promise<void> {
    const n = this.ctl.expr;
    if (!n) return;
    const name = await promptName(t('Bake expression to a shape'), `ext_${n}`, t('Bake'));
    if (name) await this.ctl.bakeExpression(n, name);
  }

  private buildItems(): Item[] {
    const cur = this.ctl.current;
    if (!cur) return [];
    const by = new Map<GroupId, MorphEntry[]>();
    for (const m of cur.morphs) {
      const g = groupOf(m.name);
      const list = by.get(g) ?? [];
      list.push(m);
      by.set(g, list);
    }
    const out: Item[] = [];
    for (const g of GROUP_ORDER) {
      const list = by.get(g);
      if (!list?.length) continue;
      list.sort((a, b) => rankOf(a.name) - rankOf(b.name) || a.name.localeCompare(b.name));
      out.push({ kind: 'group', id: g, count: list.length });
      for (const entry of list) out.push({ kind: 'shape', entry, id: g });
    }
    return out;
  }

  private paintRowActive(node: HTMLElement | null, value: number): void {
    setClass(node, 'is-live', value !== 0);
  }

  private paintWeights(): void {
    const c = this.ctl;
    for (const node of Array.from(this.list.children) as HTMLElement[]) {
      const name = node.dataset.name;
      if (!name) continue;
      const v = c.weightOf(c.mesh, name);
      setValue(q(node, 'input'), String(v));
      setText(q(node, '.frg-ws-val'), num(v));
      this.paintRowActive(node, v);
    }
    for (const node of Array.from(this.exprList.children) as HTMLElement[]) {
      const v = c.preview.exprs.get(node.dataset.name ?? '') ?? 0;
      setValue(q(node, 'input'), String(v));
      setText(q(node, '.frg-ws-val'), num(v));
    }
  }

  private paintFilter(): void {
    let shown = 0;
    let group: HTMLElement | null = null;
    let groupShown = 0;
    const closeGroup = (): void => { if (group) setHidden(group, groupShown === 0); };
    for (const node of Array.from(this.list.children) as HTMLElement[]) {
      if (node.dataset.type === 'group') {
        closeGroup();
        group = node;
        groupShown = 0;
        continue;
      }
      const hide = this.query !== '' && !(node.dataset.name ?? '').toLowerCase().includes(this.query);
      setHidden(node, hide);
      if (!hide) { shown++; groupShown++; }
    }
    closeGroup();
    const none = this.items.length > 0 && shown === 0;
    setHidden(this.listNote, this.items.length > 0 && !none);
    if (none) setText(this.listNote, t('No shape matches'));
  }

  private paintDraft(): void {
    const d = this.draft;
    const c = this.ctl;
    setValue(this.exName, d?.name ?? '');
    patchList(this.exRows, d?.morphs ?? [], {
      key: (m) => keyOf(m.mesh, m.name),
      create: () => el('<div class="frg-ws-item"><span class="frg-ws-item-main"></span><input type="number" class="cv-input frg-ws-num" min="-1" max="1" step="0.05" aria-label="Weight"><button type="button" class="frg-ws-mini" data-act="row-rm"></button></div>'),
      update: (node, m) => {
        setText(q(node, '.frg-ws-item-main'), m.name);
        setValue(q(node, 'input'), String(m.weight));
        setText(q(node, '[data-act="row-rm"]'), t('Remove'));
      },
    });
    setHidden(this.exRowsNote, (d?.morphs.length ?? 0) > 0);
    setText(this.exRowsNote, t('Add shapes to build an expression'));
    const on = d?.binary === true;
    this.exBinary.setAttribute('aria-pressed', String(on));
    setClass(this.exBinary, 'is-on', on);
    const cur = c.current;
    fill(this.exMorph, (cur?.morphs ?? []).map((m) => ({ value: `${cur?.mesh ?? 0}|${m.name}`, label: m.name })), `${cur?.mesh ?? -1}|${(cur?.morphs ?? []).map((m) => m.name).join(',')}`);
  }

  private paint(): void {
    const c = this.ctl;
    const busy = c.busy;
    const cur = c.current;
    const has = (n: string): boolean => c.has(n);
    const sel = c.sel;
    setText(this.count, c.meshes.length ? `${cur?.morphs.length ?? 0} / ${ARKIT_COUNT}` : '');
    setDisabled(this.gen, busy || !has('face.shapes.generate'));
    setTitle(this.gen, has('face.shapes.generate') ? '' : t('Needs face shape generation in the engine'));
    for (const n of [this.set, this.profile, this.replace]) setDisabled(n, busy || !has('face.shapes.generate'));
    const gk = c.genKeys;
    setDisabled(this.jawIn, busy || this.profile.value !== 'hybrid' || !gk.has('jaw'));
    const jawKeys = c.jawKeys;
    setDisabled(this.rotate, busy || this.profile.value !== 'hybrid' || !gk.has('jaw') || !jawKeys.has('rotate_coupled'));
    setDisabled(this.tongue, busy || !gk.has('tongue'));
    setDisabled(this.look, busy || !gk.has('look'));
    setDisabled(this.lookDeg, busy || this.look.value !== 'morph' || !gk.has('look_degrees'));
    const gslots = Array.from(this.genCard.children) as HTMLElement[];
    for (let i = 0; i < GEN_SLOTS; i++) {
      const pair = c.card?.rows[i];
      setText(gslots[i * 2] ?? null, pair ? t(pair[0]) : '');
      setText(gslots[i * 2 + 1] ?? null, pair ? t(pair[1]) : '');
    }
    setText(this.genReason, c.card?.reason ?? '');
    setClass(this.prog, 'is-run', busy);

    fill(this.meshSel, c.meshes.map((m) => ({ value: String(m.mesh), label: m.name })), c.meshes.map((m) => `${m.mesh}:${m.name}`).join('|'));
    setValue(this.meshSel, String(c.mesh));
    setDisabled(this.meshSel, c.meshes.length < 2);

    const key = `${c.mesh}|${c.rev}`;
    if (key !== this.itemsKey) {
      this.itemsKey = key;
      this.items = this.buildItems();
      patchList(this.list, this.items, {
        key: (i) => (i.kind === 'group' ? `g:${i.id}` : `s:${i.entry.name}`),
        create: (i) => (i.kind === 'group'
          ? el('<div class="frg-ws-item frg-fs-gh" data-type="group"><span class="frg-ws-item-main"></span><span class="frg-ws-item-meta"></span></div>')
          : el('<div class="frg-ws-item frg-fs-row" data-type="shape"><span class="frg-fs-dot"></span><span class="frg-ws-item-main"></span><input type="range" min="0" max="1" step="0.01" value="0" aria-label="Weight"><span class="frg-ws-item-meta frg-ws-val"></span></div>')),
        update: (node, i) => {
          if (i.kind === 'group') {
            setText(q(node, '.frg-ws-item-main'), t(GROUP_LABEL[i.id]));
            setText(q(node, '.frg-ws-item-meta'), String(i.count));
            return;
          }
          node.dataset.name = i.entry.name;
          setText(q(node, '.frg-ws-item-main'), i.entry.name);
          setTitle(node, `${i.entry.name} · ${num(i.entry.maxDelta, 4)}`);
          node.dataset.edited = i.entry.edited ? '1' : '0';
        },
      });
      this.paintFilter();
    }
    for (const node of Array.from(this.list.children) as HTMLElement[]) {
      if (node.dataset.type === 'group') continue;
      setClass(node, 'is-selected', node.dataset.name === c.selected);
      const input = q<HTMLInputElement>(node, 'input');
      setDisabled(input, false);
    }
    this.paintWeights();
    if (this.items.length === 0) {
      setHidden(this.listNote, false);
      setText(this.listNote, has('face.shapes.generate') ? t('No shapes yet. Generate shapes to start.') : t('No shapes in this document'));
    }
    setDisabled(this.clear, !c.preview.active);
    setDisabled(this.filter, this.items.length === 0);

    setText(this.selName, c.selected ?? '-');
    const editable = !!sel && !busy;
    const dis = (id: string, cmd: string): void => { const b = this.acts.get(id); if (b) setDisabled(b, !editable || !has(cmd)); };
    dis('scale', 'morph.scale'); dis('smooth', 'morph.smooth'); dis('mirror-lr', 'morph.mirror'); dis('mirror-rl', 'morph.mirror');
    dis('reset', 'morph.reset'); dis('rename', 'morph.rename'); dis('duplicate', 'morph.duplicate'); dis('remove', 'morph.remove');
    setDisabled(this.scaleIn, !editable);
    setDisabled(this.smoothIn, !editable);

    const sculptOk = !!sel && has('morph.stroke');
    setDisabled(this.sculptBtn, !sculptOk && !c.sculpting);
    setClass(this.sculptBtn, 'is-on', c.sculpting);
    this.sculptBtn.setAttribute('aria-pressed', String(c.sculpting));
    for (const [k, b] of this.brushBtns) { setClass(b, 'is-on', k === c.brush.kind); b.setAttribute('aria-pressed', String(k === c.brush.kind)); setDisabled(b, !sculptOk); }
    setValue(this.radius, String(c.brush.radius));
    setValue(this.strength, String(c.brush.strength));
    setText(q(this.rootEl, '[data-val="radius"]'), String(Math.round(c.brush.radius)));
    setText(q(this.rootEl, '[data-val="strength"]'), num(c.brush.strength));
    setValue(this.falloff, c.brush.falloff);
    setClass(this.mirrorBtn, 'is-on', c.brush.mirror);
    this.mirrorBtn.setAttribute('aria-pressed', String(c.brush.mirror));
    for (const n of [this.radius, this.strength, this.falloff, this.mirrorBtn]) setDisabled(n, !sculptOk);

    const kindRank = (k: string): number => ['preset', 'viseme', 'unified', 'custom'].indexOf(k) + 1 || 9;
    patchList(this.exprList, [...c.expressions].sort((a, b) => kindRank(a.kind) - kindRank(b.kind)), {
      key: (e) => e.name,
      create: () => el('<div class="frg-ws-item frg-fs-row is-expr"><span class="frg-ws-item-main"></span><span class="frg-ws-item-meta frg-fs-kind"></span><input type="range" min="0" max="1" step="0.01" value="0" aria-label="Weight"><span class="frg-ws-item-meta frg-ws-val"></span></div>'),
      update: (node, e) => {
        node.dataset.name = e.name;
        setText(q(node, '.frg-ws-item-main'), e.name);
        setText(q(node, '.frg-fs-kind'), t(e.kind));
        setClass(node, 'is-selected', e.name === c.expr);
      },
    });
    setHidden(this.exprNote, c.expressions.length > 0);
    setText(this.exprNote, t('No expressions yet'));
    this.paintWeights();
    const picked = c.expressions.find((e) => e.name === c.expr);
    if (picked && this.draftOf !== picked.name) {
      this.draft = { ...picked, morphs: picked.morphs.map((m) => ({ ...m })) };
      this.draftOf = picked.name;
    } else if (!picked && this.draftOf !== null) {
      this.draftOf = null;
      this.draft = null;
    }
    this.paintDraft();
    const ex = (id: string, cmd: string, on: boolean): void => { const b = this.acts.get(id); if (b) setDisabled(b, busy || !on || !has(cmd)); };
    ex('ex-save', 'face.expression.set', true);
    ex('ex-remove', 'face.expression.remove', !!picked);
    ex('ex-bake', 'morph.from_expression', !!picked);
    ex('ex-add', 'face.expression.set', cur !== undefined);
    ex('ex-new', 'face.expression.set', true);
    ex('ex-binary', 'face.expression.set', this.draft !== null);
    setDisabled(this.exName, !has('face.expression.set'));

    setDisabled(this.acts.get('qa') as HTMLButtonElement, busy || !has('face.qa'));
    this.paintQa();
    setText(this.status, c.note);
  }

  private paintQa(): void {
    const card = this.ctl.qa;
    const rows = card?.rows ?? [];
    patchList(this.qaList, rows, {
      key: (r) => r.name,
      create: () => el('<div class="frg-ws-item"><span class="frg-ws-item-main"></span><span class="frg-ws-item-meta frg-fs-qa-v"></span></div>'),
      update: (node, r) => {
        setText(q(node, '.frg-ws-item-main'), r.name);
        const text = r.flagged ? r.values.map(([k, v]) => `${t(k)}${v ? ` ${v}` : ''}`).join(' · ') : t('Pass');
        setText(q(node, '.frg-fs-qa-v'), text);
        setClass(node, 'is-warn', r.flagged);
      },
    });
    setHidden(this.qaNote, rows.length > 0);
    setText(this.qaNote, card ? t('Nothing to report') : t('Run the check to see a report'));
    const sum = card?.summary ?? [];
    const slots = Array.from(this.qaSummary.children) as HTMLElement[];
    for (let i = 0; i < QA_SLOTS; i++) {
      const pair = sum[i];
      setText(slots[i * 2] ?? null, pair ? t(pair[0]) : '');
      setText(slots[i * 2 + 1] ?? null, pair ? (pair[1] || '-') : '');
    }
  }
}
