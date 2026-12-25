import './motion.css';
import '../export/export.css';
import type { ShellDeps } from '../../shell/deps';
import { el, patchList, q, setClass, setDisabled, setHidden, setStyleVar, setText, setValue } from '../../ui/dom';
import { onLanguage, t, tn } from '../../ui/i18n';
import { applyLabels, opt, row } from '../skin/labels';
import type { RigController } from '../rig';
import type { AddonInfo } from '../lipsync/types';
import { ExportData } from '../export/controller';
import { AXILLA_LABEL, AXILLAS, BAKE_MODES, FMT_LABEL, FMT_ORDER, PLAIN, POSE_MODES, readRun, SKIN_BAKES, TEXTURE_MODES, type Finding, type Fmt, type PoseBake, type Profile, type TextureReport } from '../export/types';
import { AddonMissing, installUsd, postUsd, removeUsd, usdAddon } from '../export/usd';

const SEL_KEY = 'formrig.export.target';
const OPT_KEY = 'formrig.export.options';
const SEV_ORDER: Record<Finding['severity'], number> = { error: 0, warning: 1, info: 2 };
const AXIS: Array<[string, string]> = [['y_up', 'Y up'], ['z_up', 'Z up']];
const UNIT: Array<[string, string]> = [['m', 'Metres'], ['cm', 'Centimetres']];
const INFL: Array<[string, string]> = [['keep', 'Keep'], ['4', '4 per vertex'], ['8', '8 per vertex'], ['12', '12 per vertex']];

interface Chosen { axis: string; unit: string; influences: string; pose: string; skin_bake: string; arm: string; textures: string; bake_mode: string; axilla: string }

const META_KEY = 'formrig.motion.vrmmeta';
const FLAGS: Array<{ id: string; label: string }> = [
  { id: 'allowRedistribution', label: 'Allow redistribution' },
  { id: 'allowExcessivelyViolentUsage', label: 'Violent use' },
  { id: 'allowExcessivelySexualUsage', label: 'Sexual use' },
  { id: 'allowPoliticalOrReligiousUsage', label: 'Political or religious use' },
  { id: 'allowAntisocialOrHateUsage', label: 'Hateful use' },
];
const CHOICES: Array<{ id: string; label: string; items: Array<[string, string]> }> = [
  { id: 'avatarPermission', label: 'Avatar permission', items: [['onlyAuthor', 'Only the author'], ['onlySeparatelyLicensedPerson', 'Licensed persons'], ['everyone', 'Everyone']] },
  { id: 'commercialUsage', label: 'Commercial use', items: [['personalNonProfit', 'Personal, non-profit'], ['personalProfit', 'Personal, profit'], ['corporation', 'Corporation']] },
  { id: 'creditNotation', label: 'Credit', items: [['required', 'Required'], ['unnecessary', 'Not needed']] },
  { id: 'modification', label: 'Modification', items: [['prohibited', 'Prohibited'], ['allowModification', 'Allowed'], ['allowModificationRedistribution', 'Allowed with redistribution']] },
];
const TEXTS: Array<{ id: string; label: string }> = [
  { id: 'name', label: 'Name' },
  { id: 'version', label: 'Version' },
  { id: 'authors', label: 'Authors' },
  { id: 'copyrightInformation', label: 'Copyright' },
  { id: 'contactInformation', label: 'Contact' },
  { id: 'licenseUrl', label: 'Licence URL' },
];

interface Meta { [key: string]: string | boolean }

const DEFAULTS: Meta = {
  name: '', version: '1.0', authors: '', copyrightInformation: '', contactInformation: '',
  licenseUrl: 'https://vrm.dev/licenses/1.0/', avatarPermission: 'onlyAuthor', commercialUsage: 'personalNonProfit',
  creditNotation: 'required', modification: 'prohibited', allowRedistribution: false,
  allowExcessivelyViolentUsage: false, allowExcessivelySexualUsage: false, allowPoliticalOrReligiousUsage: false, allowAntisocialOrHateUsage: false,
};

function loadMeta(): Meta {
  try {
    const raw = localStorage.getItem(META_KEY);
    return raw ? { ...DEFAULTS, ...(JSON.parse(raw) as Meta), licenseUrl: DEFAULTS.licenseUrl } : { ...DEFAULTS };
  } catch { return { ...DEFAULTS }; }
}

const message = (err: unknown): string => (err instanceof Error ? err.message : String(err));

