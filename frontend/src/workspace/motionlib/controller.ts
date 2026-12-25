import type { ShellDeps } from '../../shell/deps';
import { t } from '../../ui/i18n';
import { addonProgress, installAddon, listAddons, removeAddon } from '../lipsync/api';
import { askAddonLicence } from '../lipsync/licence';
import { readAddons, type AddonInfo } from '../lipsync/types';
import type { ClipStrip } from '../pose/clipstrip';
import type { DocSummary } from '../types';
import { DEFAULTS, PAGE, readOptions, readOutcome, readPage, readTarget, type DocClip, type LibEntry, type LibPage, type MotionOptions, type TargetInfo } from './types';

const ADDON = 'motion';
const STORE = 'formrig.motionlib.options';
const POLL_MS = 600;
const POLL_LIMIT = 6000;

const message = (err: unknown): string => (err instanceof Error ? err.message : String(err));

function stored(): MotionOptions {
  try { return readOptions(JSON.parse(localStorage.getItem(STORE) ?? 'null')); } catch { return { ...DEFAULTS }; }
}

export class MotionController {
  options: MotionOptions = stored();
  addon: AddonInfo | null = null;
  page: LibPage | null = null;
  items: LibEntry[] = [];
  query = '';
  category = '';
  selected = '';
  name = '';
  target: TargetInfo | null = null;
  joints = 0;
  busy = '';
  fraction = 0;
  status = '';
  failed = false;
  commands: Set<string> | null = null;
  private readonly cbs: Array<() => void> = [];
  private ticket = 0;

  constructor(private readonly deps: ShellDeps, private readonly strip: ClipStrip, private readonly redraw: () => void) {
    void deps.engine.catalogue().then((c) => {
      this.commands = new Set(c.commands.map((x) => x.id));
      this.emit();
    }, () => undefined);
  }

  onChange(cb: () => void): void { this.cbs.push(cb); }

  emit(): void { for (const cb of this.cbs) cb(); }

  has(id: string): boolean { return this.commands !== null && this.commands.has(id); }

  get hasDoc(): boolean { return this.joints > 0; }

  get installed(): boolean { return this.page?.installed === true; }

  get more(): boolean { return this.page !== null && this.items.length < this.page.total; }

  hint(): string {
    if (!this.hasDoc) return t('Import a character first');
    if (!this.has('motion.library.retarget')) return t('Retarget is not available in this engine');
    if (!this.installed) return t('Not installed');
    if (this.target && !this.target.ready) return this.target.reason || this.target.missing.join(', ');
    if (!this.selected) return t('Choose a source first');
    return '';
  }

  setSummary(s: DocSummary | null): void {
    const count = s?.skeleton?.joints.length ?? 0;
    const changed = count !== this.joints;
    this.joints = count;
    if (changed) { this.target = null; if (count > 0) void this.refreshTarget(); }
    this.emit();
  }

  setOption<K extends keyof MotionOptions>(key: K, value: MotionOptions[K]): void {
    if (this.options[key] === value) return;
    this.options = { ...this.options, [key]: value };
    try { localStorage.setItem(STORE, JSON.stringify(this.options)); } catch { return; }
    this.emit();
  }

  setName(name: string): void { this.name = name; }

  select(name: string): void { this.selected = name; this.emit(); }

  async open(): Promise<void> {
    await this.refreshAddon();
    await Promise.all([this.refreshTarget(), this.load(false)]);
  }

  async refreshAddon(): Promise<void> {
    try { this.addon = readAddons(await listAddons()).find((a) => a.id === ADDON) ?? null; } catch { return; }
    this.emit();
  }

  async refreshTarget(): Promise<void> {
    if (!this.hasDoc || !this.has('motion.target')) { this.target = null; this.emit(); return; }
    try { this.target = readTarget(await this.deps.engine.call('motion.target')); } catch { this.target = null; }
    this.emit();
  }

  async search(query: string, category: string): Promise<void> {
    if (query === this.query && category === this.category) return;
    this.query = query;
    this.category = category;
    await this.load(false);
  }

  async load(append: boolean): Promise<void> {
    if (!this.has('motion.library')) return;
    const mine = ++this.ticket;
    const args: Record<string, unknown> = { limit: PAGE, offset: append ? this.items.length : 0 };
    if (this.query.trim()) args.query = this.query.trim();
    if (this.category) args.category = this.category;
    try {
      const page = readPage(await this.deps.engine.call('motion.library', args));
      if (mine !== this.ticket) return;
      this.page = page;
      this.items = append ? [...this.items, ...page.items] : page.items;
      if (this.selected && !this.items.some((i) => i.name === this.selected) && !append) this.selected = '';
    } catch (err) {
      if (mine !== this.ticket) return;
      this.page = null;
      this.items = [];
      this.status = message(err);
      this.failed = true;
    }
    this.emit();
  }

  private fail(text: string): void {
    this.status = text;
    this.failed = true;
    this.emit();
  }

