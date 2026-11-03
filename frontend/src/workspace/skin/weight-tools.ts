import { el, patchList, q, setClass, setDisabled, setHidden, setText, setTitle, setValue } from '../../ui/dom';
import { icon } from '../../ui/icons';
import { onLanguage, t, tn } from '../../ui/i18n';
import type { SkinController } from './controller';
import { applyLabels, opt, row } from './labels';
import { ALL_MESHES, FILE_SOURCE, type SelectMode } from './weight-ops';

const SLOTS = 6;
const PASTE_LABEL: Record<string, string> = { single_to_all: 'One row to all', by_index: 'By vertex number', by_position: 'By position' };
const MISSING_LABEL: Record<string, string> = { error: 'Stop and report', fold: 'Fold into the nearest joint', drop_renormalize: 'Drop and renormalise' };
const ASSOC_LABEL: Record<string, string> = { closest_point: 'Closest point', ray_cast: 'Ray cast', closest_vertex: 'Closest vertex', uv_space: 'UV space' };
const MATCH_LABEL: Record<string, string> = { name: 'Name, then nearest joint', exact: 'Name only', bone: 'Nearest bone' };
const GRAD_LABEL: Record<string, string> = { linear: 'Linear', radial: 'Radial' };
const SELECT_LABEL: Array<[SelectMode, string]> = [['off', 'Paint'], ['add', 'Select'], ['remove', 'Deselect']];

const options = (o: Record<string, string>): string => Object.keys(o).map((k) => opt(k, o[k] ?? k)).join('');
const num = (label: string, id: string, min: number, max: number, step: number): string => row(label, `<input type="number" class="cv-input frg-ws-num" data-w="${id}" min="${min}" max="${max}" step="${step}">`);
const sel = (label: string, id: string, inner: string): string => row(label, `<select class="cv-input frg-ws-sel" data-native data-w="${id}" aria-label="${label}">${inner}</select>`);
const rng = (label: string, id: string, min: number, max: number, step: number): string => `<label class="frg-ws-kv frg-ws-rng"><span class="frg-ws-k" data-t="${label}"></span><input type="range" class="frg-ws-range" data-w="${id}" min="${min}" max="${max}" step="${step}"><span class="frg-ws-item-meta frg-ws-out" data-out="${id}"></span></label>`;
const tog = (label: string, id: string): string => `<div class="frg-ws-kv"><span class="frg-ws-k" data-t="${label}"></span><button type="button" class="frg-ws-toggle" data-w="${id}" aria-pressed="false"><span></span></button></div>`;
const act = (label: string, id: string, primary = false): string => `<button type="button" class="frg-ws-${primary ? 'act is-primary' : 'mini'}" data-wact="${id}"><span data-t="${label}"></span></button>`;
const head = (label: string): string => `<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="${label}"></span></div>`;

export class WeightTools {
  private readonly nodes = new Map<string, HTMLInputElement | HTMLSelectElement | HTMLButtonElement>();
  private readonly outs = new Map<string, HTMLElement>();
  private readonly acts = new Map<string, HTMLButtonElement>();
  private readonly modes = new Map<string, HTMLButtonElement>();
  private readonly chips: HTMLElement;
  private readonly count: HTMLElement;
  private readonly clearBtn: HTMLButtonElement;
  private readonly copied: HTMLElement;
  private readonly gradNote: HTMLElement;
  private readonly fileNote: HTMLElement;
  private readonly status: HTMLElement;
  private readonly card: HTMLElement;
  private readonly slots: HTMLElement[] = [];
  private meshKey = '';
  private jointKey = '';

