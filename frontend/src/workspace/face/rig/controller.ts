import type { ShellDeps } from '../../../shell/deps';
import { t } from '../../../ui/i18n';
import type { ClipStrip } from '../../pose/clipstrip';
import type { RigController } from '../../rig';
import { EYE_DEFAULTS, POSE_LABEL, RIG_DEFAULTS, readEyeOptions, readEyeOutcome, readEyeTarget, readRigOptions, readRigState, type EyeOptions, type EyeTarget, type RigOptions, type RigState } from './types';

const RIG_STORE = 'formrig.facerig.options';
const EYE_STORE = 'formrig.faceeyes.options';

const message = (err: unknown): string => (err instanceof Error ? err.message : String(err));

function stored<T>(key: string, read: (raw: unknown) => T, fallback: T): T {
  try { return read(JSON.parse(localStorage.getItem(key) ?? 'null')); } catch { return fallback; }
}

export class FaceRigController {
  rigOptions: RigOptions = stored(RIG_STORE, readRigOptions, { ...RIG_DEFAULTS });
  eyeOptions: EyeOptions = stored(EYE_STORE, readEyeOptions, { ...EYE_DEFAULTS });
  state: RigState | null = null;
  target: EyeTarget | null = null;
  commands: Set<string> | null = null;
  busy = '';
  status = '';
  failed = false;
  private readonly cbs: Array<() => void> = [];
  private ticket = 0;
  private hadMesh = false;
  private docName = '';

  constructor(private readonly deps: ShellDeps, private readonly rig: RigController, private readonly strip: ClipStrip, private readonly redraw: () => void) {
    void deps.engine.catalogue().then((c) => {
      this.commands = new Set(c.commands.map((x) => x.id));
      void this.refresh();
    }, () => undefined);
    rig.onChange(() => {
      const doc = rig.summary?.name ?? '';
      if (doc && doc !== this.docName) {
        if (this.docName) { this.status = ''; this.failed = false; this.setAll({ ...RIG_DEFAULTS }, { ...EYE_DEFAULTS }); }
        this.docName = doc;
      }
      if (rig.hasMesh === this.hadMesh) return;
      this.hadMesh = rig.hasMesh;
      void this.refresh();
    });
    deps.engine.onEngineChanged(() => { void this.refresh(); });
  }

  onChange(cb: () => void): void { this.cbs.push(cb); }

  emit(): void { for (const cb of this.cbs) cb(); }

  has(id: string): boolean { return this.commands !== null && this.commands.has(id); }

  get hasMesh(): boolean { return this.rig.hasMesh; }

  get ready(): boolean { return this.state?.ready === true; }

  get eyesReady(): boolean { return this.target?.ready === true; }

  setRig<K extends keyof RigOptions>(key: K, value: RigOptions[K]): void {
    if (this.rigOptions[key] === value) return;
    this.rigOptions = { ...this.rigOptions, [key]: value };
    try { localStorage.setItem(RIG_STORE, JSON.stringify(this.rigOptions)); } catch { return; }
    this.emit();
  }

  private setAll(rig: RigOptions, eyes: EyeOptions): void {
    this.rigOptions = rig;
    this.eyeOptions = eyes;
    this.emit();
    try { localStorage.setItem(RIG_STORE, JSON.stringify(rig)); localStorage.setItem(EYE_STORE, JSON.stringify(eyes)); } catch { return; }
  }

  setEyes<K extends keyof EyeOptions>(key: K, value: EyeOptions[K]): void {
    if (this.eyeOptions[key] === value) return;
    this.eyeOptions = { ...this.eyeOptions, [key]: value };
    try { localStorage.setItem(EYE_STORE, JSON.stringify(this.eyeOptions)); } catch { return; }
    this.emit();
  }

  async refresh(): Promise<void> {
    const mine = ++this.ticket;
    let state: RigState | null = null;
    let target: EyeTarget | null = null;
    if (this.rig.hasMesh) {
      if (this.has('face.rig.state')) { try { state = readRigState(await this.deps.engine.call('face.rig.state')); } catch { state = null; } }
      if (this.has('face.eyes.target')) { try { target = readEyeTarget(await this.deps.engine.call('face.eyes.target')); } catch { target = null; } }
    }
    if (mine !== this.ticket) return;
    this.state = state;
    this.target = target;
    this.emit();
  }

  private async guard(label: string, run: () => Promise<void>): Promise<void> {
    if (this.busy) return;
    this.busy = label;
    this.status = t(label);
    this.failed = false;
    this.emit();
    const end = this.deps.status.working(label);
    try { await run(); } catch (err) {
      this.status = message(err);
      this.failed = true;
      this.deps.toast(message(err), 'error');
    } finally {
      end();
      this.busy = '';
      this.emit();
    }
  }

  async apply(): Promise<void> {
    if (!this.ready || !this.has('face.rig.set')) return;
    const o = this.rigOptions;
    await this.guard('Face controls', async () => {
      await this.deps.engine.call('face.rig.set', { pose: o.pose, amount: o.amount, mirror: o.mirror, replace: o.replace });
      this.status = `${t('Face controls')}: ${t(POSE_LABEL[o.pose] ?? o.pose)}`;
      this.redraw();
    });
  }

  async reset(): Promise<void> {
    if (!this.ready || !this.has('face.rig.set')) return;
    await this.guard('Face controls', async () => {
      await this.deps.engine.call('face.rig.set', { reset: true });
      this.status = `${t('Face controls')}: ${t('Reset')}`;
      this.redraw();
    });
  }

  async generate(): Promise<void> {
    if (!this.eyesReady || !this.has('face.eyes.motion')) return;
    const o = this.eyeOptions;
    const scale = o.blinkGap / EYE_DEFAULTS.blinkGap;
    const args: Record<string, unknown> = { seed: o.seed, seconds: o.seconds, settings: { blink_gap: 1.8 * scale, blink_mean: 2.4 * scale, blink_max: 7.5 * scale, look_away_chance: o.lookAway } };
    if (o.name.trim()) args.name = o.name.trim();
    await this.guard('Eye motion', async () => {
      const out = readEyeOutcome(await this.deps.engine.call('face.eyes.motion', args));
      if (out.name) { this.strip.player.request(out.name); this.redraw(); }
      const lines = [`${t('Eye motion')}: ${out.name}`, ...out.warnings];
      this.status = lines.join('\n');
      this.deps.toast(lines[0] ?? '');
    });
  }
}