function bakeText(b: PoseBake | null): string {
  if (!b) return '';
  const parts: string[] = [];
  if (b.before !== null && b.after !== null) parts.push(`${t('Arms')} ${b.before.toFixed(1)} ${t('to')} ${b.after.toFixed(1)} ${t('deg')}`);
  if (b.moved > 0) parts.push(tn(b.moved, '{n} vertex moved', '{n} vertices moved'));
  if (b.armpit !== null && !b.axilla && b.bakeMode !== 'reorient') parts.push(`${t('Armpit volume')} ${Math.round(b.armpit * 100)} %`);
  if (b.pinch && b.bakeMode !== 'reorient') parts.push(t('The armpit may pinch. Try the volume keeping skin or a smaller arm angle.'));
  return parts.join(' · ');
}

function textureText(x: TextureReport | null): string {
  if (!x || (x.attached === 0 && x.dropped.length === 0)) return '';
  const parts = [tn(x.attached, '{n} texture written', '{n} textures written')];
  if (x.folder) parts.push(`${t('Folder')} ${x.folder}`);
  if (x.dropped.length) parts.push(`${t('Left out')}: ${x.dropped.join(', ')}`);
  return parts.join(' · ');
}

function loadChosen(): Chosen {
  const d: Chosen = { axis: '', unit: '', influences: 'keep', pose: 'auto', skin_bake: 'dqs', arm: '45', textures: 'copy', bake_mode: 'repose', axilla: 'auto' };
  try {
    const raw = localStorage.getItem(OPT_KEY);
    return raw ? { ...d, ...(JSON.parse(raw) as Partial<Chosen>) } : d;
  } catch { return d; }
}

function loadSel(): string {
  try { return localStorage.getItem(SEL_KEY) ?? 'plain:glb'; } catch { return 'plain:glb'; }
}

const isPlain = (p: Profile): boolean => p.id.startsWith('plain:');
const unverifiedLine = (p: Profile): string => t('Not yet verified in {target}').split('{target}').join(p.label);

export class ExportPane {
  private sel = loadSel();
  private fmt: Fmt = 'glb';
  private chosen: Chosen = loadChosen();
  private meta: Meta = loadMeta();
  private readonly data: ExportData;
  private entries: Profile[] = PLAIN;
  private findings: Finding[] = [];
  private checked = false;
  private checking = false;
  private usd: AddonInfo | null = null;
  private usdBusy = '';
  private usdText = '';
  private fraction = 0;
  private busy = false;
  private status = '';
  private timer = 0;
  private readonly targets: HTMLElement;
  private readonly note: HTMLElement;
  private readonly metaBox: HTMLElement;
  private readonly optsBox: HTMLElement;
  private readonly poseNote: HTMLElement;
  private readonly axillaCard: HTMLElement;
  private lastBake: PoseBake | null = null;
  private readonly arm: HTMLInputElement;
  private readonly picks = new Map<string, HTMLSelectElement>();
  private readonly usdBox: HTMLElement;
  private readonly usdLabel: HTMLElement;
  private readonly usdBar: HTMLElement;
  private readonly usdBtn: HTMLButtonElement;
  private readonly checkBtn: HTMLButtonElement;
  private readonly sum: HTMLElement;
  private readonly texts = new Map<string, HTMLInputElement>();
  private readonly choices = new Map<string, HTMLSelectElement>();
  private readonly flags = new Map<string, HTMLButtonElement>();
  private readonly run: HTMLButtonElement;
  private readonly out: HTMLElement;
  private readonly issueList: HTMLElement;
  private readonly issueNote: HTMLElement;
  private ticket = 0;
  private source: string | null = null;
  private held: Meta | null = null;
  private given = false;
  private docName = '';
  private fromVrm = false;

