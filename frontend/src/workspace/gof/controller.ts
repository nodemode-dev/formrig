import type { ShellDeps } from '../../shell/deps';
import { t, tn } from '../../ui/i18n';
import { toast } from '../../ui/toast';
import { openStream } from '../../engine/sse';
import { serviceUrl } from '../../engine/service';
import { applyReturn, dismissReturn, fetchGof, inspectReturn, sendTo } from './api';
import type { ReturnReport, Returned } from './returns';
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
  picked = '';
  takeShapes = false;
  returnBusy: '' | 'inspect' | 'apply' | 'dismiss' = '';
  returnError = '';
  returnDone = '';
  reveal: () => void = () => undefined;
  readonly reports = new Map<string, ReturnReport>();
  private readonly seenReturns = new Map<string, Returned>();
  private firstReturns = true;
  private readonly listeners = new Set<() => void>();
  private readonly known = new Set<string>();
  private first = true;
  private timer = 0;
  private flying = false;
  private again = false;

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
    openStream(serviceUrl('/api/events'), {
      open: () => undefined,
      error: () => undefined,
      message: (text) => {
        try { if ((JSON.parse(text) as { type?: string }).type === 'gof.return') void this.refresh(); } catch { return; }
      },
    });
  }

  returns(): Returned[] {
    return (this.state?.returns ?? []).filter((r) => r.status !== 'dismissed').sort((a, b) => b.sent - a.sent);
  }

  currentReturn(): Returned | null {
    const list = this.returns();
    return list.find((r) => r.manifest === this.picked) ?? list[0] ?? null;
  }

  pick(manifest: string): void {
    this.picked = manifest;
    this.returnError = '';
    this.returnDone = '';
    this.emit();
    this.inspectCurrent(false);
  }

  private noticeReturns(): void {
    const fresh = this.returns().filter((r) => {
      const before = this.seenReturns.get(r.manifest);
      return r.status === 'new' && (before?.status !== 'new' || before.sent !== r.sent);
    });
    for (const r of this.returns()) this.seenReturns.set(r.manifest, r);
    for (const r of fresh) {
      if (!this.reports.delete(r.manifest)) continue;
      this.returnDone = '';
      this.returnError = '';
    }
    if (!this.firstReturns) {
      for (const r of fresh) {
        this.picked = r.manifest;
        toast(`${t('Edits came back from')} ${r.app === 'unreal' ? 'Unreal' : r.app === 'unity' ? 'Unity' : r.app || t('another app')}`, 'info', { actions: [{ label: t('Review'), run: () => this.reveal() }] });
      }
    }
    this.firstReturns = false;
    this.inspectCurrent(false);
  }

  inspectCurrent(force: boolean): void {
    const cur = this.currentReturn();
    if (!cur || this.returnBusy) return;
    if (!force && (this.reports.has(cur.manifest) || cur.status === 'dismissed')) return;
    void this.inspect(cur);
  }

  private async inspect(cur: Returned): Promise<void> {
    this.returnBusy = 'inspect';
    this.returnError = '';
    this.emit();
    const end = this.deps.status.working('Reading the returned file');
    try {
      const report = await inspectReturn(cur.manifest);
      if (this.seenReturns.get(cur.manifest)?.sent === cur.sent) this.reports.set(cur.manifest, report);
    } catch (err) {
      this.returnError = message(err);
    } finally {
      end();
      this.returnBusy = '';
      this.emit();
    }
  }

  async applyCurrent(): Promise<void> {
    const cur = this.currentReturn();
    const rep = cur ? this.reports.get(cur.manifest) : undefined;
    if (!cur || !rep || this.returnBusy) return;
    this.returnBusy = 'apply';
    this.returnError = '';
    this.returnDone = '';
    this.emit();
    const end = this.deps.status.working('Applying the returned edits');
    try {
      const done = await applyReturn(cur.manifest, this.takeShapes && rep.shapesChanged.length > 0, rep.linedUp ? 'rows' : 'transfer');
      this.reports.set(cur.manifest, done.report);
      this.returnDone = done.applied > 0 ? tn(done.applied, '{n} row applied', '{n} rows applied') : t('Applied');
      this.deps.toast(this.returnDone);
      await this.refresh();
    } catch (err) {
      this.returnError = message(err);
      this.deps.toast(this.returnError, 'error');
    } finally {
      end();
      this.returnBusy = '';
      this.emit();
    }
  }

  async dismissCurrent(): Promise<void> {
    const cur = this.currentReturn();
    if (!cur || this.returnBusy) return;
    this.returnBusy = 'dismiss';
    this.emit();
    try {
      await dismissReturn(cur.manifest);
      this.reports.delete(cur.manifest);
      this.returnDone = '';
      this.returnError = '';
      if (this.picked === cur.manifest) this.picked = '';
      await this.refresh();
    } catch (err) {
      this.returnError = message(err);
    } finally {
      this.returnBusy = '';
      this.emit();
    }
  }

  setShapes(on: boolean): void {
    this.takeShapes = on;
    this.emit();
  }

  pending(): Received[] {
    return (this.state?.received ?? []).filter((r) => r.present && !r.imported);
  }

  async refresh(): Promise<void> {
    if (this.flying) { this.again = true; return; }
    this.flying = true;
    try {
      this.state = await fetchGof();
      this.failed = false;
      this.announce();
      this.noticeReturns();
    } catch { this.failed = true; } finally { this.flying = false; }
    this.emit();
    if (this.again) { this.again = false; void this.refresh(); }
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
