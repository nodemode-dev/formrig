import { el, patchList, q, setClass, setDisabled, setHidden, setText, setTitle, setValue } from '../../ui/dom';
import { anyDialogOpen } from '../../ui/dialogs';
import { onLanguage, t } from '../../ui/i18n';
import { applyLabels, opt } from '../skin/labels';
import type { ControlsController } from './controller';
import { LimbPane } from './limb-pane';
import { ControlPicker } from './picker';
import { LAYER_LABEL, LAYER_ORDER, type AttrInfo, type ControlInfo } from './types';

interface ListItem { key: string; head: boolean; label: string; info?: ControlInfo }

const PRETTY: Array<[RegExp, string]> = [
  [/^ik$|ik.?fk|fk.?ik|blend/i, 'IK/FK blend'],
  [/^soft$/i, 'Soft IK'],
  [/stretch/i, 'Stretch'],
  [/follow/i, 'Follow'],
  [/roll/i, 'Foot roll'],
  [/curl.?thumb/i, 'Thumb curl'],
  [/curl.?index/i, 'Index curl'],
  [/curl.?middle/i, 'Middle curl'],
  [/curl.?ring/i, 'Ring curl'],
  [/curl.?(little|pinky)/i, 'Little curl'],
  [/curl/i, 'Finger curl'],
  [/spread/i, 'Spread'],
  [/fist/i, 'Fist'],
  [/pin/i, 'Pin'],
];

function pretty(name: string): string {
  for (const [re, label] of PRETTY) if (re.test(name)) return label;
  const words = name.replace(/[_-]+/g, ' ').trim();
  return words ? words.charAt(0).toUpperCase() + words.slice(1) : name;
}

const KIND_WORD: Record<string, string> = { eye_target: 'Eye target', spline_ctl: 'Curve point', piston: 'Piston' };

const kindWord = (kind: string): string => (KIND_WORD[kind] ? t(KIND_WORD[kind] as string) : kind);

function limbOf(c: ControlInfo): string {
  if (c.limb) return c.limb;
  return c.name.replace(/(^|[._:-])(ik|fk|pole|ctl|ctrl|control|l|r|left|right)(?=$|[._:-])/gi, '').replace(/[._-]+$/, '') || c.layer;
}

export class ControlsPane {
  private readonly build: HTMLButtonElement;
  private readonly buildLabel: HTMLElement;
  private readonly remove: HTMLButtonElement;
  private readonly note: HTMLElement;
  private readonly opts: HTMLElement;
  private readonly count: HTMLElement;
  private readonly layers = new Map<string, HTMLButtonElement>();
  private readonly list: HTMLElement;
  private readonly listNote: HTMLElement;
  private readonly sel: HTMLElement;
  private readonly selName: HTMLElement;
  private readonly selMeta: HTMLElement;
  private readonly attrs: HTMLElement;
  private readonly spaceRow: HTMLElement;
  private readonly space: HTMLSelectElement;
  private readonly modes = new Map<string, HTMLButtonElement>();
  private readonly snapIk: HTMLButtonElement;
  private readonly snapFk: HTMLButtonElement;
  private readonly resetSel: HTMLButtonElement;
  private readonly resetAll: HTMLButtonElement;  private readonly target: HTMLSelectElement;
  private readonly time: HTMLInputElement;
  private readonly keyBtn: HTMLButtonElement;
  private targetKey = '';
  private shown: string | null = null;