  constructor(host: HTMLElement, private readonly deps: ShellDeps, private readonly rig: RigController) {
    this.data = new ExportData(deps);
    host.insertAdjacentHTML('beforeend',
      '<div class="frg-ws-exp">' +
      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="Export"></span></div>' +
      '<div class="frg-ws-list frg-ws-exp-targets" role="listbox"></div>' +
      '<div class="frg-ws-exp-note"><span class="frg-ws-exp-note-text"></span><span class="frg-ws-exp-note-unv"></span></div>' +
      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="Options"></span></div>' +
      '<div class="frg-ws-block frg-ws-exp-opts">' +
      row('Format', `<select class="cv-input frg-ws-dsel" data-native data-pick="format" aria-label="Format">${FMT_ORDER.map((f) => `<option value="${f}">${FMT_LABEL[f]}</option>`).join('')}</select>`) +
      row('Axis', `<select class="cv-input frg-ws-dsel" data-native data-pick="axis" aria-label="Axis">${AXIS.map(([v, l]) => opt(v, l)).join('')}</select>`) +
      row('Unit', `<select class="cv-input frg-ws-dsel" data-native data-pick="unit" aria-label="Unit">${UNIT.map(([v, l]) => opt(v, l)).join('')}</select>`) +
      row('Influences', `<select class="cv-input frg-ws-dsel" data-native data-pick="influences" aria-label="Influences">${INFL.map(([v, l]) => opt(v, l)).join('')}</select>`) +
      row('Pose', `<select class="cv-input frg-ws-dsel" data-native data-pick="pose" aria-label="Pose">${POSE_MODES.map(([v, l]) => opt(v, l)).join('')}</select>`) +
      row('Arm angle (deg)', '<input type="number" class="cv-input frg-ws-num" data-arm min="10" max="80" step="1" aria-label="Arm angle (deg)">') +
      row('Textures', `<select class="cv-input frg-ws-dsel" data-native data-pick="textures" aria-label="Textures">${TEXTURE_MODES.map(([v, l]) => opt(v, l)).join('')}</select>`) +
      row('Posing skin', `<select class="cv-input frg-ws-dsel" data-native data-pick="skin_bake" aria-label="Posing skin">${SKIN_BAKES.map(([v, l]) => opt(v, l)).join('')}</select>`) +
      row('Pose applies to', `<select class="cv-input frg-ws-dsel" data-native data-pick="bake_mode" aria-label="Pose applies to">${BAKE_MODES.map(([v, l]) => opt(v, l)).join('')}</select>`) +
      row('Armpit repair', `<select class="cv-input frg-ws-dsel" data-native data-pick="axilla" aria-label="Armpit repair">${AXILLAS.map(([v, l]) => opt(v, l)).join('')}</select>`) +
      '<div class="frg-ws-note frg-ws-exp-posenote"></div>' +
      `<div class="frg-ws-exp-axilla">${'<span class="frg-ws-k"></span><span class="frg-ws-v"></span>'.repeat(4)}</div>` +
      '</div>' +
      '<div class="frg-ws-exp-usd" data-off="1"><div class="frg-ws-exp-usd-main"><div class="frg-ws-exp-usd-text"></div><div class="frg-ws-exp-bar"><i></i></div></div>' +
      '<button type="button" class="frg-ws-act" data-act="usd" data-off="1"><span></span></button></div>' +
      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="Check"></span><button type="button" class="frg-ws-act frg-ws-exp-checkbtn" data-act="check"><span data-t="Check"></span></button></div>' +
      '<div class="frg-ws-exp-issues"><div class="frg-ws-list frg-ws-exp-issuelist"></div><div class="frg-ws-note frg-ws-exp-issuenote"></div></div>' +
      '<div class="frg-ws-exp-sum"></div>' +
      '<div class="frg-ws-exp-run"><button type="button" class="frg-ws-act is-primary frg-ws-wide" data-act="export"><span data-t="Export"></span></button></div>' +
      '<div class="frg-ws-exp-status"></div>' +
      '<div class="frg-ws-gof-host"></div>' +
      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="VRM meta"></span></div>' +
      '<div class="frg-ws-block frg-ws-exp-meta">' +
      TEXTS.map((x) => row(x.label, `<input type="text" class="cv-input frg-ws-text" data-text="${x.id}" spellcheck="false" autocomplete="off" aria-label="${x.label}">`)).join('') +
      CHOICES.map((c) => row(c.label, `<select class="cv-input frg-ws-dsel" data-native data-choice="${c.id}" aria-label="${c.label}">${c.items.map(([v, l]) => opt(v, l)).join('')}</select>`)).join('') +
      `<div class="frg-ws-vols">${FLAGS.map((f) => `<button type="button" class="frg-ws-toggle" data-flag="${f.id}" aria-pressed="false" data-t="${f.label}"></button>`).join('')}</div>` +
      '</div>' +
      '<div data-host="game-export"></div>' +
      '</div>');
    const root = q(host, '.frg-ws-exp');
    this.targets = q(root, '.frg-ws-exp-targets');
    this.optsBox = q(root, '.frg-ws-exp-opts');
    this.poseNote = q(root, '.frg-ws-exp-posenote');
    this.axillaCard = q(root, '.frg-ws-exp-axilla');
    this.arm = q(root, '[data-arm]');
    this.arm.addEventListener('change', () => {
      const v = this.arm.valueAsNumber;
      if (Number.isFinite(v)) { this.chosen = { ...this.chosen, arm: String(Math.min(80, Math.max(10, Math.round(v)))) }; this.store(OPT_KEY, JSON.stringify(this.chosen)); this.schedule(); }
      this.paint();
    });
    root.querySelectorAll<HTMLSelectElement>('[data-pick]').forEach((n) => this.picks.set(n.dataset.pick ?? '', n));
    this.usdBox = q(root, '.frg-ws-exp-usd');
    this.usdLabel = q(root, '.frg-ws-exp-usd-text');
    this.usdBar = q(root, '.frg-ws-exp-bar');
    this.usdBtn = q(root, '[data-act="usd"]');
    this.checkBtn = q(root, '[data-act="check"]');
    this.sum = q(root, '.frg-ws-exp-sum');
    this.note = q(root, '.frg-ws-exp-note');
    this.metaBox = q(root, '.frg-ws-exp-meta');
    root.querySelectorAll<HTMLInputElement>('[data-text]').forEach((n) => this.texts.set(n.dataset.text ?? '', n));
    root.querySelectorAll<HTMLSelectElement>('[data-choice]').forEach((n) => this.choices.set(n.dataset.choice ?? '', n));
    root.querySelectorAll<HTMLButtonElement>('[data-flag]').forEach((n) => this.flags.set(n.dataset.flag ?? '', n));
    const licence = this.texts.get('licenseUrl');
    if (licence) licence.readOnly = true;
    this.run = q(root, '[data-act="export"]');
    this.out = q(root, '.frg-ws-exp-status');
    this.issueList = q(root, '.frg-ws-exp-issuelist');
    this.issueNote = q(root, '.frg-ws-exp-issuenote');

    this.targets.addEventListener('click', (e) => {
      const node = (e.target as HTMLElement).closest<HTMLButtonElement>('[data-key]');
      if (node && !node.disabled) this.select(node.dataset.key ?? '');
    });
    for (const [id, n] of this.picks) {
      n.addEventListener('change', () => {
        if (id === 'format') { this.fmt = n.value as Fmt; this.schedule(); } else { this.chosen = { ...this.chosen, [id]: n.value }; this.store(OPT_KEY, JSON.stringify(this.chosen)); this.schedule(); }
        this.paint();
      });
    }
    this.checkBtn.addEventListener('click', () => { void this.check(); });
    this.usdBtn.addEventListener('click', () => { void this.usdAction(); });
    for (const [id, n] of this.texts) n.addEventListener('input', () => { this.keep(id, n.value); });
    for (const [id, n] of this.choices) n.addEventListener('change', () => { this.keep(id, n.value); });
    for (const [id, b] of this.flags) b.addEventListener('click', () => { this.keep(id, this.meta[id] !== true); this.paint(); });
    this.run.addEventListener('click', () => { void this.export(); });

    deps.engine.onEngineChanged((e) => { if (/^file[._](new|import|open)$/.test(e.name)) this.source = null; });
    rig.onChange(() => this.paint());
    onLanguage(() => { applyLabels(host); this.paint(); });
    applyLabels(host);
    void this.load();
    this.paint();
  }

