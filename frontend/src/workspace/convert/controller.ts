import type { ShellDeps } from '../../shell/deps';
import { t } from '../../ui/i18n';
import type { DocSummary } from '../types';
import { readDetection, TARGETS, TARGET_LABEL, type Detection, type Target } from './types';

const TARGET_KEY = 'formrig.convert.target';
const FOLD_KEY = 'formrig.convert.map';

const message = (err: unknown): string => (err instanceof Error ? err.message : String(err));

function load(key: string): string | null {
  try { return localStorage.getItem(key); } catch { return null; }
}

function save(key: string, value: string): void {
  try { localStorage.setItem(key, value); } catch { return; }
}

export class ConvertController {
  summary: DocSummary | null = null;
  detection: Detection | null = null;
  available: boolean | null = null;
  target: Target = 'mixamo';
  open = false;
  unmappedOnly = false;
  working = 0;
  note = '';
  private ticket = 0;
  private readonly listeners = new Set<() => void>();

  constructor(private readonly deps: ShellDeps) {
    const saved = load(TARGET_KEY);
    if (saved && (TARGETS as readonly string[]).includes(saved)) this.target = saved as Target;
    this.open = load(FOLD_KEY) === '1';
  }

  onChange(cb: () => void): void { this.listeners.add(cb); }

  private emit(): void { for (const cb of this.listeners) cb(); }

  get joints(): Array<{ index: number; name: string }> {
    return this.detection?.rows ?? [];
  }

  get hasSkeleton(): boolean {
    return (this.summary?.skeleton?.joints.length ?? 0) > 0;
  }

  get mappedCount(): number {
    const d = this.detection;
    if (!d) return 0;
    return this.joints.filter((j) => d.map.has(j.name)).length;
  }

  setTarget(target: Target): void {
    if (target === this.target) return;
    this.target = target;
    save(TARGET_KEY, target);
    this.emit();
  }

  setOpen(open: boolean): void {
    if (open === this.open) return;
    this.open = open;
    save(FOLD_KEY, open ? '1' : '0');
    this.emit();
  }

  setUnmappedOnly(on: boolean): void {
    if (on === this.unmappedOnly) return;
    this.unmappedOnly = on;
    this.emit();
  }

  setSummary(s: DocSummary | null): void {
    this.summary = s;
    void this.detect();
    this.emit();
  }

  private async probe(): Promise<boolean> {
    if (this.available === true) return true;
    try {
      const cat = await this.deps.engine.catalogue();
      this.available = cat.commands.some((c) => c.id === 'rig.detect');
    } catch { this.available = false; }
    return this.available;
  }

  async detect(): Promise<void> {
    const mine = ++this.ticket;
    if (!this.hasSkeleton) {
      if (this.detection) { this.detection = null; this.emit(); }
      return;
    }
    if (!(await this.probe())) { if (mine === this.ticket) this.emit(); return; }
    try {
      const raw = await this.deps.engine.call<unknown>('rig.detect');
      if (mine !== this.ticket) return;
      this.detection = readDetection(raw);
    } catch {
      if (mine !== this.ticket) return;
      this.detection = null;
    }
    this.emit();
  }

  private async run(label: string, fn: () => Promise<void>): Promise<boolean> {
    const end = this.deps.status.working(label);
    this.working += 1;
    this.emit();
    try { await fn(); return true; } catch (err) {
      this.note = message(err);
      this.deps.toast(this.note, 'error');
      return false;
    } finally {
      this.working -= 1;
      end();
      await this.detect();
      this.emit();
    }
  }

  async keepNames(): Promise<void> {
    this.note = '';
    const ok = await this.run('Converting', async () => { await this.deps.engine.call('rig.convert', { mode: 'preserve' }); });
    if (ok) { this.note = t('Names kept, map stored'); this.emit(); }
  }

  async renameTo(): Promise<void> {
    this.note = '';
    const target = this.target;
    const ok = await this.run('Converting', async () => { await this.deps.engine.call('rig.convert', { mode: 'rename', target }); });
    if (ok) { this.note = `${t('Renamed to')} ${t(TARGET_LABEL[target])}`; this.emit(); }
  }

  async setMap(joint: string, canonical: string): Promise<void> {
    this.note = '';
    await this.run('Mapping', async () => { await this.deps.engine.call('rig.map.set', { joint, canonical: canonical === '' ? null : canonical }); });
  }

  async clearMap(): Promise<void> {
    this.note = '';
    const ok = await this.run('Mapping', async () => { await this.deps.engine.call('rig.map.clear'); });
    if (ok) { this.note = t('Map cleared'); this.emit(); }
  }
}
