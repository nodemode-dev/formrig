import type { ShellDeps } from '../../shell/deps';
import { t, tn } from '../../ui/i18n';
import type { ClipStrip } from '../pose/clipstrip';
import type { DocSummary } from '../types';
import { addonProgress, HttpError, installAddon, listAddons, removeAddon, runLipsync, uploadAudio } from './api';
import { AudioSync } from './audio-sync';
import { askAddonLicence } from './licence';
import { baseName, METHOD_ADDON, METHODS, readAddons, readTracks, trackFor, type AddonInfo, type ClipRow, type Method, type Track } from './types';

const PREF = 'formrig.lipsync.method';
const POLL_MS = 500;
const POLL_LIMIT = 3600;

export interface AudioPick { path: string; name: string; duration: number | null }

type Busy = '' | 'upload' | 'generate' | 'install' | 'remove';

interface ListedClip { index?: number; name: string; duration: number }
const message = (err: unknown): string => (err instanceof Error ? err.message : String(err));

function loadMethod(): Method {
  try {
    const v = localStorage.getItem(PREF);
    if (v && (METHODS as string[]).includes(v)) return v as Method;
  } catch { return 'basic'; }
  return 'basic';
}

function saveMethod(m: Method): void {
  try { localStorage.setItem(PREF, m); } catch { return; }
}

function probe(blob: Blob): Promise<number | null> {
  return new Promise((resolve) => {
    const url = URL.createObjectURL(blob);
    const a = new Audio();
    const done = (v: number | null): void => { URL.revokeObjectURL(url); resolve(v); };
    a.preload = 'metadata';
    a.addEventListener('loadedmetadata', () => done(Number.isFinite(a.duration) ? a.duration : null), { once: true });
    a.addEventListener('error', () => done(null), { once: true });
    a.src = url;
  });
}

export class LipsyncController {
  readonly sync: AudioSync;
  audio: AudioPick | null = null;
  text = '';
  method: Method = loadMethod();
  fps = 30;
  smoothing = 0.06;
  faceReady = false;
  busy: Busy = '';
  fraction = 0;
  status = '';
  failed = false;
  tracks: Track[] = [];
  clips: ClipRow[] = [];
  addons = new Map<string, AddonInfo>();
  commands: Set<string> | null = null;
  hasDoc = false;
  private readonly cbs: Array<() => void> = [];

  constructor(private readonly deps: ShellDeps, readonly strip: ClipStrip, host: HTMLElement, private readonly redraw: () => void) {
    this.sync = new AudioSync(strip.player, host);
    void deps.engine.catalogue().then((c) => { this.commands = new Set(c.commands.map((x) => x.id)); this.emit(); void this.refresh(); }, () => undefined);
    void this.refreshAddons();
  }

  onChange(cb: () => void): void { this.cbs.push(cb); }

  private emit(): void { for (const cb of this.cbs) cb(); }

  has(id: string): boolean { return this.commands === null ? false : this.commands.has(id); }

  get addon(): AddonInfo | null {
    const id = METHOD_ADDON[this.method];
    return id ? this.addons.get(id) ?? null : null;
  }

  get ready(): boolean {
    if (!this.audio || this.busy || !this.hasDoc || !this.faceReady || !this.has('lipsync.apply')) return false;
    if (this.method === 'basic') return this.has('lipsync.basic');
    const a = this.addon;
    return this.method === 'rhubarb' && !!a && a.installed && a.ready !== false;
  }

  get track(): Track | null {
    const p = this.strip.player;
    return p.active ? trackFor(this.tracks, p.index) : null;
  }

  setSummary(s: DocSummary | null): void {
    this.hasDoc = s !== null;
    this.emit();
    void this.refresh();
  }

  setMethod(m: Method): void {
    if (m === this.method) return;
    this.method = m;
    saveMethod(m);
    if (METHOD_ADDON[m]) void this.refreshAddons();
    this.emit();
  }

  setText(v: string): void { this.text = v; }

  setNumber(key: 'fps' | 'smoothing', v: number): void {
    if (!Number.isFinite(v)) { this.emit(); return; }
    if (key === 'fps') this.fps = Math.min(120, Math.max(5, Math.round(v)));
    else this.smoothing = Math.min(0.5, Math.max(0, v));
    this.emit();
  }

  private note(text: string, failed = false): void {
    this.status = text;
    this.failed = failed;
    this.emit();
  }

  async refresh(): Promise<void> {
    if (!this.hasCommand('lipsync.state')) { this.tracks = []; this.faceReady = false; this.sync.setTracks([]); this.emit(); return; }
    try {
      const [state, list] = await Promise.all([
        this.deps.engine.call<{ ready?: boolean }>('lipsync.state'),
        this.deps.engine.call<{ clips?: ListedClip[] }>('anim.list').catch(() => ({ clips: [] as ListedClip[] })),
      ]);
      this.tracks = readTracks(state);
      this.faceReady = state.ready === true;
      this.clips = (list.clips ?? []).map((c, i) => ({ index: typeof c.index === 'number' ? c.index : i, name: c.name, duration: c.duration }));
    } catch {
      this.tracks = [];
      this.clips = [];
      this.faceReady = false;
    }
    this.sync.setTracks(this.tracks);
    this.emit();
  }