  private async load(): Promise<void> {
    try { await this.data.load(); } catch { return; }
    this.entries = [...PLAIN, ...this.data.profiles];
    if (!this.entries.some((e) => e.id === this.sel)) this.sel = 'plain:glb';
    this.syncFmt();
    this.paint();
    void this.refreshUsd();
    this.schedule();
  }

  private current(): Profile {
    return this.entries.find((e) => e.id === this.sel) ?? PLAIN[0];
  }

  private syncFmt(): void {
    const p = this.current();
    if (!p.formats.includes(this.fmt)) this.fmt = p.formats[0];
  }

  private select(id: string): void {
    if (id === this.sel) return;
    this.sel = id;
    this.store(SEL_KEY, id);
    this.syncFmt();
    this.findings = [];
    this.checked = false;
    this.status = '';
    this.lastBake = null;
    this.paint();
    void this.refreshUsd();
    this.schedule();
  }

  private schedule(): void {
    window.clearTimeout(this.timer);
    this.timer = window.setTimeout(() => { void this.check(); }, 350);
  }

  private store(key: string, value: string): void {
    try { localStorage.setItem(key, value); } catch { return; }
  }

  private keep(id: string, value: string | boolean): void {
    this.meta[id] = value;
    if (!this.given) this.store(META_KEY, JSON.stringify({ ...loadMeta(), [id]: value }));
  }

  setSummary(doc: { name: string; source_format?: string | null } | null): void {
    this.fromVrm = doc?.source_format === 'vrm';
    const base = doc ? doc.name.replace(/\.[^.]+$/, '') : '';
    if (base && base !== this.docName) {
      this.docName = base;
      if (!this.held) { this.meta.name = base; this.paint(); }
    }
    this.schedule();
  }

