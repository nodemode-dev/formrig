import type { ShellDeps } from '../../shell/deps';
import { nativeDialogs } from '../../shell/file-dialog';
import { t, tn } from '../../ui/i18n';
import type { ClipStrip } from '../pose/clipstrip';
import { load as loadLibrary, type LibraryClip } from '../pose/library';
import type { DocSummary } from '../types';
import { pickFiles, storeFile } from './store';
import { DEFAULTS, LEG_LABEL, optionArgs, ORIENT_DEFAULT, PELVIS_DEFAULT, readBatch, readChains, readClips, readOptions, readOutcome, STRIDE_DEFAULT, type ChainRow, type ClipRow, type Orient, type Pelvis, type RetargetOptions, type SourceKind, type Stride } from './types';

const STORE = 'formrig.retarget.options';
const FILTERS = [{ name: 'Animation', extensions: ['fbx', 'bvh', 'amc', 'glb', 'gltf'] }];
const ACCEPT = '.fbx,.bvh,.amc,.asf,.glb,.gltf';

const message = (err: unknown): string => (err instanceof Error ? err.message : String(err));
const baseName = (p: string): string => p.slice(Math.max(p.lastIndexOf('/'), p.lastIndexOf('\\')) + 1);

async function pickPaths(multiple: boolean): Promise<string[]> {
  const core = await import('@tauri-apps/api/core');
  const chosen = await core.invoke<string | string[] | null>('plugin:dialog|open', { options: { multiple, directory: false, filters: FILTERS } });
  return Array.isArray(chosen) ? chosen : typeof chosen === 'string' ? [chosen] : [];
}

function stored(): RetargetOptions {
  try { return readOptions(JSON.parse(localStorage.getItem(STORE) ?? 'null')); } catch { return { ...DEFAULTS }; }
}

export class RetargetController {
  options: RetargetOptions = stored();
  kind: SourceKind = 'library';
  library: LibraryClip[] = [];
  libraryState: 'idle' | 'loading' | 'done' = 'idle';
  libIndex = 0;
  clips: ClipRow[] = [];
  clipIndex = -1;
  filePath: string | null = null;
  name = '';
  chains: ChainRow[] = [];
  chainsNote = '';
  joints: string[] = [];
  parents: Array<number | null> = [];
  busy = false;
  status = '';
  failed = false;
  ghostSource: Record<string, unknown> | null = null;
  ghostScale = 1;
  ghostOn = false;
  commands: Set<string> | null = null;
  optionKeys: Set<string> | null = null;
  private readonly cbs: Array<() => void> = [];
  private chainTicket = 0;

  constructor(private readonly deps: ShellDeps, private readonly strip: ClipStrip, private readonly redraw: () => void) {
    void deps.engine.catalogue().then((c) => {
      this.commands = new Set(c.commands.map((x) => x.id));
      const opts = c.commands.find((x) => x.id === 'anim.retarget')?.inputSchema.properties?.options?.properties;
      this.optionKeys = new Set(Object.keys(opts ?? {}));
      this.emit();
    }, () => undefined);
  }

  onChange(cb: () => void): void { this.cbs.push(cb); }

  emit(): void { for (const cb of this.cbs) cb(); }

  has(id: string): boolean { return this.commands !== null && this.commands.has(id); }

  get hasDoc(): boolean { return this.joints.length > 0; }

  supports(key: string): boolean { return this.optionKeys !== null && this.optionKeys.has(key); }

  setStride(patch: Partial<Stride> | null): void {
    const next = patch === null ? null : { ...(this.options.stride ?? STRIDE_DEFAULT), ...patch };
    this.options = { ...this.options, stride: next };
    try { localStorage.setItem(STORE, JSON.stringify(this.options)); } catch { return; }
    this.emit();
  }

  setOrient(patch: Partial<Orient> | null): void {
    this.setOption('orient', patch === null ? null : { ...(this.options.orient ?? ORIENT_DEFAULT), ...patch });
  }

  setPelvis(patch: Partial<Pelvis> | null): void {
    this.setOption('pelvis', patch === null ? null : { ...(this.options.pelvis ?? PELVIS_DEFAULT), ...patch });
  }

  get sourceReady(): boolean {
    if (this.kind === 'library') return this.library[this.libIndex] !== undefined;
    if (this.kind === 'clip') return this.clips[this.clipIndex] !== undefined;
    return this.filePath !== null;
  }

  hint(): string {
    if (!this.hasDoc) return t('Import a character first');
    if (!this.has('anim.retarget')) return t('Retarget is not available in this engine');
    if (!this.sourceReady) return t('Choose a source first');
    return '';
  }

  setSummary(s: DocSummary | null): void {
    const list = s?.skeleton?.joints ?? [];
    const names = list.map((j) => j.name);
    const changed = names.join('\n') !== this.joints.join('\n');
    this.joints = names;
    this.parents = list.map((j) => j.parent);
    if (changed) { this.chains = []; this.ghostSource = null; this.ghostOn = false; }
    this.emit();
  }