  private async guard(label: string, run: () => Promise<void>): Promise<void> {
    if (this.busy) return;
    this.busy = label;
    this.status = t(label);
    this.failed = false;
    this.emit();
    const end = this.deps.status.working(label);
    try { await run(); } catch (err) { this.fail(message(err)); this.deps.toast(message(err), 'error'); } finally {
      end();
      this.busy = '';
      this.emit();
    }
  }

  private async names(): Promise<Set<string>> {
    try {
      const list = await this.deps.engine.call<{ clips?: Array<{ name?: string }> }>('anim.list');
      return new Set((list.clips ?? []).map((c) => c.name ?? ''));
    } catch { return new Set(); }
  }

  async docClips(): Promise<DocClip[]> {
    try {
      const list = await this.deps.engine.call<{ clips?: Array<{ name?: string; index?: number }> }>('anim.list');
      return (list.clips ?? []).map((c, i) => ({ index: typeof c.index === 'number' ? c.index : i, name: c.name ?? '' }));
    } catch { return []; }
  }

  private land(name: string): void {
    if (!name) return;
    this.strip.player.request(name);
    this.redraw();
  }

  async install(): Promise<void> {
    const info = this.addon;
    if (!info || this.busy || info.installed || !info.available) return;
    if (!(await askAddonLicence(info))) return;
    this.busy = 'Installing';
    this.fraction = 0;
    this.failed = false;
    this.status = t('Starting download');
    this.emit();
    try {
      let job = await installAddon(info.id);
      for (let i = 0; i < POLL_LIMIT && (job.state === 'running' || job.state === 'idle'); i++) {
        this.fraction = job.fraction;
        this.status = job.message ? t(job.message) : t('Downloading');
        this.emit();
        await new Promise((r) => window.setTimeout(r, POLL_MS));
        job = await addonProgress(info.id);
      }
      await this.refreshAddon();
      if (job.state === 'error') this.fail(job.error ?? t('The download failed'));
      else { this.status = `${info.name} · ${t('Installed')}`; await this.load(false); }
    } catch (err) {
      await this.refreshAddon();
      this.fail(message(err));
    }
    this.busy = '';
    this.fraction = 0;
    this.emit();
  }

  async remove(): Promise<void> {
    const info = this.addon;
    if (!info || this.busy || !info.installed) return;
    this.busy = 'Removing';
    this.status = t('Removing');
    this.failed = false;
    this.emit();
    try {
      await removeAddon(info.id);
      await this.refreshAddon();
      this.page = null;
      this.items = [];
      this.selected = '';
      await this.load(false);
      this.status = `${info.name} · ${t('Removed')}`;
    } catch (err) { this.fail(message(err)); }
    this.busy = '';
    this.emit();
  }

  async retarget(): Promise<void> {
    if (!this.selected || this.hint() !== '') return;
    const planted = this.options.stance;
    const args: Record<string, unknown> = { clip: this.selected, stance: planted, body_ik: this.options.bodyIk, root_motion: this.options.root };
    if (this.name.trim()) args.name = this.name.trim();
    await this.guard('Retargeting', async () => {
      const out = readOutcome(await this.deps.engine.call('motion.library.retarget', args));
      this.land(out.name);
      const text = `${t('Retargeted')}${out.name ? `: ${out.name}` : ''}`;
      const lines = [text];
      const parts: string[] = [];
      if (!planted) parts.push(`${t('Plant feet')}: ${t('Off')}`);
      else if (out.plants > 0) parts.push(`${t('Plants')} ${out.plants}`);
      if (out.plantDrift !== null) parts.push(`${t('Foot slide')} ${out.plantDrift.toFixed(1)} mm`);
      if (parts.length) lines.push(parts.join(' · '));
      for (const w of out.warnings) lines.push(w);
      this.status = lines.join('\n');
      this.deps.toast(text);
    });
  }

  async idle(): Promise<void> {
    if (!this.hasDoc || !this.has('motion.idle')) return;
    const args: Record<string, unknown> = {};
    if (this.name.trim()) args.name = this.name.trim();
    await this.guard('Idle', async () => {
      const out = readOutcome(await this.deps.engine.call('motion.idle', args));
      this.land(out.name);
      const text = `${t('Idle')}: ${out.name}`;
      this.status = text;
      this.deps.toast(text);
    });
  }

  async loop(): Promise<void> {
    if (!this.hasDoc || !this.has('motion.loop')) return;
    const current = this.strip.player.state.clip;
    const at = this.strip.player.index;
    if (!current) { this.fail(t('No clips yet')); return; }
    await this.guard('Loop', async () => {
      const rows = await this.docClips();
      const row = rows.find((c) => c.index === at && c.name === current) ?? rows.find((c) => c.name === current);
      if (!row) throw new Error(t('No clips yet'));
      const before = await this.names();
      const args: Record<string, unknown> = { clip: row.index };
      if (this.name.trim()) args.name = this.name.trim();
      const out = readOutcome(await this.deps.engine.call('motion.loop', args));
      this.land(out.name || [...(await this.names())].find((n) => !before.has(n)) || '');
      const text = `${t('Loop')}: ${out.name}`;
      this.status = text;
      this.deps.toast(text);
    });
  }

  total(): string {
    return `${t('Clips')} ${this.page?.total ?? 0}`;
  }
}