  private take(m: Record<string, unknown> | undefined, stored: boolean): void {
    if (!m) return;
    const source = stored ? JSON.stringify(m) : this.fromVrm ? 'vrm' : `:${this.docName}`;
    if (source === this.source) return;
    this.source = source;
    const form: Meta = stored ? { ...DEFAULTS, version: '' } : this.fromVrm ? { ...DEFAULTS } : loadMeta();
    if (stored) {
      for (const k of Object.keys(DEFAULTS)) {
        const v = m[k];
        if (k === 'authors' && Array.isArray(v)) form.authors = v.map(String).filter((x) => x !== 'Unknown').join(', ');
        else if (typeof v === 'string' || typeof v === 'boolean') form[k] = v;
      }
    } else form.name = this.docName;
    this.held = stored ? { ...form } : null;
    this.given = stored || this.fromVrm;
    this.meta = form;
    for (const [id, n] of this.texts) if (n.value !== form[id]) n.value = String(form[id]);
  }

  private async syncMeta(mine: number): Promise<void> {
    if (!this.data.caps.vrm || !this.rig.hasMesh || (this.source !== null && this.fmt !== 'vrm')) return;
    const r = await this.data.vrm();
    if (mine === this.ticket) this.take(r.meta, r.stored);
  }

  private checkable(): boolean {
    return isPlain(this.current()) ? this.fmt === 'vrm' && this.data.caps.vrm : this.data.caps.check;
  }

  private async check(): Promise<void> {
    window.clearTimeout(this.timer);
    const p = this.current();
    const mine = ++this.ticket;
    if (!this.rig.hasMesh || !this.checkable()) {
      this.findings = [];
      this.checked = false;
      this.checking = false;
      this.paint();
      try { await this.syncMeta(mine); } catch (err) { if (mine === this.ticket) this.status = message(err); }
      if (mine === this.ticket) this.paint();
      return;
    }
    this.checking = true;
    this.paint();
    try {
      if (isPlain(p)) {
        const r = await this.data.vrm();
        if (mine !== this.ticket) return;
        this.findings = r.findings;
        this.take(r.meta, r.stored);
      } else {
        await this.syncMeta(mine);
        const found = await this.data.check(p.id, this.options(p));
        if (mine !== this.ticket) return;
        this.findings = [...found].sort((a, b) => SEV_ORDER[a.severity] - SEV_ORDER[b.severity]);
      }
      this.checked = true;
      this.status = '';
    } catch (err) {
      if (mine !== this.ticket) return;
      this.findings = [];
      this.checked = false;
      this.status = message(err);
    }
    this.checking = false;
    this.paint();
  }

  private options(p: Profile): Record<string, unknown> {
    const o: Record<string, unknown> = {};
    if (isPlain(p)) return o;
    if (p.free.includes('axis') && this.chosen.axis) o.axis = this.chosen.axis;
    if (p.free.includes('unit') && this.chosen.unit) o.unit = this.chosen.unit;
    if (p.allowed.includes(Number(this.chosen.influences))) o.influences = Number(this.chosen.influences);
    if (p.formats.length > 1) o.format = this.fmt;
    const keys = this.data.optionKeys;
    if (p.aPose && this.chosen.pose !== 'auto' && keys.has('pose')) {
      o.pose = this.chosen.pose;
      if (this.chosen.pose === 'a' && keys.has('a_degrees')) o.a_degrees = Number(this.chosen.arm);
    }
    if (p.aPose && this.chosen.skin_bake !== 'dqs' && keys.has('skin_bake')) o.skin_bake = this.chosen.skin_bake;
    if (p.aPose && this.chosen.bake_mode !== 'repose' && keys.has('bake_mode')) o.bake_mode = this.chosen.bake_mode;
    if (p.aPose && this.chosen.bake_mode === 'repose' && this.chosen.axilla !== 'auto' && keys.has('axilla')) o.axilla = this.chosen.axilla;
    if (this.fmt === 'fbx' && this.chosen.textures !== 'copy' && keys.has('textures')) o.textures = this.chosen.textures;
    return o;
  }

  private shown(p: Profile): Array<[string, string, boolean]> {
    if (isPlain(p)) return [['axis', p.axis, true], ['unit', p.unit, true], ['influences', 'keep', true]];
    const base = this.fmt === 'fbx' && p.fbx ? p.fbx : p;
    const infl = p.allowed.includes(Number(this.chosen.influences)) ? this.chosen.influences : String(p.influences ?? p.allowed[0] ?? 'keep');
    return [
      ['axis', p.free.includes('axis') && this.chosen.axis ? this.chosen.axis : base.axis, !p.free.includes('axis')],
      ['unit', p.free.includes('unit') && this.chosen.unit ? this.chosen.unit : base.unit, !p.free.includes('unit')],
      ['influences', infl, p.allowed.length < 2],
    ];
  }

