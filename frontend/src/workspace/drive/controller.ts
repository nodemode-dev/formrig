import type { ShellDeps } from '../../shell/deps';
import { t } from '../../ui/i18n';
import type { SkinController } from '../skin/controller';
import type { SkinReport } from '../skin/types';
import type { DocSummary, JointInfo } from '../types';

const HELPERS_KEY = 'formrig.drive.helpers';

export interface Parameter { name: string; min: number; max: number; default: number; value: number }

export interface DriverRec {
  id: string;
  group: string;
  kind: string;
  source?: { joint?: string; channel?: string; parameter?: string };
  target?: { joint?: string; channel?: string; morph?: { mesh: number; name: string }; parameter?: string };
  map?: { type?: string; in?: number[]; out?: number[]; clamp?: boolean };
  fraction?: number;
}

export interface CorrectiveRec { name: string; mesh: number | string; morph: number | string; morph_index?: number; joint: string; axis: string; angle_deg: number; method: string }

export interface MorphMesh { mesh: number; name: string; morphs: Array<{ index: number; name: string; weight: number }> }

export interface HelperSettings {
  twist: { upper_arm: number; forearm: number; thigh: number; shin: number };
  volume: { hips: boolean; knees: boolean; elbows: boolean; shoulders: boolean; wrists: boolean };
}

export interface Measure { score: number; detail: string; rom: number | null; worst: number | null; worstJoint: string }
export interface Compare { label: string; before: Measure | null; after: Measure | null }

export const DEFAULT_HELPERS: HelperSettings = {
  twist: { upper_arm: 2, forearm: 2, thigh: 2, shin: 1 },
  volume: { hips: true, knees: true, elbows: false, shoulders: false, wrists: false },
};

export const TWIST_LIMITS: Record<keyof HelperSettings['twist'], number> = { upper_arm: 3, forearm: 3, thigh: 3, shin: 2 };

const message = (err: unknown): string => (err instanceof Error ? err.message : String(err));

function loadHelpers(): HelperSettings {
  try {
    const raw = localStorage.getItem(HELPERS_KEY);
    if (!raw) return structuredClone(DEFAULT_HELPERS);
    const p = JSON.parse(raw) as Partial<HelperSettings>;
    return { twist: { ...DEFAULT_HELPERS.twist, ...p.twist }, volume: { ...DEFAULT_HELPERS.volume, ...p.volume } };
  } catch { return structuredClone(DEFAULT_HELPERS); }
}

export class DriveController {
  summary: DocSummary | null = null;
  rev = 0;
  stateRev = 0;
  parameters: Parameter[] = [];
  drivers: DriverRec[] = [];
  correctives: CorrectiveRec[] = [];
  morphs: MorphMesh[] = [];
  corrTargets = new Map<string, Array<{ mesh: number | string; morph: number | string }>>();
  helpers: HelperSettings = loadHelpers();
  compare: Compare = { label: '', before: null, after: null };
  working = 0;
  note = '';
  preview = new Map<string, number>();
  previewHook: (() => void) | null = null;
  private ticket = 0;
  private readonly listeners = new Set<() => void>();

  constructor(private readonly deps: ShellDeps, readonly skin: SkinController, readonly clipIndex: () => number) {}

  onChange(cb: () => void): void { this.listeners.add(cb); }

  emit(): void { for (const cb of this.listeners) cb(); }

  get joints(): JointInfo[] { return this.summary?.skeleton?.joints ?? []; }

  get hasSkeleton(): boolean { return this.joints.length > 0; }

  get bound(): boolean { return this.skin.bound; }

  get live(): boolean { return this.drivers.length > 0 || this.correctives.length > 0; }

  get helperJoints(): string[] {
    return this.joints.map((j) => j.name).filter((n) => /_twist_\d+$|_vol$/.test(n));
  }

  setSummary(s: DocSummary | null): void {
    this.summary = s;
    this.rev++;
    void this.fetchState();
    this.emit();
  }

  private async fetchState(): Promise<void> {
    const mine = ++this.ticket;
    if (!this.summary || !this.hasSkeleton) {
      this.parameters = []; this.drivers = []; this.correctives = [];
      this.emit();
      return;
    }
    try {
      const r = await this.deps.engine.call<{ parameters?: Parameter[]; drivers?: DriverRec[]; correctives?: CorrectiveRec[]; morphs?: MorphMesh[] }>('drive.state');
      if (mine !== this.ticket) return;
      this.morphs = Array.isArray(r.morphs) ? r.morphs : [];
      this.parameters = Array.isArray(r.parameters) ? r.parameters : [];
      this.drivers = Array.isArray(r.drivers) ? r.drivers : [];
      const all = Array.isArray(r.correctives) ? r.correctives : [];
      this.corrTargets = new Map();
      for (const c of all) {
        const list = this.corrTargets.get(c.name) ?? [];
        list.push({ mesh: c.mesh, morph: c.morph_index ?? c.morph });
        this.corrTargets.set(c.name, list);
      }
      this.correctives = all.filter((c, i) => all.findIndex((x) => x.name === c.name) === i);
    } catch {
      if (mine !== this.ticket) return;
      this.parameters = []; this.drivers = []; this.correctives = []; this.morphs = [];
    }
    for (const k of Array.from(this.preview.keys())) if (!this.correctives.some((c) => c.name === k)) this.preview.delete(k);
    this.stateRev++;
    this.emit();
  }