  constructor(root: HTMLElement, private readonly ctl: ControlsController) {
    root.insertAdjacentHTML('beforeend',
      '<div class="frg-ws-skin-sub frg-ws-ctl">' +
      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="Control rig"></span><span class="frg-ws-item-meta" data-count></span></div>' +
      '<div class="frg-ws-ctl-row2"><button type="button" class="frg-ws-act is-primary frg-ws-ctl-build" data-act="build"><span data-build-l></span></button>' +
      '<button type="button" class="frg-ws-act" data-act="remove"><span data-t="Remove"></span></button></div>' +
      '<div class="frg-ws-block frg-ws-ctl-opts">' +
      '<div class="frg-ws-kv"><span class="frg-ws-k" data-t="Eye controls"></span><button type="button" class="frg-ws-toggle" data-opt="eyes" aria-pressed="false"><span></span></button></div>' +
      '<div class="frg-ws-kv"><span class="frg-ws-k" data-t="Spline chains"></span><button type="button" class="frg-ws-toggle" data-opt="spline_chains" aria-pressed="false"><span></span></button></div>' +
      `<label class="frg-ws-kv"><span class="frg-ws-k" data-t="Three bone legs"></span><select class="cv-input frg-ws-sel" data-native data-opt="digitigrade" aria-label="Three bone legs">${opt('auto', 'Automatic')}${opt('on', 'On')}${opt('off', 'Off')}</select></label>` +
      '</div>' +
      '<div class="frg-ws-note frg-ws-ctl-note"></div>' +
      `<div class="frg-ws-ctl-layers">${LAYER_ORDER.map((l) => `<button type="button" class="frg-ws-mini" data-layer="${l}" data-t="${LAYER_LABEL[l] ?? l}"></button>`).join('')}</div>` +
      '<div class="frg-ws-ctl-picker"></div>' +
      '<div class="frg-ws-ctl-listwrap"><div class="frg-ws-list frg-ws-ctl-list"></div><div class="frg-ws-note frg-ws-ctl-list-note"></div></div>' +
      '<div class="frg-ws-block frg-ws-ctl-sel">' +
      '<div class="frg-ws-kv"><span class="frg-ws-k" data-t="Control"></span><span class="frg-ws-v frg-ws-mono" data-sel-name></span></div>' +
      '<div class="frg-ws-kv"><span class="frg-ws-k" data-t="Kind"></span><span class="frg-ws-v" data-sel-meta></span></div>' +
      '<div class="frg-ws-ctl-attrs"></div>' +
      `<label class="frg-ws-kv frg-ws-ctl-space"><span class="frg-ws-k" data-t="Space"></span><select class="cv-input frg-ws-sel" data-native data-sel="space" aria-label="Space"></select></label>` +
      '<div class="frg-ws-seg frg-ws-ctl-modes"><button type="button" class="frg-ws-segbtn" data-gizmo="translate" data-t="Move (W)"></button><button type="button" class="frg-ws-segbtn" data-gizmo="rotate" data-t="Rotate (E)"></button></div>' +
      '<div class="frg-ws-actions frg-ws-ctl-acts">' +
      '<button type="button" class="frg-ws-mini" data-act="snap-ik" data-t="Snap IK to FK"></button>' +
      '<button type="button" class="frg-ws-mini" data-act="snap-fk" data-t="Snap FK to IK"></button>' +
      '<button type="button" class="frg-ws-mini" data-act="reset-sel" data-t="Reset (R)"></button>' +
      '<button type="button" class="frg-ws-mini" data-act="reset-all" data-t="Reset all"></button></div>' +
      '</div>' +
      '<div class="frg-ws-ctl-adv"></div>' +
      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="Keying"></span></div>' +
      '<div class="frg-ws-block frg-ws-ctl-key">' +
      `<label class="frg-ws-kv"><span class="frg-ws-k" data-t="Clip"></span><select class="cv-input frg-ws-sel" data-native data-sel="target" aria-label="Clip">${opt('', 'New clip')}</select></label>` +
      '<label class="frg-ws-kv"><span class="frg-ws-k" data-t="Time (s)"></span><input type="number" class="cv-input frg-ws-num" data-num="time" min="0" step="0.05"></label>' +
      '<button type="button" class="frg-ws-act is-primary" data-act="key"><span data-t="Key pose (K)"></span></button>' +
      '</div></div>');
    this.build = q(root, '[data-act="build"]');
    this.buildLabel = q(root, '[data-build-l]');
    this.remove = q(root, '[data-act="remove"]');
    this.note = q(root, '.frg-ws-ctl-note');
    this.count = q(root, '[data-count]');
    root.querySelectorAll<HTMLButtonElement>('[data-layer]').forEach((b) => this.layers.set(b.dataset.layer ?? '', b));
    this.list = q(root, '.frg-ws-ctl-list');
    this.listNote = q(root, '.frg-ws-ctl-list-note');
    this.sel = q(root, '.frg-ws-ctl-sel');
    this.selName = q(root, '[data-sel-name]');
    this.selMeta = q(root, '[data-sel-meta]');
    this.attrs = q(root, '.frg-ws-ctl-attrs');
    this.spaceRow = q(root, '.frg-ws-ctl-space');
    this.space = q(root, '[data-sel="space"]');
    root.querySelectorAll<HTMLButtonElement>('[data-gizmo]').forEach((b) => this.modes.set(b.dataset.gizmo ?? '', b));
    this.snapIk = q(root, '[data-act="snap-ik"]');
    this.snapFk = q(root, '[data-act="snap-fk"]');
    this.resetSel = q(root, '[data-act="reset-sel"]');
    this.resetAll = q(root, '[data-act="reset-all"]');    this.target = q(root, '[data-sel="target"]');
    this.time = q(root, '[data-num="time"]');
    this.keyBtn = q(root, '[data-act="key"]');
    new ControlPicker(q(root, '.frg-ws-ctl-picker'), ctl);
    new LimbPane(q(root, '.frg-ws-ctl-adv'), ctl);

    this.opts = q(root, '.frg-ws-ctl-opts');
    this.opts.addEventListener('click', (e) => {
      const b = (e.target as HTMLElement).closest<HTMLButtonElement>('[data-opt]');
      const id = b?.dataset.opt;
      if (b && (id === 'eyes' || id === 'spline_chains')) ctl.setBuildOptions({ [id]: b.getAttribute('aria-pressed') !== 'true' });
    });
    this.opts.addEventListener('change', (e) => {
      const s = e.target as HTMLSelectElement;
      if (s.dataset.opt === 'digitigrade' && (s.value === 'auto' || s.value === 'on' || s.value === 'off')) ctl.setBuildOptions({ digitigrade: s.value });
    });
    this.build.addEventListener('click', () => { void ctl.build(); });
    this.remove.addEventListener('click', () => { void ctl.remove(); });
    for (const [id, b] of this.layers) b.addEventListener('click', () => { const l = ctl.state.layers.find((x) => x.name === id); if (l) void ctl.setLayer(id, !l.visible); });
    this.list.addEventListener('click', (e) => {
      const row = (e.target as HTMLElement).closest<HTMLElement>('.frg-ws-ctl-item');
      if (row?.dataset.key) { const name = row.dataset.key.slice(2); ctl.select(name === ctl.selected ? null : name); }
    });
    this.list.addEventListener('pointerover', (e) => {
      const row = (e.target as HTMLElement).closest<HTMLElement>('.frg-ws-ctl-item');
      ctl.overlay?.setHoverName(row?.dataset.key ? row.dataset.key.slice(2) : null);
    });
    this.list.addEventListener('pointerleave', () => ctl.overlay?.setHoverName(null));
    for (const [id, b] of this.modes) b.addEventListener('click', () => ctl.setGizmo(id === 'rotate' ? 'rotate' : 'translate'));
    this.snapIk.addEventListener('click', () => { const c = ctl.selectedInfo; if (c) void ctl.snap(limbOf(c), 'ik'); });
    this.snapFk.addEventListener('click', () => { const c = ctl.selectedInfo; if (c) void ctl.snap(limbOf(c), 'fk'); });
    this.resetSel.addEventListener('click', () => { if (ctl.selected) void ctl.reset([ctl.selected]); });
    this.resetAll.addEventListener('click', () => { void ctl.reset(); });    this.space.addEventListener('change', () => { if (ctl.selected && this.space.value) void ctl.setSpace(ctl.selected, this.space.value); });
    this.keyBtn.addEventListener('click', () => { void this.keyNow(); });
    this.attrs.addEventListener('input', (e) => this.onAttrInput(e));
    this.attrs.addEventListener('change', (e) => this.onAttrChange(e));
    this.attrs.addEventListener('click', (e) => this.onAttrClick(e));

    document.addEventListener('keydown', (e) => this.onKey(e));
    ctl.onChange(() => this.paint());
    ctl.rig.onChange(() => this.paint());
    onLanguage(() => { applyLabels(root); this.targetKey = ''; this.paint(); });
    applyLabels(root);
    this.paint();
  }

