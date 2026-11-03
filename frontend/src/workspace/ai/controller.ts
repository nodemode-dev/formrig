import type { ShellDeps } from '../../shell/deps';
import { t } from '../../ui/i18n';
import { askAddonLicense, lastConflictAccepted } from '../face/addon-dialog';
import type { DocSummary } from '../types';
import * as api from './api';
import { readCandidates, readCompare, rec, type Candidate, type CompareResult, type ConsentPlan, type JobState, type ModelInfo, type OptionSpec, type Recipe } from './types';

const SELECT_KEY = 'formrig.ai.model';
const message = (err: unknown): string => (err instanceof Error ? err.message : String(err));
const sleep = (ms: number): Promise<void> => new Promise((r) => setTimeout(r, ms));

function load(key: string): string | null {
  try { return localStorage.getItem(key); } catch { return null; }
}

function save(key: string, value: string): void {
  try { localStorage.setItem(key, value); } catch { return; }
}

export type Side = 'live' | number | 'geometric';

export class AiController {
  summary: DocSummary | null = null;
  models: ModelInfo[] = [];
  candidates: Candidate[] = [];
  recipes: Recipe[] = [];
  recipe: string | null = null;
  limbs: string[] = [];
  job: JobState | null = null;
  selected: string | null = load(SELECT_KEY);
  localOnly = true;
  hostReady: boolean | null = null;
  specs: OptionSpec[] = [];
  values: Record<string, Record<string, unknown>> = {};
  can = { apply: false, compare: false, blend: false };
  compare: CompareResult | null = null;
  compareOf = '';
  regions = new Set<string>();
  from: number | 'geometric' = 'geometric';
  amount = 1;
  note = '';
  working = 0;
  private readonly listeners = new Set<() => void>();
  private ticket = 0;
  private polling = false;

  constructor(private readonly deps: ShellDeps) {
    this.localOnly = deps.prefs().localOnly;
    deps.onPrefs((p, keys) => {
      if (!keys.includes('localOnly')) return;
      this.localOnly = p.localOnly;
      void api.setLocalOnly(p.localOnly).catch(() => undefined);
      this.emit();
    });
  }

  onChange(cb: () => void): void { this.listeners.add(cb); }

  private emit(): void { for (const cb of this.listeners) cb(); }

  get hasMesh(): boolean { return (this.summary?.meshes.length ?? 0) > 0; }
  get hasSkeleton(): boolean { return (this.summary?.skeleton?.joints.length ?? 0) > 0; }
  get running(): boolean { return this.job?.state === 'running'; }
  get current(): ModelInfo | null { return this.models.find((m) => m.id === this.selected) ?? null; }
  get currentRecipe(): Recipe | null { return this.recipes.find((r) => r.id === this.recipe) ?? this.recipes[0] ?? null; }

  pickRecipe(id: string): void {
    if (id === this.recipe) return;
    this.recipe = id;
    this.emit();
  }

  async copyInstallLine(r: Recipe): Promise<void> {
    try {
      await navigator.clipboard.writeText(r.installLine);
      this.deps.toast(t('Install line copied'), 'info');
    } catch { this.deps.toast(t('Could not copy. Select the line and copy it by hand.'), 'error'); }
  }

  select(id: string | null): void {
    if (id === this.selected) return;
    this.selected = id;
    if (id) save(SELECT_KEY, id);
    this.specs = [];
    this.emit();
    void this.loadSpecs();
  }

  async loadSpecs(): Promise<void> {
    const id = this.selected;
    const m = this.current;
    if (!id || !m || !m.installed) { if (this.specs.length) { this.specs = []; this.emit(); } return; }
    try {
      const specs = await api.modelOptions(id);
      if (this.selected !== id) return;
      this.specs = specs;
    } catch { this.specs = []; }
    this.emit();
  }

  option(spec: OptionSpec): string | number | boolean | null {
    const v = this.values[this.selected ?? '']?.[spec.name];
    return typeof v === 'string' || typeof v === 'number' || typeof v === 'boolean' ? v : spec.def;
  }

  setOption(spec: OptionSpec, value: string | number | boolean): void {
    const id = this.selected ?? '';
    this.values[id] = { ...this.values[id], [spec.name]: value };
    this.emit();
  }