  constructor(root: HTMLElement, private readonly ctl: SkinController) {
    root.insertAdjacentHTML('beforeend',
      head('Weight tools') +
      '<div class="frg-ws-block frg-ws-wt">' +
      sel('Mesh', 'mesh', '') +
      `<div class="frg-ws-seg frg-ws-wt-modes">${SELECT_LABEL.map(([id, l]) => `<button type="button" class="frg-ws-segbtn" data-sm="${id}" data-t="${l}"></button>`).join('')}</div>` +
      '<div class="frg-ws-kv"><span class="frg-ws-k" data-t="Vertices"></span><span class="frg-ws-v" data-count></span><button type="button" class="frg-ws-mini" data-wact="clear"><span data-t="Clear"></span></button></div>' +
      '</div>' +
      head('Hammer') +
      '<div class="frg-ws-block frg-ws-wt">' +
      num('Rings', 'rings', 1, 8, 1) + num('Passes', 'iterations', 1, 50, 1) +
      `<div class="frg-ws-actions">${act('Hammer', 'hammer', true)}</div>` +
      '</div>' +
      head('Move weights') +
      '<div class="frg-ws-block frg-ws-wt">' +
      '<div class="frg-ws-kv"><span class="frg-ws-k" data-t="From"></span><span class="frg-ws-v frg-ws-mono" data-source></span></div>' +
      sel('To', 'target', '') +
      '<div class="frg-ws-wt-chips"></div>' +
      rng('Amount', 'amount', 0, 1, 0.01) +
      `<div class="frg-ws-actions">${act('Move', 'move', true)}</div>` +
      '</div>' +
      head('Copy and paste') +
      '<div class="frg-ws-block frg-ws-wt">' +
      sel('Paste mode', 'pasteMode', options(PASTE_LABEL)) + sel('Missing joints', 'missing', options(MISSING_LABEL)) +
      `<div class="frg-ws-actions">${act('Copy', 'copy')}${act('Paste', 'paste', true)}</div>` +
      '<div class="frg-ws-note frg-ws-wt-copied"></div>' +
      '</div>' +
      head('Transfer from mesh') +
      '<div class="frg-ws-block frg-ws-wt">' +
      sel('Source mesh', 'xsource', '') +
      '<div class="frg-ws-kv"><span class="frg-ws-k" data-t="Source file"></span><span class="frg-ws-v" data-file></span><button type="button" class="frg-ws-mini" data-wact="file"><span data-t="Choose"></span></button></div>' +
      sel('Mesh in file', 'fileMesh', '') + '<div class="frg-ws-note frg-ws-wt-filenote"></div>' + tog('Fit to target size', 'fit') +
      sel('Target mesh', 'xtarget', '') +
      sel('Match by', 'association', options(ASSOC_LABEL)) + sel('Joints', 'matching', options(MATCH_LABEL)) +
      num('Reach (m, 0 is auto)', 'distance', 0, 100, 0.01) + num('Normal angle (deg)', 'angle', 1, 180, 1) + num('Smooth passes', 'smooth', 0, 20, 1) +
      tog('Fill gaps', 'inpaint') +
      `<div class="frg-ws-actions">${act('Transfer', 'transfer', true)}</div>` +
      '<div class="frg-ws-wt-card">' +
      '<div class="frg-ws-kv"><span class="frg-ws-k" data-t="Matched"></span><span class="frg-ws-v" data-matched></span></div>' +
      '<div class="frg-ws-kv"><span class="frg-ws-k" data-t="Lowest weight before clamp"></span><span class="frg-ws-v" data-lowest></span></div>' +
      '<div class="frg-ws-kv"><span class="frg-ws-k" data-t="Joint map"></span><span class="frg-ws-v" data-mapn></span></div>' +
      `<div class="frg-ws-wt-map">${Array.from({ length: SLOTS }, () => '<div class="frg-ws-wt-line"></div>').join('')}</div>` +
      '</div>' +
      '</div>' +
      head('Gradient') +
      '<div class="frg-ws-block frg-ws-wt">' +
      sel('Shape', 'gradType', options(GRAD_LABEL)) + rng('Value', 'gradValue', 0, 1, 0.01) + rng('Strength', 'gradStrength', 0, 1, 0.01) +
      `<div class="frg-ws-actions">${act('Place two points', 'gradient', true)}</div>` +
      '<div class="frg-ws-note frg-ws-wt-grad"></div>' +
      '</div>' +
      head('Adjust active joint') +
      '<div class="frg-ws-block frg-ws-wt">' +
      `<div class="frg-ws-actions">${act('Invert', 'invert')}</div>` +
      num('Offset', 'offset', -1, 1, 0.05) + num('Gain', 'gain', 0, 4, 0.05) +
      `<div class="frg-ws-actions">${act('Levels', 'levels')}</div>` +
      num('Steps', 'steps', 2, 32, 1) + tog('All joints', 'allJoints') +
      `<div class="frg-ws-actions">${act('Quantize', 'quantize')}</div>` +
      '<div class="frg-ws-note frg-ws-wt-status"></div>' +
      '</div>');
    root.querySelectorAll<HTMLElement>('[data-w]').forEach((n) => this.nodes.set(n.dataset.w ?? '', n as HTMLInputElement));
    root.querySelectorAll<HTMLElement>('[data-out]').forEach((n) => this.outs.set(n.dataset.out ?? '', n));
    root.querySelectorAll<HTMLButtonElement>('[data-wact]').forEach((n) => this.acts.set(n.dataset.wact ?? '', n));
    root.querySelectorAll<HTMLButtonElement>('[data-sm]').forEach((n) => this.modes.set(n.dataset.sm ?? '', n));
    this.chips = q(root, '.frg-ws-wt-chips');
    this.count = q(root, '[data-count]');
    this.clearBtn = this.acts.get('clear') as HTMLButtonElement;
    this.copied = q(root, '.frg-ws-wt-copied');
    this.gradNote = q(root, '.frg-ws-wt-grad');
    this.fileNote = q(root, '.frg-ws-wt-filenote');
    this.status = q(root, '.frg-ws-wt-status');
    this.card = q(root, '.frg-ws-wt-card');
    root.querySelectorAll<HTMLElement>('.frg-ws-wt-line').forEach((n) => this.slots.push(n));

    root.addEventListener('input', (e) => {
      const n = e.target as HTMLInputElement;
      const id = n.dataset.w;
      if (id && n.type === 'range') setText(this.outs.get(id) ?? null, Number(n.value).toFixed(2));
    });
    root.addEventListener('change', (e) => this.onChange(e));
    root.addEventListener('click', (e) => this.onClick(e));
    for (const [id, b] of this.modes) b.addEventListener('click', () => ctl.ops.setSelectMode(id as SelectMode));
    this.chips.addEventListener('click', (e) => {
      const b = (e.target as HTMLElement).closest<HTMLElement>('.frg-ws-mini');
      if (b?.dataset.key) ctl.ops.dropTarget(Number(b.dataset.key));
    });

    ctl.onChange(() => this.paint());
    onLanguage(() => { applyLabels(root); this.meshKey = ''; this.jointKey = ''; this.paint(); });
    applyLabels(root);
    this.paint();
  }