  private hasCommand(id: string): boolean { return this.commands === null || this.commands.has(id); }

  async refreshAddons(): Promise<void> {
    try {
      const items = readAddons(await listAddons());
      this.addons = new Map(items.map((a) => [a.id, a]));
    } catch { return; }
    this.emit();
  }

  async pickFile(file: File): Promise<void> {
    if (this.busy) return;
    this.busy = 'upload';
    this.note(t('Reading audio'));
    try {
      const duration = await probe(file);
      const stored = await uploadAudio(file);
      this.sync.remember(stored.path, file);
      this.audio = { path: stored.path, name: stored.name || file.name, duration: duration ?? stored.duration };
      this.busy = '';
      this.note('');
    } catch (err) {
      this.busy = '';
      this.note(err instanceof HttpError && err.status === 404 ? t('The audio route is not available') : message(err), true);
    }
  }

  chooseAudio(): void {
    if (this.busy) return;
    const input = document.createElement('input');
    input.type = 'file';
    input.accept = '.wav,audio/wav,audio/x-wav';
    input.addEventListener('change', () => {
      const file = input.files?.[0];
      if (file) void this.pickFile(file);
    }, { once: true });
    input.click();
  }

  clearAudio(): void {
    if (this.busy) return;
    this.audio = null;
    this.note('');
  }

  private async names(): Promise<Set<string>> {
    try {
      const list = await this.deps.engine.call<{ clips?: ListedClip[] }>('anim.list');
      return new Set((list.clips ?? []).map((c) => c.name));
    } catch { return new Set(); }
  }

  private async landed(before: Set<string>, named: string | undefined): Promise<string | null> {
    let pick = named ?? null;
    if (!pick) {
      const list = await this.deps.engine.call<{ clips?: ListedClip[] }>('anim.list');
      const rows = list.clips ?? [];
      const fresh = rows.filter((r) => !before.has(r.name));
      pick = (fresh[fresh.length - 1] ?? rows[rows.length - 1])?.name ?? null;
    }
    if (!pick) return null;
    this.strip.player.request(pick);
    this.redraw();
    return pick;
  }

  async generate(): Promise<void> {
    const a = this.audio;
    if (!a || !this.ready) return;
    this.busy = 'generate';
    this.fraction = 0;
    this.note(t('Generating lip sync'));
    const end = this.deps.status.working('Generating lip sync');
    const stem = baseName(a.name).replace(/\.[^.]+$/, '');
    const name = `${t('Lip sync')} · ${stem}`;
    try {
      const before = await this.names();
      const method = this.method === 'rhubarb' ? 'rhubarb' : 'basic';
      const reply = await runLipsync(method, { audio: a.path, text: this.text.trim(), name, fps: this.fps, smoothing: this.smoothing });
      if (!reply.cues) throw new Error(t('No speech was found in the audio'));
      const clip = await this.landed(before, typeof reply.applied?.name === 'string' ? reply.applied.name : undefined);
      await this.refresh();
      this.busy = '';
      const missing = Array.isArray(reply.applied?.missing) ? reply.applied.missing.length : 0;
      const added = clip ? `${t('Lip sync clip added')}: ${clip}` : t('Lip sync clip added');
      this.note(missing ? `${added} · ${tn(missing, '{n} shape missing', '{n} shapes missing')}` : added);
    } catch (err) {
      this.busy = '';
      this.note(message(err), true);
      this.deps.toast(message(err), 'error');
    } finally { end(); }
  }

  async install(): Promise<void> {
    const info = this.addon;
    if (!info || this.busy || info.installed) return;
    if (!info.available) {
      if (info.licenseUrl) window.open(info.licenseUrl, '_blank', 'noopener,noreferrer');
      return;
    }
    if (!(await askAddonLicence(info))) return;
    this.busy = 'install';
    this.fraction = 0;
    this.note(t('Starting download'));
    try {
      let job = await installAddon(info.id);
      for (let i = 0; i < POLL_LIMIT && (job.state === 'running' || job.state === 'idle'); i++) {
        this.fraction = job.fraction;
        this.note(job.message ? t(job.message) : t('Downloading'));
        await new Promise((r) => window.setTimeout(r, POLL_MS));
        job = await addonProgress(info.id);
      }
      await this.refreshAddons();
      this.busy = '';
      if (job.state === 'error') this.note(job.error ?? t('The download failed'), true);
      else this.note(`${info.name} · ${t('Installed')}`);
    } catch (err) {
      this.busy = '';
      await this.refreshAddons();
      this.note(message(err), true);
    }
  }

  async remove(): Promise<void> {
    const info = this.addon;
    if (!info || this.busy || !info.installed) return;
    this.busy = 'remove';
    this.note(t('Removing'));
    try {
      await removeAddon(info.id);
      await this.refreshAddons();
      this.busy = '';
      this.note(`${info.name} · ${t('Removed')}`);
    } catch (err) {
      this.busy = '';
      this.note(message(err), true);
    }
  }

  playTrack(clip: number): void {
    const c = this.clips.find((r) => r.index === clip);
    if (!c) return;
    this.strip.player.request(c.name, clip);
    this.redraw();
  }

  clipName(clip: number): string {
    return this.clips.find((r) => r.index === clip)?.name ?? `#${clip}`;
  }
}