  setKind(kind: SourceKind): void {
    if (this.kind === kind) return;
    this.kind = kind;
    this.emit();
  }

  setOption<K extends keyof RetargetOptions>(key: K, value: RetargetOptions[K]): void {
    if (this.options[key] === value) return;
    this.options = { ...this.options, [key]: value };
    try { localStorage.setItem(STORE, JSON.stringify(this.options)); } catch { return; }
    this.emit();
  }

  setName(name: string): void { this.name = name; }

  setGhost(on: boolean): void {
    this.ghostOn = on && this.ghostSource !== null;
    this.emit();
  }

  async open(): Promise<void> {
    await Promise.all([this.refreshClips(), this.refreshLibrary(), this.refreshChains()]);
  }

  async refreshLibrary(): Promise<void> {
    if (this.libraryState !== 'idle') return;
    this.libraryState = 'loading';
    this.emit();
    try { this.library = await loadLibrary(); } catch { this.library = []; }
    this.libraryState = 'done';
    this.libIndex = Math.min(this.libIndex, Math.max(0, this.library.length - 1));
    this.emit();
  }

  async refreshClips(): Promise<void> {
    try {
      this.clips = readClips(await this.deps.engine.call('anim.list'));
    } catch { this.clips = []; }
    if (this.clips[this.clipIndex] === undefined) this.clipIndex = this.clips.length ? 0 : -1;
    this.emit();
  }

  async refreshChains(): Promise<void> {
    const mine = ++this.chainTicket;
    if (!this.hasDoc || !this.has('anim.retarget.chains')) {
      this.chains = [];
      this.chainsNote = this.hasDoc ? t('Chain map is not available in this engine') : t('Import a character first');
      this.emit();
      return;
    }
    try {
      const rows = readChains(await this.deps.engine.call('anim.retarget.chains'));
      if (mine !== this.chainTicket) return;
      this.chains = rows;
      this.chainsNote = rows.length ? '' : t('No chains found for this skeleton');
    } catch (err) {
      if (mine !== this.chainTicket) return;
      this.chains = [];
      this.chainsNote = message(err);
    }
    this.emit();
  }

  setLibrary(index: number): void { this.libIndex = index; this.emit(); }

  setClip(index: number): void { this.clipIndex = index; this.emit(); }

  async chooseFile(): Promise<void> {
    try {
      const paths = await this.askPaths(false);
      const first = paths[0];
      if (first) { this.filePath = first; this.status = ''; this.emit(); }
    } catch (err) { this.fail(message(err)); }
  }

  private async askPaths(multiple: boolean): Promise<string[]> {
    if (nativeDialogs()) return pickPaths(multiple);
    const files = await pickFiles(true, ACCEPT);
    if (files.length === 0) return [];
    this.status = t('Importing clip');
    this.failed = false;
    this.emit();
    const kept: string[] = [];
    for (const file of files) kept.push((await storeFile(file)).path);
    const motion = kept.filter((p) => !/\.asf$/i.test(p));
    return multiple ? motion : motion.slice(0, 1);
  }

  fileLabel(): string { return this.filePath ? baseName(this.filePath) : t('No file selected'); }

  private path(start: string, end: string): string[] | null {
    const from = this.joints.indexOf(start);
    let at = this.joints.indexOf(end);
    if (from < 0 || at < 0) return null;
    const out: string[] = [];
    for (let guard = 0; at >= 0 && guard < this.joints.length; guard++) {
      out.unshift(this.joints[at] ?? '');
      if (at === from) return out;
      at = this.parents[at] ?? -1;
    }
    return null;
  }

  async setChain(row: ChainRow, patch: { start?: string; end?: string; enabled?: boolean; reset?: boolean }): Promise<void> {
    if (!this.has('anim.retarget.chain.set')) return;
    const args: Record<string, unknown> = { chain: row.name };
    if (patch.reset) args.joints = null;
    else if (patch.start !== undefined || patch.end !== undefined) {
      const start = patch.start ?? row.target[0] ?? '';
      const end = patch.end ?? row.target[row.target.length - 1] ?? '';
      const joints = this.path(start, end);
      if (!joints) { this.fail(t('The end joint must be below the start joint')); await this.refreshChains(); return; }
      args.joints = joints;
    }
    if (patch.enabled !== undefined) args.enabled = patch.enabled;
    try {
      await this.deps.engine.call('anim.retarget.chain.set', args);
    } catch (err) {
      this.fail(message(err));
    }
    await this.refreshChains();
  }

  private fail(text: string): void {
    this.status = text;
    this.failed = true;
    this.emit();
  }

  private args(): Record<string, unknown> {
    return optionArgs(this.options, this.optionKeys);
  }

  private sourceArg(): Record<string, unknown> | null {
    if (this.kind === 'library') { const c = this.library[this.libIndex]; return c ? { path: c.path } : null; }
    if (this.kind === 'clip') { const c = this.clips[this.clipIndex]; return c ? { clip: c.index } : null; }
    return this.filePath ? { path: this.filePath } : null;
  }