  private onKey(e: KeyboardEvent): void {
    if (!this.ctl.active || e.defaultPrevented || anyDialogOpen() || e.ctrlKey || e.metaKey || e.altKey || e.shiftKey) return;
    const tag = (e.target as HTMLElement | null)?.tagName;
    if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') return;
    const k = e.key.toLowerCase();
    if (k === 'w' && this.ctl.selected) this.ctl.setGizmo('translate');
    else if (k === 'e' && this.ctl.selected) this.ctl.setGizmo('rotate');
    else if (k === 'r' && this.ctl.selected) void this.ctl.reset([this.ctl.selected]);
    else if (k === 'k') void this.keyNow();
    else return;
    e.preventDefault();
  }

  keyNow(): Promise<void> {
    const v = this.time.value.trim();
    const n = v === '' ? null : Number(v);
    return this.ctl.key(Number(this.target.value || -1), n !== null && Number.isFinite(n) ? n : null);
  }

  private attrNode(e: Event): { row: HTMLElement; name: string; owner: string } | null {
    const row = (e.target as HTMLElement).closest<HTMLElement>('.frg-ws-attr');
    const name = row?.dataset.attr;
    const owner = row?.dataset.owner;
    return row && name && owner ? { row, name, owner } : null;
  }

  private onAttrInput(e: Event): void {
    const hit = this.attrNode(e);
    const input = e.target as HTMLInputElement;
    if (!hit || input.type !== 'range') return;
    setText(q(hit.row, '.frg-ws-out'), Number(input.value).toFixed(2));
    this.ctl.previewAttr(hit.owner, hit.name, Number(input.value));
  }