  setHelpers(patch: { twist?: Partial<HelperSettings['twist']>; volume?: Partial<HelperSettings['volume']> }): void {
    this.helpers = { twist: { ...this.helpers.twist, ...patch.twist }, volume: { ...this.helpers.volume, ...patch.volume } };
    try { localStorage.setItem(HELPERS_KEY, JSON.stringify(this.helpers)); } catch { this.emit(); return; }
    this.emit();
  }

  private async run<T>(label: string, fn: () => Promise<T>): Promise<T | undefined> {
    const end = this.deps.status.working(label);
    this.working++;
    this.emit();
    try { return await fn(); } catch (err) {
      this.deps.toast(message(err), 'error');
      this.deps.status.setHint(message(err), true);
      return undefined;
    } finally {
      this.working--;
      end();
      this.emit();
    }
  }

  private async measure(): Promise<Measure | null> {
    await this.skin.runReport('rom');
    return summarize(this.skin.report, (i) => this.skin.jointName(i));
  }

  async addHelpers(): Promise<void> {
    await this.helperAction('Add helpers', 'helpers.add', { twist: this.helpers.twist, volume: this.helpers.volume });
  }

  async removeHelpers(): Promise<void> {
    await this.helperAction('Remove helpers', 'helpers.remove', {});
  }

  private async helperAction(label: string, name: string, args: object): Promise<void> {
    if (this.working > 0) return;
    let left: string[] = [];
    const ok = await this.run(label, async () => {
      const before = await this.measure();
      this.compare = { label, before, after: null };
      this.emit();
      const reply = await this.deps.engine.call<{ rom?: { left_out?: unknown } }>(name, args);
      const out = reply?.rom?.left_out;
      left = Array.isArray(out) ? out.filter((x): x is string => typeof x === 'string') : [];
      return true;
    });
    if (!ok) return;
    const after = await this.run('Skin report', () => this.measure());
    this.compare = { ...this.compare, after: after ?? null };
    this.note = `${t(label)} · ${t('done')}${left.length ? `. ${t('Left out because it lowered range of motion')}: ${left.map((k) => t(k)).join(', ')}.` : ''}`;
    this.emit();
  }

  async generate(joint: string, axis: string, angle: number, method: string, toward: string): Promise<void> {
    await this.run('Generate corrective', async () => {
      const args: Record<string, unknown> = { joint, axis, angle_deg: angle, method };
      if (axis === 'swing' && toward !== 'auto') args.toward = toward;
      const r = await this.deps.engine.call<{ corrective?: { name?: string } }>('corrective.generate', args);
      this.note = r?.corrective?.name ? `${t('Created')} ${r.corrective.name}` : t('Corrective created');
      return true;
    });
  }

  async removeCorrective(name: string): Promise<void> {
    await this.run('Remove corrective', async () => { await this.deps.engine.call('corrective.remove', { name }); return true; });
  }

  setPreview(name: string, value: number): void {
    this.preview.set(name, value);
    this.previewHook?.();
    this.emit();
  }

  async setParameter(name: string, value: number): Promise<void> {
    const p = this.parameters.find((x) => x.name === name);
    if (p) p.value = value;
    await this.run('Set parameter', async () => { await this.deps.engine.call('drive.set', { name, value }); return true; });
  }

  async addParameter(name: string, min: number, max: number, def: number): Promise<boolean> {
    return (await this.run('Add parameter', async () => {
      await this.deps.engine.call('drive.parameter', { name, min, max, default: def, value: def });
      return true;
    })) === true;
  }

  async addDriver(driver: DriverRec): Promise<boolean> {
    return (await this.run('Add driver', async () => { await this.deps.engine.call('drive.driver.add', { driver }); return true; })) === true;
  }

  async removeDriver(id: string): Promise<void> {
    await this.run('Remove driver', async () => { await this.deps.engine.call('drive.driver.remove', { id }); return true; });
  }

  async bake(): Promise<void> {
    const clip = this.clipIndex();
    if (clip < 0) return;
    await this.run('Bake drivers', async () => {
      await this.deps.engine.call('drive.bake', { clip });
      this.note = t('Baked into the clip');
      return true;
    });
  }
}

function summarize(r: SkinReport | null, name: (i: number) => string): Measure | null {
  if (!r) return null;
  const sec = r.sections.find((s) => /range|rom/i.test(`${s.id} ${s.title}`));
  const w = sec?.worst[0];
  const val = typeof sec?.value === 'number' ? sec.value : sec ? Number(sec.value) : NaN;
  return {
    score: r.score,
    detail: sec?.detail ?? '',
    rom: Number.isFinite(val) ? val : null,
    worst: w ? w.value : null,
    worstJoint: w && w.joint !== undefined && w.joint !== null ? name(w.joint) : '',
  };
}