  private async guard(label: string, run: () => Promise<void>): Promise<void> {
    if (this.busy) return;
    this.busy = true;
    this.status = t(label);
    this.failed = false;
    this.emit();
    const end = this.deps.status.working(label);
    try { await run(); } catch (err) { this.fail(message(err)); this.deps.toast(message(err), 'error'); } finally {
      end();
      this.busy = false;
      this.emit();
    }
  }

  private async land(before: Set<string>, wanted: string | null): Promise<string | null> {
    await this.refreshClips();
    const fresh = this.clips.filter((c) => !before.has(c.name));
    const pick = this.clips.find((c) => c.name === wanted) ?? fresh[fresh.length - 1];
    if (!pick) return null;
    this.strip.player.request(pick.name);
    this.redraw();
    return pick.name;
  }

  async run(): Promise<void> {
    const source = this.sourceArg();
    if (!source || !this.has('anim.retarget')) return;
    await this.guard('Retargeting', async () => {
      await this.refreshClips();
      const before = new Set(this.clips.map((c) => c.name));
      const args: Record<string, unknown> = { source, options: this.args() };
      if (this.name.trim()) args.name = this.name.trim();
      const out = readOutcome(await this.deps.engine.call('anim.retarget', args));
      const added = await this.land(before, out.name);
      this.ghostSource = source;
      this.ghostScale = out.scale;
      const text = `${t('Retargeted')}${added ? `: ${added}` : ''}`;
      const s = out.slide;
      const lines = [text];
      const slide = (x: { source: number; before: number; after: number }): string => `${x.source.toFixed(1)} ${t('source')}, ${x.before.toFixed(1)} ${t('before')}, ${x.after.toFixed(1)} ${t('after')} mm`;
      if (s) lines.push(`${t('Foot slide')} ${slide(s)}`);
      for (const l of out.legSlides) lines.push(`${t('Foot slide')} ${t(LEG_LABEL[l.leg] ?? l.leg)} ${slide(l.slide)}`);
      const parts: string[] = [];
      if (out.plants !== null) parts.push(`${t('Plants')} ${out.plants}`);
      if (out.stances !== null && out.plants === null) parts.push(`${t('Stances')} ${out.stances}`);
      if (out.groundSpeed !== null) parts.push(`${t('Ground speed')} ${out.groundSpeed.toFixed(2)} ${t('m/s')}`);
      if (out.twistJoints) parts.push(`${t('Twist joints')} ${out.twistJoints}${out.twistError !== null ? `, ${out.twistError.toFixed(2)} ${t('deg error')}` : ''}`);
      if (out.legs > 0) parts.push(`${t('Legs planted')} ${out.legs}`);
      if (out.stride !== null) parts.push(`${t('Stride')} x${out.stride.toFixed(2)}`);
      if (parts.length) lines.push(parts.join(' · '));
      if (out.arms.length) lines.push(`${t('Hand goal error')} ${out.arms.map((a) => `${t(LEG_LABEL[a.side] ?? a.side)} ${a.fk.toFixed(1)} ${t('to')} ${a.ik.toFixed(1)}`).join(', ')} mm`);
      if (out.pelvis) lines.push(`${t('Pelvis drop')} ${out.pelvis.dropMm.toFixed(0)} mm · ${t('Stretch')} ${out.pelvis.stretchPercent.toFixed(1)} % ${tn(out.pelvis.stretchFrames, 'in {n} frame', 'in {n} frames')}${out.pelvis.released ? ` · ${tn(out.pelvis.released, '{n} frame released', '{n} frames released')}` : ''}`);
      if (out.orient) lines.push(`${t('Orient warp')} ${out.orient.applied.toFixed(1)} ${t('of')} ${out.orient.yaw.toFixed(1)} ${t('deg')}${out.orient.clamped ? ` · ${tn(out.orient.clamped, '{n} frame limited', '{n} frames limited')}` : ''}`);
      this.status = lines.join('\n');
      this.deps.toast(text);
    });
  }

  async batch(): Promise<void> {
    if (!this.has('anim.retarget.batch')) return;
    let paths: string[] = [];
    try { paths = await this.askPaths(true); } catch (err) { this.fail(message(err)); return; }
    if (paths.length === 0) return;
    await this.guard('Retargeting', async () => {
      await this.refreshClips();
      const before = new Set(this.clips.map((c) => c.name));
      const out = readBatch(await this.deps.engine.call('anim.retarget.batch', { paths, options: this.args() }));
      const added = await this.land(before, out.selected);
      const text = `${tn(out.added.length, '{n} clip retargeted', '{n} clips retargeted')}${out.failed ? ` · ${out.failed} ${t('failed')}` : ''}`;
      this.status = `${text}${added ? `: ${added}` : ''}`;
      this.failed = out.added.length === 0;
      this.deps.toast(text, out.added.length === 0 ? 'error' : 'info');
    });
  }
}
