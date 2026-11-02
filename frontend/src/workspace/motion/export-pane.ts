import './motion.css';
import type { ShellDeps } from '../../shell/deps';
import { el, patchList, q, setClass, setDisabled, setHidden, setText, setValue } from '../../ui/dom';
import { onLanguage, t } from '../../ui/i18n';
import { applyLabels, opt, row } from '../skin/labels';
import type { RigController } from '../rig';

type Format = 'glb' | 'gltf' | 'vrm';

const FORMATS: Array<{ id: Format; label: string; note: string }> = [
  { id: 'glb', label: 'GLB', note: 'One binary file with the mesh, skeleton, skin, morphs and clips. Best for games and viewers.' },
  { id: 'gltf', label: 'glTF', note: 'A text glTF with the buffers inside. Easy to inspect and diff.' },
  { id: 'vrm', label: 'VRM', note: 'VRM 1.0 avatar with humanoid bones, expressions, spring bones and the meta below.' },
];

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
    return raw ? { ...DEFAULTS, ...(JSON.parse(raw) as Meta) } : { ...DEFAULTS };
  } catch { return { ...DEFAULTS }; }
}

const message = (err: unknown): string => (err instanceof Error ? err.message : String(err));

export class ExportPane {
  private fmt: Format = 'glb';
  private meta: Meta = loadMeta();
  private hasVrm = false;
  private busy = false;
  private status = '';
  private readonly formats = new Map<Format, HTMLButtonElement>();
  private readonly note: HTMLElement;
  private readonly metaBox: HTMLElement;
  private readonly texts = new Map<string, HTMLInputElement>();
  private readonly choices = new Map<string, HTMLSelectElement>();
  private readonly flags = new Map<string, HTMLButtonElement>();
  private readonly run: HTMLButtonElement;
  private readonly out: HTMLElement;
  private readonly issueList: HTMLElement;
  private readonly issueNote: HTMLElement;
  private issues: Array<{ error: boolean; text: string }> = [];
  private ticket = 0;
  private saved = false;

  constructor(host: HTMLElement, private readonly deps: ShellDeps, private readonly rig: RigController) {
    host.insertAdjacentHTML('beforeend',
      '<div class="frg-ws-exp">' +
      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="Export"></span></div>' +
      `<div class="frg-ws-exp-fmt" role="group">${FORMATS.map((f) => `<button type="button" class="frg-ws-segbtn" data-fmt="${f.id}" aria-pressed="false">${f.label}</button>`).join('')}</div>` +
      '<div class="frg-ws-exp-note"></div>' +
      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="VRM meta"></span></div>' +
      '<div class="frg-ws-block frg-ws-exp-meta">' +
      TEXTS.map((x) => row(x.label, `<input type="text" class="cv-input frg-ws-text" data-text="${x.id}" spellcheck="false" autocomplete="off" aria-label="${x.label}">`)).join('') +
      CHOICES.map((c) => row(c.label, `<select class="cv-input frg-ws-dsel" data-native data-choice="${c.id}" aria-label="${c.label}">${c.items.map(([v, l]) => opt(v, l)).join('')}</select>`)).join('') +
      `<div class="frg-ws-vols">${FLAGS.map((f) => `<button type="button" class="frg-ws-toggle" data-flag="${f.id}" aria-pressed="false" data-t="${f.label}"></button>`).join('')}</div>` +
      '</div>' +
      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="VRM check"></span></div>' +
      '<div class="frg-ws-exp-issues"><div class="frg-ws-list frg-ws-exp-issuelist"></div><div class="frg-ws-note frg-ws-exp-issuenote"></div></div>' +
      '<div class="frg-ws-exp-run"><button type="button" class="frg-ws-act is-primary frg-ws-wide" data-act="export"><span data-t="Export"></span></button></div>' +
      '<div class="frg-ws-exp-status"></div>' +
      '</div>');
    const root = q(host, '.frg-ws-exp');
    host.querySelectorAll<HTMLButtonElement>('[data-fmt]').forEach((b) => this.formats.set(b.dataset.fmt as Format, b));
    this.note = q(root, '.frg-ws-exp-note');
    this.metaBox = q(root, '.frg-ws-exp-meta');
    root.querySelectorAll<HTMLInputElement>('[data-text]').forEach((n) => this.texts.set(n.dataset.text ?? '', n));
    root.querySelectorAll<HTMLSelectElement>('[data-choice]').forEach((n) => this.choices.set(n.dataset.choice ?? '', n));
    root.querySelectorAll<HTMLButtonElement>('[data-flag]').forEach((n) => this.flags.set(n.dataset.flag ?? '', n));
    const licence = this.texts.get('licenseUrl');
    if (licence) { licence.readOnly = true; this.meta.licenseUrl = DEFAULTS.licenseUrl as string; }
    this.run = q(root, '[data-act="export"]');
    this.out = q(root, '.frg-ws-exp-status');
    this.issueList = q(root, '.frg-ws-exp-issuelist');
    this.issueNote = q(root, '.frg-ws-exp-issuenote');
    try { this.saved = localStorage.getItem(META_KEY) !== null; } catch { this.saved = false; }

    for (const [id, b] of this.formats) b.addEventListener('click', () => { if (!b.disabled) { this.fmt = id; this.paint(); } });
    for (const [id, n] of this.texts) n.addEventListener('input', () => { this.meta[id] = n.value; this.keep(); });
    for (const [id, n] of this.choices) n.addEventListener('change', () => { this.meta[id] = n.value; this.keep(); });
    for (const [id, b] of this.flags) b.addEventListener('click', () => { this.meta[id] = this.meta[id] !== true; this.keep(); this.paint(); });
    this.run.addEventListener('click', () => { void this.export(); });

    rig.onChange(() => this.paint());
    onLanguage(() => { applyLabels(host); this.paint(); });
    applyLabels(host);
    void deps.engine.catalogue().then((c) => { this.hasVrm = c.commands.some((x) => x.id === 'vrm.meta.set'); this.paint(); void this.check(); }).catch(() => undefined);
    this.paint();
  }

