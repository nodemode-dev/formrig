import type { ShellDeps } from '../../shell/deps';
import { t } from '../../ui/i18n';
import { toast } from '../../ui/toast';
import { fetchGof, sendTo } from './api';
import { TARGETS, type GofState, type Received } from './types';

const POLL_MS = 4000;
const message = (err: unknown): string => (err instanceof Error ? err.message : String(err));

export class GofController {
  state: GofState | null = null;
  hasMesh = false;
  rigged = false;
  busy = '';
  note = '';
  failed = false;
  private readonly listeners = new Set<() => void>();
  private readonly known = new Set<string>();
  private first = true;
  private timer = 0;
  private flying = false;

  constructor(private readonly deps: ShellDeps) {}

  onChange(cb: () => void): void { this.listeners.add(cb); }

  private emit(): void { for (const cb of this.listeners) cb(); }

  setMesh(has: boolean, rigged: boolean): void {
    if (has === this.hasMesh && rigged === this.rigged) return;
    this.hasMesh = has;
    this.rigged = rigged;
    this.emit();
  }

  start(): void {
    if (this.timer) return;
    void this.refresh();
    this.timer = window.setInterval(() => { if (!document.hidden) void this.refresh(); }, POLL_MS);
    document.addEventListener('visibilitychange', () => { if (!document.hidden) void this.refresh(); });
  }

  pending(): Received[] {
    return (this.state?.received ?? []).filter((r) => r.present && !r.imported);
  }

  async refresh(): Promise<void> {
    if (this.flying) return;
    this.flying = true;
    try {
      this.state = await fetchGof();
      this.failed = false;
      this.announce();
    } catch { this.failed = true; } finally { this.flying = false; }
    this.emit();
  }

  private announce(): void {
    const fresh: Received[] = [];
    for (const r of this.pending()) {
      const key = `${r.file}|${r.sent}`;
      if (!this.known.has(key)) { this.known.add(key); fresh.push(r); }
    }
    if (this.first) { this.first = false; return; }
    for (const r of fresh) {
      toast(`${t('Received')}: ${r.name}`, 'info', { actions: [{ label: t('Import'), run: () => this.take(r.file) }] });
    }
  }

  take(file: string): void {
    void this.deps.commands.call('file.import_received', { file }).then(() => this.refresh());
  }

  async send(id: string): Promise<void> {
    const target = TARGETS.find((x) => x.id === id);
    if (!target || !this.hasMesh || this.busy) return;
    this.busy = id;
    this.note = '';
    this.emit();
    const end = this.deps.status.working('Sending');
    try {
      const sent = await sendTo(id);
      this.note = `${t('Sent')}: ${sent.path}`;
      this.deps.toast(`${t('Sent to')} ${target.label}: ${sent.path}`);
      this.deps.status.setHint(`${t('Sent to')} ${target.label} · ${sent.path}`);
    } catch (err) {
      this.note = message(err);
      this.deps.toast(message(err), 'error');
    } finally {
      end();
      this.busy = '';
      this.emit();
    }
  }
}