  private onAttrChange(e: Event): void {
    const hit = this.attrNode(e);
    const input = e.target as HTMLInputElement | HTMLSelectElement;
    if (!hit) return;
    if (input instanceof HTMLSelectElement) void this.ctl.set(hit.owner, { attrs: { [hit.name]: input.value } });
    else if (input.type === 'range') void this.ctl.set(hit.owner, { attrs: { [hit.name]: Number(input.value) } });
  }

  private onAttrClick(e: MouseEvent): void {
    const hit = this.attrNode(e);
    const b = (e.target as HTMLElement).closest<HTMLButtonElement>('.frg-ws-toggle');
    if (!hit || !b) return;
    void this.ctl.set(hit.owner, { attrs: { [hit.name]: b.getAttribute('aria-pressed') !== 'true' } });
  }

  private attrRow(a: AttrInfo): HTMLElement {
    if (a.kind === 'bool') return el('<div class="frg-ws-kv frg-ws-attr"><span class="frg-ws-k"></span><button type="button" class="frg-ws-toggle" aria-pressed="false"><span></span></button></div>');
    if (a.kind === 'choice') return el('<label class="frg-ws-kv frg-ws-attr"><span class="frg-ws-k"></span><select class="cv-input frg-ws-sel" data-native></select></label>');
    return el('<label class="frg-ws-kv frg-ws-rng frg-ws-attr"><span class="frg-ws-k"></span><input type="range" class="frg-ws-range"><span class="frg-ws-item-meta frg-ws-out"></span></label>');
  }