  private async refreshUsd(): Promise<void> {
    if (this.fmt !== 'usd' && !this.entries.some((e) => e.formats.includes('usd'))) return;
    this.usd = await usdAddon();
    this.paint();
  }

  private async install(): Promise<boolean> {
    const info = this.usd;
    if (!info) return false;
    if (!info.available) throw new Error(info.note || t('This add-on is not available on this platform'));
    this.usdBusy = 'install';
    this.fraction = 0;
    this.paint();
    try {
      const ok = await installUsd(info, (f, text) => { this.fraction = f; this.usdText = text; this.paint(); });
      this.usd = await usdAddon();
      return ok && this.usd?.installed === true;
    } finally {
      this.usdBusy = '';
      this.fraction = 0;
      this.paint();
    }
  }

  private async usdAction(): Promise<void> {
    const info = this.usd;
    if (!info || this.usdBusy) return;
    try {
      if (info.installed) {
        this.usdBusy = 'remove';
        this.usdText = t('Removing');
        this.paint();
        await removeUsd(info);
        this.usd = await usdAddon();
      } else await this.install();
    } catch (err) {
      this.status = message(err);
      this.deps.toast(message(err), 'error');
    } finally {
      this.usdBusy = '';
      this.paint();
    }
  }

  private async ensureUsd(): Promise<boolean> {
    this.usd = await usdAddon();
    if (!this.usd || this.usd.installed) return true;
    if (await this.install()) return true;
    this.status = t('Install cancelled');
    return false;
  }

  private async sendUsd(route: string, path: string): Promise<void> {
    try { await postUsd(route, path); return; } catch (err) { if (!(err instanceof AddonMissing)) throw err; }
    if (!(await this.ensureUsd())) throw new Error(t('Install cancelled'));
    await postUsd(route, path);
  }

  private payload(): Record<string, unknown> {
    const m = this.meta;
    const authors = String(m.authors).split(',').map((s) => s.trim()).filter(Boolean);
    const out: Record<string, unknown> = {};
    for (const k of Object.keys(DEFAULTS)) {
      if (this.held && this.held[k] === m[k]) continue;
      const value = k === 'authors' ? (authors.length ? authors : null) : typeof m[k] === 'boolean' || String(m[k]).trim() !== '' ? m[k] : null;
      if (this.held || value !== null) out[k] = value;
    }
    return out;
  }

  private async export(): Promise<void> {
    if (this.busy) return;
    this.busy = true;
    this.paint();
    try {
      const p = this.current();
      if (this.fmt === 'vrm') {
        const now = await this.data.vrm();
        this.take(now.meta, now.stored);
        this.paint();
        const form = { ...this.meta };
        const fields = this.payload();
        if (Object.keys(fields).length) {
          const reply = await this.deps.engine.call<{ meta?: Record<string, unknown> }>('vrm.meta.set', fields);
          this.source = JSON.stringify(reply.meta ?? null);
          this.held = form;
        }
        await this.check();
      }
      this.status = '';
      if (isPlain(p)) await this.deps.commands.call(`file.export_${this.fmt}`);
      else if (this.fmt !== 'usd' || (await this.ensureUsd())) {
        const done = await this.deps.commands.call('file.export_profile', { profile: p.id, format: this.fmt, options: this.options(p), route: (route: string, path: string) => this.sendUsd(route, path) });
        const reply = done.ran && done.result ? readRun(done.result) : null;
        if (reply?.findings.length) {
          this.findings = [...reply.findings].sort((a, b) => SEV_ORDER[a.severity] - SEV_ORDER[b.severity]);
          this.checked = true;
        }
        if (reply) this.lastBake = reply.bake;
        if (reply) this.status = reply.written ? [...reply.fixed, bakeText(reply.bake), textureText(reply.textures)].filter(Boolean).join(' · ') : reply.message;
      }
    } catch (err) {
      this.status = message(err);
      this.deps.toast(message(err), 'error');
    } finally {
      this.busy = false;
      this.paint();
    }
  }

