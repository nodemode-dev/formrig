import type { ShellDeps } from '../../../shell/deps';
import { t } from '../../../ui/i18n';
import type { RigController } from '../../rig';
import { GAME_DEFAULTS, readOptions, readReport, type GameOptions, type GameReport } from './types';

const STORE = 'formrig.gameexport.options';

const message = (err: unknown): string => (err instanceof Error ? err.message : String(err));

function stored(): GameOptions {
  try { return readOptions(JSON.parse(localStorage.getItem(STORE) ?? 'null')); } catch { return { ...GAME_DEFAULTS }; }
}

export class GameExportController {
  options: GameOptions = stored();
  report: GameReport | null = null;
  commands: Set<string> | null = null;
  clipCount = 0;
  busy = '';
  status = '';
  failed = false;
  private readonly cbs: Array<() => void> = [];
  private ticket = 0;
  private hadMesh = false;
  private docName = '';

  constructor(private readonly deps: ShellDeps, private readonly rig: RigController) {
    void deps.engine.catalogue().then((c) => {
      this.commands = new Set(c.commands.map((x) => x.id));
      void this.refresh();
    }, () => undefined);
    rig.onChange(() => {
      const doc = rig.summary?.name ?? '';
      if (rig.hasMesh === this.hadMesh && doc === this.docName) return;
      this.hadMesh = rig.hasMesh;
      this.docName = doc;
      this.report = null;
      this.status = '';
      void this.refresh();
    });
    deps.engine.onEngineChanged(() => { void this.refresh(); });
  }

  onChange(cb: () => void): void { this.cbs.push(cb); }

  emit(): void { for (const cb of this.cbs) cb(); }

  has(id: string): boolean { return this.commands !== null && this.commands.has(id); }

  get hasMesh(): boolean { return this.rig.hasMesh; }

  get ready(): boolean { return this.rig.hasMesh && this.has('export.game.run') && this.has('export.game.plan'); }

  set<K extends keyof GameOptions>(key: K, value: GameOptions[K]): void {
    if (this.options[key] === value) return;
    this.options = { ...this.options, [key]: value };
    this.report = null;
    try { localStorage.setItem(STORE, JSON.stringify(this.options)); } catch { return; }
    this.emit();
  }

  private args(): Record<string, unknown> {
    const o = this.options;
    const out: Record<string, unknown> = { fps: o.fps, morphs: o.morphs, keep_pose: o.keepPose, textures: o.textures };
    if (o.clips === 'all') out.clips = 'all';
    return out;
  }

  async refresh(): Promise<void> {
    const mine = ++this.ticket;
    let count = 0;
    if (this.rig.hasMesh) {
      try {
        const list = await this.deps.engine.call<{ clips?: unknown[] }>('anim.list');
        count = Array.isArray(list.clips) ? list.clips.length : 0;
      } catch { count = 0; }
    }
    if (mine !== this.ticket) return;
    this.clipCount = count;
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

  async check(): Promise<void> {
    if (!this.ready) return;
    await this.guard('Check', async () => {
      this.report = readReport(await this.deps.engine.call('export.game.plan', this.args()));
      this.status = '';
    });
  }

  async run(): Promise<void> {
    if (!this.ready) return;
    await this.guard('Export', async () => {
      const done = await this.deps.commands.call('file.export_game', { options: this.args() });
      if (!done.ran || !done.result) { this.status = ''; return; }
      const report = readReport(done.result);
      this.report = report;
      this.status = report.written && report.path ? `${t('Exported')}: ${report.path}` : '';
    });
  }
}