  setFrom(v: number | 'geometric'): void { this.from = v; this.emit(); }
  setAmount(v: number): void { this.amount = v; this.emit(); }

  toggleRegion(name: string): void {
    if (!this.regions.delete(name)) this.regions.add(name);
    this.emit();
  }

  blocked(m: ModelInfo): boolean {
    return this.localOnly && (m.kind === 'cloud' || (!m.installed && m.needsConsent));
  }

  unavailable(m: ModelInfo): boolean {
    return m.kind !== 'cloud' && (!m.hardwareOk || (m.installed && m.probe !== null && !m.probe.available));
  }

  async setSummary(s: DocSummary | null): Promise<void> {
    this.summary = s;
    this.compare = null;
    this.emit();
    await this.refreshEngine();
  }

  async init(): Promise<void> {
    const remote = await api.readLocalOnly();
    if (remote !== null && remote !== this.localOnly) void api.setLocalOnly(this.localOnly).catch(() => undefined);
    await this.refresh();
  }

  async refresh(): Promise<void> {
    try {
      const list = await api.listModels();
      let keys: Record<string, boolean> = {};
      try { keys = await api.keyStatus(); } catch { keys = {}; }
      this.models = list.map((m) => ({ ...m, keySet: keys[m.id] === true }));
      this.hostReady = true;
      try { this.recipes = await api.listRecipes(); } catch { this.recipes = []; }
      void this.probeAll();
      if (!this.selected || !this.models.some((m) => m.id === this.selected)) this.selected = this.models[0]?.id ?? null;
    } catch (err) {
      this.hostReady = false;
      this.note = message(err);
    }
    this.emit();
    await this.refreshEngine();
    if (!this.specs.length) void this.loadSpecs();
  }

  private async probeAll(): Promise<void> {
    const local = this.models.filter((m) => m.kind !== 'cloud');
    const results = await Promise.all(local.map(async (m) => { try { return [m.id, await api.probeModel(m.id)] as const; } catch { return [m.id, null] as const; } }));
    const byId = new Map(results);
    this.models = this.models.map((m) => ({ ...m, probe: byId.get(m.id) ?? m.probe }));
    this.emit();
  }

  private async refreshEngine(): Promise<void> {
    const mine = ++this.ticket;
    try {
      const cat = await this.deps.engine.catalogue();
      const ids = new Set(cat.commands.map((c) => c.id));
      this.can = { apply: ids.has('ai.apply'), compare: ids.has('skin.compare'), blend: ids.has('skin.blend') };
    } catch { return; }
    if (mine !== this.ticket) return;
    if (this.can.apply && this.hasMesh) {
      try { this.candidates = readCandidates(await this.deps.engine.call<unknown>('ai.candidates')); } catch { this.candidates = []; }
    } else this.candidates = [];
    let skeleton = this.hasSkeleton;
    if (skeleton) {
      try { skeleton = ((await this.deps.engine.call<DocSummary>('doc.summary')).skeleton?.joints.length ?? 0) > 0; } catch { skeleton = false; }
    }
    if (skeleton) {
      try {
        const raw = rec(await this.deps.engine.call<unknown>('rig.limbs'));
        const list = Array.isArray(raw.limbs) ? raw.limbs : [];
        this.limbs = list.map((l) => rec(l).name).filter((n): n is string => typeof n === 'string');
      } catch { this.limbs = []; }
    } else this.limbs = [];
    if (mine !== this.ticket) return;
    const valid = new Set(this.limbs);
    for (const r of Array.from(this.regions)) if (!valid.has(r)) this.regions.delete(r);
    if (typeof this.from === 'number' && !this.candidates.some((c) => c.index === this.from)) this.from = 'geometric';
    this.emit();
  }

  private async guarded<T>(label: string, fn: () => Promise<T>): Promise<T | null> {
    const end = this.deps.status.working(label);
    this.working += 1;
    this.note = '';
    this.emit();
    try { return await fn(); } catch (err) {
      this.note = message(err);
      this.deps.toast(this.note, 'error');
      return null;
    } finally {
      this.working -= 1;
      end();
      this.emit();
    }
  }

