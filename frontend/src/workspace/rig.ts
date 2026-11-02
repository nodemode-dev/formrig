import { EngineError } from '../engine/service';
import type { ShellDeps } from '../shell/deps';
import { confirmAction } from '../ui/dialogs';
import { t } from '../ui/i18n';
import type { CheckResult, DocSummary, RigMarker, RigMode, RigState, RigTemplate, Vec3 } from './types';

export type RollMode = 'auto' | 'world_up' | 'plane';
export type Stage = 'none' | 'markers' | 'skeleton' | 'bound';

export const DEFAULT_TEMPLATE: RigTemplate = { kind: 'humanoid', fingers: 5, spine: 3, neck: 1, tail: 0, face: false };

const message = (err: unknown): string => (err instanceof Error ? err.message : String(err));

export function stageOf(state: RigState | null): Stage {
  const s = (state?.stage ?? 'none').toLowerCase();
  return s === 'markers' || s === 'skeleton' || s === 'bound' ? s : 'none';
}

export function markerState(m: RigMarker): 'user' | 'guess' | 'missing' | 'optional' | 'skipped' {
  if (m.skip) return 'skipped';
  if (m.position) return m.source.toLowerCase() === 'user' ? 'user' : 'guess';
  return m.required ? 'missing' : 'optional';
}

export class RigController {
  state: RigState | null = null;
  confidence: Record<string, number> = {};
  check: CheckResult | null = null;
  summary: DocSummary | null = null;
  mode: RigMode = 'view';
  active: string | null = null;
  mirror = true;
  roll: RollMode = 'auto';
  busy = false;
  private readonly listeners = new Set<() => void>();
  private checkTicket = 0;

  constructor(private readonly deps: ShellDeps) {}

  onChange(cb: () => void): void { this.listeners.add(cb); }

  private emit(): void { for (const cb of this.listeners) cb(); }

  get hasMesh(): boolean { return (this.summary?.meshes.length ?? 0) > 0; }

  get ownStage(): Stage { return stageOf(this.state); }

  get stage(): Stage {
    const own = stageOf(this.state);
    if (own !== 'none' || (this.summary?.skeleton?.joints.length ?? 0) < 2) return own;
    return this.summary?.meshes.some((m) => m.skinned) ? 'bound' : 'skeleton';
  }

  get markers(): RigMarker[] { return this.state?.markers ?? []; }

  setSummary(s: DocSummary | null): void {
    this.summary = s;
    this.state = s?.rig ?? null;
    if (!this.hasMesh) { this.check = null; if (this.mode !== 'view') this.mode = 'view'; }
    if ((this.mode === 'paint' || this.mode === 'pose') && this.stage !== 'bound') this.mode = 'view';
    if (this.active && !this.markers.some((m) => m.id === this.active)) this.active = null;
    this.emit();
  }

  setMode(mode: RigMode): void {
    if (mode === this.mode) return;
    if (mode !== 'view' && !this.hasMesh) return;
    if ((mode === 'paint' || mode === 'pose') && this.stage !== 'bound') return;
    this.mode = mode;
    this.emit();
  }

  setActive(id: string | null): void {
    if (id === this.active) return;
    this.active = id;
    this.emit();
  }

  step(dir: 1 | -1): void {
    const list = this.markers;
    if (!list.length) return;
    const at = list.findIndex((m) => m.id === this.active);
    this.setActive(list[(at + dir + list.length) % list.length]?.id ?? null);
  }

  toggleMirror(): void {
    this.mirror = !this.mirror;
    this.emit();
  }

  setRoll(mode: RollMode): void {
    this.roll = mode;
    this.emit();
  }

  private applyState(r: RigState | undefined): void {
    if (!r || !Array.isArray(r.markers)) return;
    this.state = r;
    if (r.confidence) this.confidence = r.confidence;
    this.emit();
  }

  private async run<T>(label: string, fn: () => Promise<T>): Promise<T | undefined> {
    const end = this.deps.status.working(label);
    this.busy = true;
    this.emit();
    try { return await fn(); } catch (err) {
      this.deps.toast(message(err), 'error');
      this.deps.status.setHint(message(err), true);
      return undefined;
    } finally {
      this.busy = false;
      end();
      this.emit();
    }
  }

  async runCheck(): Promise<void> {
    const mine = ++this.checkTicket;
    if (!this.hasMesh) { this.check = null; this.emit(); return; }
    try {
      const r = await this.deps.engine.call<CheckResult>('mesh.check');
      if (mine !== this.checkTicket) return;
      this.check = r;
    } catch {
      if (mine !== this.checkTicket) return;
      this.check = null;
    }
    this.emit();
  }