  private paintAxilla(): void {
    const b = this.lastBake;
    const a = b?.axilla ?? null;
    const re = b?.bakeMode === 'reorient';
    const two = (v: number | null): string => (v === null ? '-' : v.toFixed(2));
    const side = (s: { side: string; volumeBefore: number | null; volumeAfter: number | null }): string => `${t(s.side === 'left' ? 'Left' : 'Right')} ${two(s.volumeBefore)} ${t('to')} ${two(s.volumeAfter)}`;
    const mins = a?.sides.map((s) => s.minAfter).filter((x): x is number => x !== null) ?? [];
    const maxs = a?.sides.map((s) => s.maxAfter).filter((x): x is number => x !== null) ?? [];
    const flips = a?.sides.reduce((n, s) => n + (s.flips ?? 0), 0) ?? 0;
    const method = re ? t('Mesh kept as it is') : a ? `${t(AXILLA_LABEL[a.mode] ?? a.mode)}${a.iterations > 0 && (a.mode === 'smooth' || a.mode === 'ddm' || a.mode === 'fit') ? `, ${tn(a.iterations, '{n} pass', '{n} passes')}` : ''}` : '-';
    const rows: Array<[string, string]> = [
      ['Armpit method', b ? method : '-'],
      ['Armpit volume', a && a.sides.length ? a.sides.map(side).join(' · ') : '-'],
      ['Armpit edges', mins.length && maxs.length ? `${Math.min(...mins).toFixed(2)} ${t('to')} ${Math.max(...maxs).toFixed(2)}` : '-'],
      re ? ['Bind difference', b && b.bindError !== null ? b.bindError.toExponential(1) : '-'] : ['Flipped faces', a ? String(flips) : '-'],
    ];
    const cells = Array.from(this.axillaCard.children) as HTMLElement[];
    rows.forEach(([k, v], i) => { setText(cells[i * 2] ?? null, t(k)); setText(cells[i * 2 + 1] ?? null, v); });
  }