  private keep(): void {
    try { localStorage.setItem(META_KEY, JSON.stringify(this.meta)); } catch { return; }
  }

  setSummaryName(name: string | null): void {
    if (name && !this.meta.name) {
      this.meta.name = name.replace(/\.[^.]+$/, '');
      this.paint();
    }
    void this.check();
  }

  private async check(): Promise<void> {
    if (!this.hasVrm || !this.rig.hasMesh) {
      this.issues = [];
      this.paint();
      return;
    }
    const mine = ++this.ticket;
    try {
      const s = await this.deps.engine.call<{ errors?: unknown[]; warnings?: unknown[]; meta?: Record<string, unknown> }>('vrm.state');
      if (mine !== this.ticket) return;
      const text = (v: unknown): string => (typeof v === 'string' ? v : JSON.stringify(v));
      this.issues = [...(s.errors ?? []).map((x) => ({ error: true, text: text(x) })), ...(s.warnings ?? []).map((x) => ({ error: false, text: text(x) }))];
      const m = s.meta;
      if (m && !this.saved) {
        this.saved = true;
        for (const k of Object.keys(DEFAULTS)) {
          const v = m[k];
          if (k === 'authors' && Array.isArray(v)) { const a = v.map(String).filter((x) => x !== 'Unknown'); this.meta.authors = a.join(', '); }
          else if (typeof v === 'string' || typeof v === 'boolean') { if (k !== 'name' || !this.meta.name) this.meta[k] = v; }
        }
      }
    } catch {
      if (mine !== this.ticket) return;
      this.issues = [];
    }
    this.paint();
  }

  private payload(): Record<string, unknown> {
    const m = this.meta;
    const authors = String(m.authors).split(',').map((s) => s.trim()).filter(Boolean);
    const out: Record<string, unknown> = {};
    if (authors.length) out.authors = authors;
    for (const k of Object.keys(DEFAULTS)) if (k !== 'authors' && (typeof m[k] === 'boolean' || String(m[k]).trim() !== '')) out[k] = m[k];
    return out;
  }

  private async export(): Promise<void> {
    if (this.busy) return;
    this.busy = true;
    this.paint();
    try {
      if (this.fmt === 'vrm') {
        await this.deps.engine.call('vrm.meta.set', this.payload());
        await this.check();
      }
      this.status = '';
      await this.deps.commands.call(`file.export_${this.fmt}`);
    } catch (err) {
      this.status = message(err);
      this.deps.toast(message(err), 'error');
    } finally {
      this.busy = false;
      this.paint();
    }
  }

  private paint(): void {
    const vrm = this.fmt === 'vrm';
    for (const [id, b] of this.formats) {
      setClass(b, 'is-on', id === this.fmt);
      b.setAttribute('aria-pressed', id === this.fmt ? 'true' : 'false');
      setDisabled(b, id === 'vrm' && !this.hasVrm);
      b.title = id === 'vrm' && !this.hasVrm ? t('Not available in this engine') : '';
    }
    setText(this.note, t(FORMATS.find((f) => f.id === this.fmt)?.note ?? ''));
    this.metaBox.dataset.off = vrm ? '0' : '1';
    for (const [id, n] of this.texts) { setValue(n, String(this.meta[id] ?? '')); setDisabled(n, !vrm); }
    for (const [id, n] of this.choices) { setValue(n, String(this.meta[id] ?? '')); setDisabled(n, !vrm); }
    for (const [id, b] of this.flags) {
      const on = this.meta[id] === true;
      setClass(b, 'is-on', on);
      b.setAttribute('aria-pressed', on ? 'true' : 'false');
      setDisabled(b, !vrm);
    }
    patchList(this.issueList, this.issues, {
      key: (i) => `${i.error ? 'e' : 'w'}:${i.text}`,
      create: () => el('<div class="frg-ws-item is-issue"><span class="frg-ws-item-main"></span></div>'),
      update: (node, i) => { setText(q(node, '.frg-ws-item-main'), i.text); setClass(node, 'is-error', i.error); },
    });
    setHidden(this.issueNote, this.issues.length > 0);
    setText(this.issueNote, this.hasVrm ? t('No problems found for VRM') : t('Not available in this engine'));
    const blocked = vrm && this.issues.some((i) => i.error);
    setDisabled(this.run, !this.rig.hasMesh || this.busy || (vrm && !this.hasVrm) || blocked);
    setText(this.out, this.status);
  }
}
