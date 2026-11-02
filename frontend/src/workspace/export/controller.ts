import type { ShellDeps } from '../../shell/deps';
import { readFindings, readProfiles, type Finding, type Profile } from './types';

export interface Caps { profiles: boolean; check: boolean; run: boolean; vrm: boolean }

export class ExportData {
  caps: Caps = { profiles: false, check: false, run: false, vrm: false };
  profiles: Profile[] = [];

  constructor(private readonly deps: ShellDeps) {}

  async load(): Promise<void> {
    const c = await this.deps.engine.catalogue();
    const has = (id: string): boolean => c.commands.some((x) => x.id === id);
    this.caps = { profiles: has('export.profiles'), check: has('export.check'), run: has('export.run'), vrm: has('vrm.meta.set') };
    if (!this.caps.profiles) { this.profiles = []; return; }
    try { this.profiles = readProfiles(await this.deps.engine.call('export.profiles')); } catch { this.profiles = []; }
  }

  async check(profile: string, options: Record<string, unknown>): Promise<Finding[]> {
    return readFindings(await this.deps.engine.call('export.check', { profile, options }));
  }

  async vrm(): Promise<{ findings: Finding[]; meta: Record<string, unknown> | undefined }> {
    const s = await this.deps.engine.call<{ errors?: unknown[]; warnings?: unknown[]; meta?: Record<string, unknown> }>('vrm.state');
    const text = (v: unknown): string => (typeof v === 'string' ? v : JSON.stringify(v));
    const findings: Finding[] = [...(s.errors ?? []).map((x) => ({ severity: 'error' as const, text: text(x), fix: '', auto: false })), ...(s.warnings ?? []).map((x) => ({ severity: 'warning' as const, text: text(x), fix: '', auto: false }))];
    return { findings, meta: s.meta };
  }
}