  private paint(): void {
    const vrm = this.fmt === 'vrm';
    const p = this.current();
    const plain = isPlain(p);
    const first = this.entries[PLAIN.length]?.id;
    const fmtName = (f: Fmt): string => (f === 'usd' && this.usd && !this.usd.installed ? `${FMT_LABEL.usd} · ${t('needs the OpenUSD add-on')}` : FMT_LABEL[f]);
    patchList(this.targets, this.entries, {
      key: (e) => e.id,
      create: (e) => el(`<button type="button" class="frg-ws-item frg-ws-exp-target" role="option"><span class="frg-ws-item-main"></span><span class="frg-ws-item-meta"></span>${e.unverified.length ? '<span class="frg-ws-exp-find-fix frg-ws-exp-unv"></span>' : ''}</button>`),
      update: (node, e) => {
        setText(q(node, '.frg-ws-item-main'), e.label);
        setText(q(node, '.frg-ws-item-meta'), e.formats.map(fmtName).join(' / '));
        if (e.unverified.length) setText(q(node, '.frg-ws-exp-unv'), unverifiedLine(e));
        setClass(node, 'is-on', e.id === this.sel);
        setClass(node, 'is-first', e.id === first);
        node.setAttribute('aria-selected', e.id === this.sel ? 'true' : 'false');
        setDisabled(node as HTMLButtonElement, !e.available);
        node.title = e.available ? '' : e.reason || t('Not available in this engine');
      },
    });
    setText(q(this.note, '.frg-ws-exp-note-text'), t(p.note));
    setText(q(this.note, '.frg-ws-exp-note-unv'), p.unverified.length ? `${unverifiedLine(p)}: ${p.unverified.map((x) => t(x)).join(' ')}` : '');
    this.optsBox.dataset.off = plain ? '1' : '0';
    const fmtPick = this.picks.get('format');
    if (fmtPick) {
      setValue(fmtPick, this.fmt);
      setDisabled(fmtPick, p.formats.length < 2);
      Array.from(fmtPick.options).forEach((o) => { const off = !p.formats.includes(o.value as Fmt); if (o.disabled !== off) o.disabled = off; const name = fmtName(o.value as Fmt); if (o.text !== name) o.text = name; });
    }
    for (const [id, value, locked] of this.shown(p)) {
      const pick = this.picks.get(id);
      if (!pick) continue;
      setValue(pick, value);
      setDisabled(pick, locked);
    }
    const inflPick = this.picks.get('influences');
    if (inflPick) Array.from(inflPick.options).forEach((o) => { const off = plain ? o.value !== 'keep' : !p.allowed.includes(Number(o.value)); if (o.disabled !== off) o.disabled = off; });
    const posable = !plain && p.aPose;
    const keys = this.data.optionKeys;
    const poseOk = posable && keys.has('pose');
    const poseSel = this.picks.get('pose');
    if (poseSel) { setValue(poseSel, this.chosen.pose); setDisabled(poseSel, !poseOk); }
    const pm = this.chosen.pose;
    setText(this.poseNote, !posable || !keys.has('pose') ? '' : pm === 't' ? t('Check and export use a T pose') : pm === 'a' ? `${t('Check and export use an A pose')} · ${this.chosen.arm} ${t('deg')}` : pm === 'keep' ? t('Check and export keep the pose as it is') : t('The profile decides the pose'));
    setValue(this.arm, this.chosen.arm);
    setDisabled(this.arm, !poseOk || this.chosen.pose !== 'a' || !keys.has('a_degrees'));
    const bakeSel = this.picks.get('skin_bake');
    const reorient = this.chosen.bake_mode === 'reorient';
    if (bakeSel) { setValue(bakeSel, this.chosen.skin_bake); setDisabled(bakeSel, !posable || !keys.has('skin_bake') || reorient); }
    const modeSel = this.picks.get('bake_mode');
    if (modeSel) { setValue(modeSel, this.chosen.bake_mode); setDisabled(modeSel, !posable || !keys.has('bake_mode')); }
    const axSel = this.picks.get('axilla');
    if (axSel) { setValue(axSel, this.chosen.axilla); setDisabled(axSel, !posable || !keys.has('axilla') || reorient); }
    this.paintAxilla();
    const texSel = this.picks.get('textures');
    if (texSel) { setValue(texSel, this.chosen.textures); setDisabled(texSel, plain || this.fmt !== 'fbx' || !keys.has('textures')); }
    const usd = this.fmt === 'usd';
    this.usdBox.dataset.off = usd ? '0' : '1';
    const info = this.usd;
    const usable = !!info && (info.installed || info.available);
    setText(this.usdLabel, this.usdBusy ? this.usdText : !info ? t('Add-on status unavailable') : info.installed ? `${info.name} · ${t('Installed')}` : info.available ? `${info.name} · ${t('Not installed')}${info.sizeMb > 0 ? ` · ${Math.round(info.sizeMb)} MB` : ''}` : info.note || t('This add-on is not available on this platform'));
    setText(q(this.usdBtn, 'span'), info?.installed ? t('Remove') : t('Install'));
    this.usdBtn.dataset.off = usable ? '0' : '1';
    setDisabled(this.usdBtn, !!this.usdBusy || !usable);
    setClass(this.usdBar, 'is-on', this.usdBusy === 'install');
    setStyleVar(this.usdBar, '--p', this.fraction.toFixed(3));
    this.metaBox.dataset.off = vrm ? '0' : '1';
    for (const [id, n] of this.texts) { setValue(n, String(this.meta[id] ?? '')); setDisabled(n, !vrm); }
    for (const [id, n] of this.choices) { setValue(n, String(this.meta[id] ?? '')); setDisabled(n, !vrm); }
    for (const [id, b] of this.flags) {
      const on = this.meta[id] === true;
      setClass(b, 'is-on', on);
      b.setAttribute('aria-pressed', on ? 'true' : 'false');
      setDisabled(b, !vrm);
    }
    patchList(this.issueList, this.findings, {
      key: (f) => `${f.severity}:${f.text}`,
      create: () => el('<div class="frg-ws-item is-issue frg-ws-exp-find"><span class="frg-ws-dot"></span><span class="frg-ws-exp-find-main"><span class="frg-ws-exp-find-text"></span><span class="frg-ws-exp-find-fix"></span></span></div>'),
      update: (node, f) => {
        node.dataset.sev = f.severity;
        setClass(node, 'is-error', f.severity === 'error');
        setText(q(node, '.frg-ws-exp-find-text'), f.text);
        const fix = q(node, '.frg-ws-exp-find-fix');
        const hint = [f.fix, f.detail, f.auto ? t('Fixed on export') : ''].filter(Boolean).join(' · ');
        setText(fix, hint);
        setHidden(fix, !hint);
      },
    });
    const count = (s: Finding['severity']): number => this.findings.filter((f) => f.severity === s).length;
    const errors = this.findings.filter((f) => f.severity === 'error' && !f.auto).length;
    const checkable = this.checkable();
    setHidden(this.issueNote, this.findings.length > 0);
    setText(this.issueNote, !checkable ? (plain ? t('Pick a target to run checks') : t('Not available in this engine')) : this.checking ? t('Checking') : this.checked ? (p.unverified.length ? t("Passes FormRig's own checks") : t('No problems found')) : '');
    const parts = [
      count('error') > 0 ? tn(count('error'), '{n} error', '{n} errors') : '',
      count('warning') > 0 ? tn(count('warning'), '{n} warning', '{n} warnings') : '',
      count('info') > 0 ? tn(count('info'), '{n} note', '{n} notes') : '',
    ].filter(Boolean);
    setText(this.sum, parts.join(' · '));
    setDisabled(this.checkBtn, !this.rig.hasMesh || !checkable || this.checking);
    const missing = plain ? (vrm && !this.data.caps.vrm) : !this.data.caps.run;
    setDisabled(this.run, !this.rig.hasMesh || this.busy || !!this.usdBusy || missing || errors > 0);
    setText(this.out, this.status);
  }
}