  private onChange(e: Event): void {
    const n = e.target as HTMLInputElement | HTMLSelectElement;
    const id = n.dataset.w;
    if (!id) return;
    const o = this.ctl.ops;
    const raw = n.value;
    const v = Number(raw);
    if (id === 'mesh') { o.setMesh(v); return; }
    if (id === 'target') { if (raw !== '') o.addTarget(v); n.value = ''; return; }
    if (id === 'fileMesh') { o.xfer.fileMesh = v; return; }
    if (id === 'xsource') { o.xfer.source = v; this.ctl.emit(); return; }
    if (id === 'xtarget') { o.xfer.target = v; this.ctl.emit(); return; }
    if (id === 'association' || id === 'matching') { o.xfer[id] = raw; return; }
    if (id === 'pasteMode' || id === 'missing' || id === 'gradType') { o.params[id] = raw; return; }
    if (!Number.isFinite(v)) { this.paint(); return; }
    const lo = Number(n.getAttribute('min'));
    const hi = Number(n.getAttribute('max'));
    const c = Math.min(hi, Math.max(lo, v));
    if (id === 'distance' || id === 'angle' || id === 'smooth') o.xfer[id] = id === 'smooth' ? Math.round(c) : c;
    else if (id === 'rings' || id === 'iterations' || id === 'steps') o.params[id] = Math.round(c);
    else if (id === 'amount' || id === 'gradValue' || id === 'gradStrength' || id === 'offset' || id === 'gain') o.params[id] = c;
    this.paint();
  }

  private onClick(e: MouseEvent): void {
    const tg = (e.target as HTMLElement).closest<HTMLButtonElement>('.frg-ws-toggle');
    const id = tg?.dataset.w;
    const o = this.ctl.ops;
    if (tg && id) {
      const next = tg.getAttribute('aria-pressed') !== 'true';
      if (id === 'inpaint') o.xfer.inpaint = next; else if (id === 'fit') o.xfer.fit = next; else if (id === 'allJoints') o.params.allJoints = next;
      this.paint();
      return;
    }
    const b = (e.target as HTMLElement).closest<HTMLButtonElement>('[data-wact]');
    switch (b?.dataset.wact) {
      case 'clear': o.clear(); break;
      case 'hammer': void o.hammer(); break;
      case 'move': void o.move(); break;
      case 'copy': void o.copy(); break;
      case 'paste': void o.paste(); break;
      case 'transfer': void o.applyTransfer(); break;
      case 'file': void o.chooseFile(); break;
      case 'gradient': o.startGradient(); break;
      case 'invert': void o.invert(); break;
      case 'levels': void o.levels(); break;
      case 'quantize': void o.quantize(); break;
      default: break;
    }
  }