  private paintAttr(node: HTMLElement, owner: string, a: AttrInfo, busy: boolean): void {
    setText(q(node, '.frg-ws-k'), t(pretty(a.name)));
    node.dataset.attr = a.name;
    node.dataset.owner = owner;
    if (a.kind === 'bool') {
      const b = q<HTMLButtonElement>(node, '.frg-ws-toggle');
      const on = a.value === true;
      setClass(b, 'is-on', on);
      b.setAttribute('aria-pressed', on ? 'true' : 'false');
      setText(q(b, 'span'), on ? t('On') : t('Off'));
      setDisabled(b, busy);
    } else if (a.kind === 'choice') {
      const s = q<HTMLSelectElement>(node, 'select');
      const key = a.options.join('|');
      if (s.dataset.k !== key) {
        s.dataset.k = key;
        s.textContent = '';
        for (const o of a.options) s.add(new Option(o, o));
      }
      setValue(s, String(a.value));
      setDisabled(s, busy);
    } else {
      const r = q<HTMLInputElement>(node, 'input');
      if (r.min !== String(a.min)) r.min = String(a.min);
      if (r.max !== String(a.max)) r.max = String(a.max);
      if (r.step !== 'any') r.step = String((a.max - a.min) / 100);
      setValue(r, String(a.value));
      if (document.activeElement !== r) setText(q(node, '.frg-ws-out'), Number(a.value).toFixed(2));
      setDisabled(r, busy);
    }
  }

  private listItems(): ListItem[] {
    const groups = new Map<string, ControlInfo[]>();
    for (const c of this.ctl.state.controls) {
      const g = limbOf(c);
      const arr = groups.get(g) ?? [];
      arr.push(c);
      groups.set(g, arr);
    }
    const out: ListItem[] = [];
    for (const [g, arr] of groups) {
      out.push({ key: `g:${g}`, head: true, label: g });
      for (const c of arr) out.push({ key: `c:${c.name}`, head: false, label: c.name, info: c });
    }
    return out;
  }