  async install(m: ModelInfo): Promise<void> {
    if (this.blocked(m)) return;
    const licence = m.weights.find((w) => w.licence)?.licence ?? m.codeLicence;
    const url = m.weights.find((w) => w.licenceUrl)?.licenceUrl ?? m.codeLicenceUrl;
    let plan: ConsentPlan = { parts: [], sourceBuilds: [] };
    try { plan = await api.modelConsent(m.id); } catch { plan = { parts: [], sourceBuilds: [] }; }
    const agreed = await askAddonLicense({ name: m.name, license: licence, licenseUrl: url, sizeMb: m.sizeMb > 0 ? m.sizeMb : null, notes: m.notes, parts: plan.parts, sourceBuilds: plan.sourceBuilds });
    if (!agreed) { this.note = t('Install cancelled'); this.emit(); return; }
    const conflicts = lastConflictAccepted();
    const started = await this.guarded('Installing model', async () => { await api.installModel(m.id, true, conflicts); return true; });
    if (started) await this.follow({ id: m.id, model: m.id, op: 'install', state: 'running', fraction: 0, stage: '', error: null, result: null }, m.id);
  }

  async run(m: ModelInfo): Promise<void> {
    if (!this.hasMesh) return;
    const job = await this.guarded('Running model', () => api.runModel(m.id, this.values[m.id] ?? {}));
    if (job) await this.follow(job, m.id);
  }

  async remove(m: ModelInfo): Promise<void> {
    await this.guarded('Removing model', () => api.removeModel(m.id));
    await this.refresh();
  }

  async cancel(): Promise<void> {
    const job = this.job;
    if (!job || job.state !== 'running') return;
    try { await api.cancelJob(job.id); } catch (err) { this.deps.toast(message(err), 'error'); }
  }

  private async follow(first: JobState, model: string): Promise<void> {
    if (this.polling) return;
    this.polling = true;
    this.job = { ...first, model: first.model || model };
    this.emit();
    try {
      for (let i = 0; i < 36000; i++) {
        if (this.job.state !== 'running' && this.job.state !== 'queued' && i > 0) break;
        await sleep(i < 5 ? 250 : 500);
        try { this.job = this.job.op === 'install' ? await api.installProgress(model) : { ...(await api.jobState(this.job.id)), model, op: 'run' }; } catch (err) {
          this.job = { ...this.job, state: 'error', error: message(err) };
        }
        this.emit();
        if (this.job.state !== 'running' && this.job.state !== 'queued') break;
      }
    } finally { this.polling = false; }
    const done = this.job;
    if (done.state === 'error' && done.error) this.deps.toast(done.error, 'error');
    if (done.state === 'done' && done.op === 'run') await this.land(done);
    if (done.op === 'install' || done.state === 'done') await this.refresh();
    this.emit();
  }

  private async land(job: JobState): Promise<void> {
    if (this.can.apply) await this.guarded('Adding candidate', async () => { await api.applyJob(job.id, 'candidate'); });
    await this.refreshEngine();
    if (this.candidates.length) this.note = t('Result stored as a candidate');
    this.emit();
  }

  async applyCandidate(c: Candidate): Promise<void> {
    const ok = await this.guarded('Applying candidate', async () => {
      await this.deps.engine.call('ai.apply', { candidate: c.index, mode: 'replace' });
      return true;
    });
    if (ok) { this.note = t('Candidate applied'); await this.refreshEngine(); }
  }

  async removeCandidate(c: Candidate): Promise<void> {
    await this.guarded('Removing candidate', async () => { await this.deps.engine.call('ai.candidate.remove', { index: c.index }); });
    await this.refreshEngine();
  }

  async runCompare(): Promise<void> {
    if (!this.can.compare) return;
    const b = this.from;
    const out = await this.guarded('Comparing', async () => readCompare(await this.deps.engine.call<unknown>('skin.compare', { a: 'live', b })));
    if (out) { this.compare = out; this.compareOf = String(b); this.emit(); }
  }

  async blend(): Promise<void> {
    if (!this.can.blend || this.regions.size === 0) return;
    const regions = Array.from(this.regions).map((limb) => ({ limb }));
    const ok = await this.guarded('Blending', async () => {
      await this.deps.engine.call('skin.blend', { from: this.from, regions, amount: this.amount });
      return true;
    });
    if (ok) {
      await this.runCompare();
      this.note = t('Weights blended');
      this.emit();
    }
  }
}