  private fill(sel: HTMLSelectElement, items: Array<[string, string]>, key: string, blank?: string): void {
    if (sel.dataset.k === key) return;
    sel.dataset.k = key;
    sel.textContent = '';
    if (blank !== undefined) sel.add(new Option(blank, ''));
    for (const [v, l] of items) sel.add(new Option(l, v));
  }

  private setNum(id: string, v: number): void {
    setValue(this.nodes.get(id) as HTMLInputElement, String(Math.round(v * 1000) / 1000));
  }

  private setRng(id: string, v: number): void {
    const r = this.nodes.get(id) as HTMLInputElement;
    setValue(r, String(v));
    setText(this.outs.get(id) ?? null, v.toFixed(2));
  }

  private setTog(id: string, on: boolean, off: boolean): void {
    const b = this.nodes.get(id) as HTMLButtonElement;
    setClass(b, 'is-on', on);
    const s = on ? 'true' : 'false';
    if (b.getAttribute('aria-pressed') !== s) b.setAttribute('aria-pressed', s);
    setText(q(b, 'span'), on ? t('On') : t('Off'));
    setDisabled(b, off);
  }

  private paint(): void {
    const c = this.ctl;
    if (!c.painting) return;
    const o = c.ops;
    const idle = !c.bound || c.busy;
    const meshes = c.summary?.meshes ?? [];
    const mk = meshes.map((m) => m.name).join('|');
    if (mk !== this.meshKey) {
      this.meshKey = mk;
      const items = meshes.map((m, i): [string, string] => [String(i), m.name || `${t('Mesh')} ${i + 1}`]);
      this.fill(this.nodes.get('mesh') as HTMLSelectElement, [[String(ALL_MESHES), t('All meshes')], ...items], `${mk}#mesh#${t('All meshes')}`);
      this.fill(this.nodes.get('xtarget') as HTMLSelectElement, items, `${mk}#xtarget`);
      this.fill(this.nodes.get('xsource') as HTMLSelectElement, [...items, [String(FILE_SOURCE), t('Another file')]], `${mk}#xsource`);
    }
    const jk = c.joints.map((j) => j.name).join('|');
    if (jk !== this.jointKey) {
      this.jointKey = jk;
      this.fill(this.nodes.get('target') as HTMLSelectElement, c.joints.map((j): [string, string] => [String(j.index), j.name]), jk, t('Add a joint'));
    }
    const fromFile = o.xfer.source === FILE_SOURCE;
    if (o.xfer.target === o.xfer.source && meshes.length > 1) o.xfer.target = (o.xfer.source + 1) % meshes.length;
    setValue(this.nodes.get('mesh') as HTMLSelectElement, String(o.activeMesh));
    setValue(this.nodes.get('xsource') as HTMLSelectElement, String(o.xfer.source));
    setValue(this.nodes.get('xtarget') as HTMLSelectElement, String(o.xfer.target));
    for (const [id, b] of this.modes) { const on = id === o.selectMode; setClass(b, 'is-on', on); b.setAttribute('aria-pressed', on ? 'true' : 'false'); setDisabled(b, idle); }
    const n = o.selectedCount;
    setText(this.count, n ? `${n.toLocaleString()}${o.selectedMeshes > 1 ? ` · ${tn(o.selectedMeshes, '{n} mesh', '{n} meshes')}` : ''}` : t('All'));
    setDisabled(this.clearBtn, idle || !n);
    setValue(this.nodes.get('association') as HTMLSelectElement, o.xfer.association);
    setValue(this.nodes.get('matching') as HTMLSelectElement, o.xfer.matching);
    setValue(this.nodes.get('pasteMode') as HTMLSelectElement, o.params.pasteMode);
    setValue(this.nodes.get('missing') as HTMLSelectElement, o.params.missing);
    setValue(this.nodes.get('gradType') as HTMLSelectElement, o.params.gradType);
    this.setNum('distance', o.xfer.distance);
    this.setNum('angle', o.xfer.angle);
    this.setNum('smooth', o.xfer.smooth);
    const fm = o.xfer.fileMeshes;
    const fk = fm.map((m) => `${m.index}:${m.name}:${m.vertices}`).join('|');
    const fs = o.xfer.fileState;
    const holder = fs === 'reading' ? t('Reading the file') : fs === 'failed' ? t('No meshes read') : t('Choose a file first');
    this.fill(this.nodes.get('fileMesh') as HTMLSelectElement, fm.length ? fm.map((m): [string, string] => [String(m.index), `${m.name || `${t('Mesh')} ${m.index + 1}`} · ${tn(m.vertices, '{n} vertex', '{n} vertices')}${m.skinned ? '' : ` · ${t('not skinned')}`}`]) : [['', holder]], `${fk}#${fm.length}#${holder}`);
    setValue(this.nodes.get('fileMesh') as HTMLSelectElement, fm.length ? String(o.xfer.fileMesh) : '');
    setText(this.fileNote, o.xfer.fileState === 'failed' ? o.xfer.fileError || t('This engine cannot list the meshes of a file') : '');
    this.setTog('fit', o.xfer.fit, idle || !fromFile);
    this.setNum('rings', o.params.rings);
    this.setNum('iterations', o.params.iterations);
    this.setNum('offset', o.params.offset);
    this.setNum('gain', o.params.gain);
    this.setNum('steps', o.params.steps);
    this.setRng('amount', o.params.amount);
    this.setRng('gradValue', o.params.gradValue);
    this.setRng('gradStrength', o.params.gradStrength);
    this.setTog('inpaint', o.xfer.inpaint, idle);
    this.setTog('allJoints', o.params.allJoints, idle);
    for (const [id, node] of this.nodes) if (id !== 'inpaint' && id !== 'allJoints' && id !== 'fit') setDisabled(node as HTMLInputElement, idle || (id === 'fileMesh' && !fromFile));
    setText(q(this.card.parentElement as HTMLElement, '[data-file]'), fromFile ? o.xfer.fileName || '-' : '-');
    setText(q(this.chips.parentElement as HTMLElement, '[data-source]'), c.joint === null ? '-' : c.jointName(c.joint));
    patchList(this.chips, o.targets, {
      key: (j) => String(j),
      create: () => el(`<button type="button" class="frg-ws-mini frg-ws-chip"><span class="frg-ws-chip-n"></span><span class="frg-ws-chip-x" aria-hidden="true">${icon('close', 10)}</span></button>`),
      update: (node, j) => { setText(q(node, '.frg-ws-chip-n'), c.jointName(j)); setTitle(node, t('Remove')); },
    });
    const joint = c.joint !== null;
    const meshesOk = fromFile ? o.xfer.file !== '' && o.xfer.fileState === 'ready' && o.xfer.fileMeshes.length > 0 : meshes.length > 1 && o.xfer.source !== o.xfer.target;
    setDisabled(this.acts.get('file') as HTMLButtonElement, idle || !fromFile);
    setDisabled(this.acts.get('hammer') as HTMLButtonElement, idle || !n);
    setDisabled(this.acts.get('move') as HTMLButtonElement, idle || !joint || !o.targets.length);
    setDisabled(this.acts.get('copy') as HTMLButtonElement, idle || o.selectedMeshes !== 1);
    setTitle(this.acts.get('copy') as HTMLButtonElement, o.selectedMeshes > 1 ? t('Copy works on one mesh at a time') : '');
    setDisabled(this.acts.get('paste') as HTMLButtonElement, idle || !o.copied);
    setDisabled(this.acts.get('transfer') as HTMLButtonElement, idle || !meshesOk);
    setDisabled(this.acts.get('gradient') as HTMLButtonElement, idle || !joint);
    for (const id of ['invert', 'levels']) setDisabled(this.acts.get(id) as HTMLButtonElement, idle || !joint);
    setDisabled(this.acts.get('quantize') as HTMLButtonElement, idle || (!joint && !o.params.allJoints));
    setClass(this.acts.get('gradient') as HTMLButtonElement, 'is-on', o.picking);
    setText(this.copied, o.copied ? tn(o.copied, '{n} row copied', '{n} rows copied') : '');
    setText(this.gradNote, o.gradient === 'a' ? t('Click the start point on the model') : o.gradient === 'b' ? t('Click the end point on the model') : '');
    const r = o.last;
    setText(this.status, r ? `${tn(r.changed, '{n} vertex changed', '{n} vertices changed')}${r.skipped ? ` · ${tn(r.skipped, '{n} skipped, joint locked', '{n} skipped, joint locked')}` : ''}` : '');
    const x = o.transfer;
    setText(q(this.card, '[data-matched]'), x ? `${(x.matched * 100).toFixed(1)} %` : '-');
    setText(q(this.card, '[data-lowest]'), x ? x.minBefore.toFixed(3) : '-');
    setText(q(this.card, '[data-mapn]'), x ? String(x.map.length) : '-');
    this.slots.forEach((s, i) => {
      const m = x?.map[i];
      const more = x && i === SLOTS - 1 && x.map.length > SLOTS ? x.map.length - SLOTS + 1 : 0;
      setText(s, m ? (more ? `+${more} ${t('more')}` : `${m.from} → ${m.to}`) : '');
    });
    setHidden(this.card, false);
  }
}