  private paint(): void {
    const c = this.ctl;
    const has = c.exists;
    const lock = !c.bound || c.working > 0;
    setText(this.buildLabel, has ? t('Rebuild controls') : t('Build control rig'));
    setDisabled(this.build, lock || !c.rig.hasMesh);
    setDisabled(this.remove, !has || c.working > 0);
    const bo = c.buildOptions;
    this.opts.querySelectorAll<HTMLButtonElement>('button[data-opt]').forEach((b) => {
      const on = bo[b.dataset.opt as 'eyes' | 'spline_chains'];
      setClass(b, 'is-on', on);
      const s = on ? 'true' : 'false';
      if (b.getAttribute('aria-pressed') !== s) b.setAttribute('aria-pressed', s);
      setText(q(b, 'span'), on ? t('On') : t('Off'));
      setDisabled(b, lock);
    });
    const dg = q<HTMLSelectElement>(this.opts, 'select[data-opt]');
    setValue(dg, bo.digitigrade);
    setDisabled(dg, lock);
    setText(this.count, has ? String(c.state.controls.length) : '');
    setHidden(this.note, has && c.bound);
    setText(this.note, !c.rig.hasMesh ? t('Import a character first') : !c.bound ? t('Bind the skin first') : t('Build the control rig to pose the character'));
    const layerOn = new Map(c.state.layers.map((l) => [l.name, l.visible]));
    for (const [id, b] of this.layers) {
      const known = layerOn.has(id);
      setDisabled(b, !known || c.working > 0);
      setClass(b, 'is-on', known && layerOn.get(id) === true);
      b.setAttribute('aria-pressed', known && layerOn.get(id) === true ? 'true' : 'false');
    }
    const items = this.listItems();
    patchList(this.list, items, {
      key: (i) => i.key,
      create: (i) => (i.head
        ? el('<div class="frg-ws-ctl-gh"></div>')
        : el('<div class="frg-ws-item frg-ws-ctl-item"><span class="frg-ws-ctl-swatch"></span><span class="frg-ws-item-main"></span><span class="frg-ws-item-meta"></span></div>')),
      update: (node, i) => {
        if (i.head) { setText(node, i.label); return; }
        setText(q(node, '.frg-ws-item-main'), i.label);
        setText(q(node, '.frg-ws-item-meta'), kindWord(i.info?.kind ?? ''));
        node.dataset.side = i.info?.side ?? 'center';
        setClass(node, 'is-selected', i.info?.name === c.selected);
      },
    });
    if (c.selected !== this.shown) {
      this.shown = c.selected;
      this.list.querySelector<HTMLElement>('.is-selected')?.scrollIntoView({ block: 'nearest' });
    }
    setHidden(this.listNote, items.length > 0);
    setText(this.listNote, t('No controls yet'));
    const info = c.selectedInfo;
    setText(this.selName, info?.name ?? '-');
    setText(this.selMeta, info ? `${kindWord(info.kind)} · ${info.side}` : '-');
    patchList(this.attrs, c.attrsFor(info), {
      key: (x) => `${x.owner}:${x.attr.kind}:${x.attr.name}`,
      create: (x) => this.attrRow(x.attr),
      update: (node, x) => this.paintAttr(node, x.owner, x.attr, c.working > 0),
    });
    const spaces = info?.spaces ?? [];
    const sk = spaces.join('|');
    if (this.space.dataset.k !== sk) {
      this.space.dataset.k = sk;
      this.space.textContent = '';
      for (const s of spaces) this.space.add(new Option(s, s));
    }
    setValue(this.space, info?.space ?? '');
    setDisabled(this.space, !info || spaces.length < 2 || c.working > 0);
    const mode = c.gizmoFor(info);
    for (const [id, b] of this.modes) { setClass(b, 'is-on', id === mode); setDisabled(b, !info || info.kind === 'props' || info.kind === 'piston'); b.setAttribute('aria-pressed', id === mode ? 'true' : 'false'); }
    setDisabled(this.snapIk, !info || c.working > 0);
    setDisabled(this.snapFk, !info || c.working > 0);
    setDisabled(this.resetSel, !info || c.working > 0);
    setDisabled(this.resetAll, !has || c.working > 0);
    setTitle(this.snapIk, t('Move the IK control and pole onto the current pose and switch to IK'));
    setTitle(this.snapFk, t('Copy the current pose onto the FK controls and switch to FK'));
    this.paintTarget(has);
    setClass(this.sel, 'is-idle', !info);
  }

  private paintTarget(has: boolean): void {
    const clips = this.ctl.currentPlayer?.clips ?? [];
    const key = `${clips.map((x) => x.name).join('\n')}|${t('New clip')}`;
    if (key !== this.targetKey) {
      this.targetKey = key;
      const at = Number(this.target.value || -1);
      const keep = this.target.selectedOptions[0]?.textContent;
      this.target.textContent = '';
      this.target.add(new Option(t('New clip'), ''));
      clips.forEach((x, i) => this.target.add(new Option(x.name, String(i))));
      const now = at < 0 ? -1 : [at, at - 1].find((i) => clips[i]?.name === keep) ?? clips.findIndex((x) => x.name === keep);
      this.target.value = now < 0 ? '' : String(now);
    }
    setDisabled(this.target, !has || this.ctl.working > 0);
    setDisabled(this.time, !has || this.ctl.working > 0);
    setDisabled(this.keyBtn, !has || this.ctl.working > 0);
    this.time.placeholder = this.target.value === '' ? '0' : t('Playhead');
  }
}