  async fix(fix: string): Promise<void> {
    await this.run('Fixing', async () => { await this.deps.engine.call('mesh.fix', { fix }); });
  }

  async template(cfg: Partial<RigTemplate> & { kind: string }): Promise<boolean> {
    if (!this.hasMesh) return false;
    const ok = await this.run('Template', async () => {
      this.confidence = {};
      this.applyState(await this.deps.engine.call<RigState>('rig.template', cfg));
      return true;
    });
    if (ok) this.setMode('markers');
    return ok === true;
  }

  async guess(onlyMissing: boolean, cfg: RigTemplate): Promise<void> {
    if (!this.hasMesh) return;
    if (!this.state?.template && !(await this.template(cfg))) return;
    await this.run('Guessing markers', async () => {
      this.applyState(await this.deps.engine.call<RigState>('rig.guess', { only_missing: onlyMissing }));
    });
    this.setMode('markers');
  }

  async placeMarker(id: string, position: Vec3 | null): Promise<void> {
    const m = this.markers.find((x) => x.id === id);
    if (m) {
      this.state = { ...(this.state as RigState), markers: this.markers.map((x) => (x.id === id ? { ...x, position, source: 'User' } : x)) };
      this.emit();
    }
    await this.run('Marker', async () => {
      this.applyState(await this.deps.engine.call<RigState>('rig.marker', { id, position, mirror: this.mirror }));
    });
  }

  async skipMarker(id: string, skip: boolean): Promise<void> {
    const m = this.markers.find((x) => x.id === id);
    if (!m) return;
    const ids = new Set([id]);
    if (this.mirror && m.mirror) ids.add(m.mirror);
    this.state = { ...(this.state as RigState), markers: this.markers.map((x) => (ids.has(x.id) ? { ...x, skip, position: skip ? null : x.position } : x)) };
    this.emit();
    await this.run('Marker', async () => {
      this.applyState(await this.deps.engine.call<RigState>('rig.marker', { id, skip, mirror: this.mirror }));
    });
  }

  async snapMarker(id: string): Promise<void> {
    await this.run('Snap to centre', async () => {
      this.applyState(await this.deps.engine.call<RigState>('rig.snap', { id }));
    });
  }

  async symmetrize(from: 'left' | 'right'): Promise<void> {
    await this.run('Symmetrize', async () => { this.applyState(await this.deps.engine.call<RigState>('rig.symmetrize', { from })); });
  }

  async build(): Promise<void> {
    if (this.ownStage === 'none' || this.markers.some((m) => m.required && !m.skip && !m.position)) {
      this.deps.toast(t('Place every required marker first'), 'error');
      return;
    }
    const attempt = async (replace: boolean): Promise<boolean> => {
      try {
        await this.deps.engine.call('rig.build', replace ? { bind: 'provisional', replace_skin: true } : { bind: 'provisional' });
        return true;
      } catch (err) {
        if (err instanceof EngineError && err.code === 'has_skin' && !replace) {
          if (await confirmAction(t('Replace skin'), t('This mesh already has a skin. Building a new skeleton replaces it.'), t('Replace'), true)) return attempt(true);
          return false;
        }
        throw err;
      }
    };
    const ok = await this.run('Building skeleton', () => attempt(false));
    if (ok) this.setMode('skeleton');
  }

  async moveJoint(index: number, position: Vec3, mirror: boolean): Promise<void> {
    await this.run('Move joint', async () => { await this.deps.engine.call('rig.joint.move', { index, position, mirror }); });
  }

  async addJoint(parent: number, name: string, position: Vec3): Promise<void> {
    await this.run('Add joint', async () => { await this.deps.engine.call('rig.joint.add', { parent, name, position }); });
  }

  async removeJoint(index: number): Promise<void> {
    await this.run('Remove joint', async () => { await this.deps.engine.call('rig.joint.remove', { index }); });
  }

  async renameJoint(index: number, name: string): Promise<void> {
    await this.run('Rename joint', async () => { await this.deps.engine.call('rig.joint.rename', { index, name }); });
  }

  async reparentJoint(index: number, parent: number): Promise<void> {
    await this.run('Reparent joint', async () => { await this.deps.engine.call('rig.joint.reparent', { index, parent }); });
  }

  async mirrorJoints(from: 'left' | 'right'): Promise<void> {
    await this.run('Mirror joints', async () => { await this.deps.engine.call('rig.mirror', { from }); });
  }

  async rollJoints(): Promise<void> {
    await this.run('Roll', async () => { await this.deps.engine.call('rig.roll', { mode: this.roll }); });
  }
}
