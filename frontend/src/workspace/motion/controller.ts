import type { ShellDeps } from '../../shell/deps';
import { t } from '../../ui/i18n';
import type { RigController } from '../rig';
import type { DocSummary, JointInfo } from '../types';
import { readParts, readState, type ParamId, type PartInfo, type SpringState } from './types';

const PREVIEW_KEY = 'formrig.motion.preview';
const SHOW_KEY = 'formrig.motion.colliders';

const message = (err: unknown): string => (err instanceof Error ? err.message : String(err));

function flag(key: string, fallback: boolean): boolean {
  try {
    const v = localStorage.getItem(key);
    return v === null ? fallback : v === '1';
  } catch { return fallback; }
}

function keep(key: string, on: boolean): void {
  try { localStorage.setItem(key, on ? '1' : '0'); } catch { return; }
}

export class MotionController {
  summary: DocSummary | null = null;
  state: SpringState = { colliders: [], groups: [], springs: [] };
  parts: PartInfo[] = [];
  available = false;
  preview = flag(PREVIEW_KEY, true);
  showColliders = flag(SHOW_KEY, true);
  working = 0;
  note = '';
  rev = 0;
  stateRev = 0;
  resetHook: (() => void) | null = null;
  private ticket = 0;
  private catalogue: Promise<void> | null = null;
  private readonly listeners = new Set<() => void>();

  constructor(private readonly deps: ShellDeps, readonly rig: RigController) {}

  onChange(cb: () => void): void { this.listeners.add(cb); }

  emit(): void { for (const cb of this.listeners) cb(); }

  get joints(): JointInfo[] { return this.summary?.skeleton?.joints ?? []; }

  get hasSkeleton(): boolean { return this.joints.length > 0; }

  get meshes(): Array<{ name: string; index: number }> {
    return (this.summary?.meshes ?? []).map((m, index) => ({ name: m.name, index }));
  }

  private probe(): Promise<void> {
    this.catalogue ??= this.deps.engine.catalogue().then((c) => {
      this.available = c.commands.some((x) => x.id === 'spring.state');
    }).catch(() => { this.available = false; });
    return this.catalogue;
  }

  setSummary(s: DocSummary | null): void {
    this.summary = s;
    this.rev++;
    void this.fetchState();
    this.emit();
  }

  private async fetchState(): Promise<void> {
    const mine = ++this.ticket;
    await this.probe();
    if (mine !== this.ticket) return;
    if (!this.summary || !this.hasSkeleton || !this.available) {
      this.state = { colliders: [], groups: [], springs: [] };
      this.parts = [];
      this.stateRev++;
      this.emit();
      return;
    }
    try {
      const [raw, parts] = await Promise.all([
        this.deps.engine.call<unknown>('spring.state'),
        this.deps.engine.call<unknown>('skin.parts').catch(() => null),
      ]);
      if (mine !== this.ticket) return;
      this.state = readState(raw);
      this.parts = readParts(parts);
    } catch {
      if (mine !== this.ticket) return;
      this.state = { colliders: [], groups: [], springs: [] };
    }
    this.stateRev++;
    this.emit();
  }

  private async run(label: string, fn: () => Promise<string | void>): Promise<boolean> {
    if (this.working > 0) return false;
    const end = this.deps.status.working(label);
    this.working++;
    this.emit();
    let ok = false;
    try {
      const msg = await fn();
      if (typeof msg === 'string') this.note = msg;
      ok = true;
    } catch (err) {
      this.note = message(err);
      this.deps.toast(message(err), 'error');
      this.deps.status.setHint(message(err), true);
    } finally {
      this.working--;
      end();
      this.emit();
    }
    if (ok) await this.fetchState();
    return ok;
  }

  setPreview(on: boolean): void {
    this.preview = on;
    keep(PREVIEW_KEY, on);
    this.emit();
  }

  setShowColliders(on: boolean): void {
    this.showColliders = on;
    keep(SHOW_KEY, on);
    this.emit();
  }

  async autoColliders(): Promise<void> {
    await this.run('Auto colliders', async () => {
      await this.deps.engine.call('spring.colliders.auto', {});
      return t('Colliders placed');
    });
  }

  async removeCollider(name: string): Promise<void> {
    await this.run('Remove collider', async () => { await this.deps.engine.call('spring.collider.remove', { name }); });
  }

  async addChain(root: string, tip: string, name: string): Promise<boolean> {
    return this.run('Add chain', async () => {
      const args: Record<string, unknown> = { root };
      if (tip) args.tip = tip;
      if (name) args.name = name;
      await this.deps.engine.call('spring.chain.add', args);
      return t('Chain added');
    });
  }

  async addChainFromPart(mesh: number, component: number, joints: number): Promise<boolean> {
    return this.run('Chain from part', async () => {
      await this.deps.engine.call('spring.chain.from_part', { mesh, component, joints });
      return t('Chain added');
    });
  }

  async setChain(name: string, id: ParamId, value: number): Promise<void> {
    const chain = this.state.springs.find((c) => c.name === name);
    if (chain) for (const j of chain.joints) j[id] = value;
    await this.run('Chain settings', async () => { await this.deps.engine.call('spring.chain.set', { name, [id]: value }); });
  }

  async removeChain(name: string): Promise<void> {
    await this.run('Remove chain', async () => { await this.deps.engine.call('spring.chain.remove', { name }); });
  }

  async reset(): Promise<void> {
    this.resetHook?.();
    try { await this.deps.engine.call('spring.reset', {}); } catch (err) { this.deps.status.setHint(message(err), true); }
  }
}
