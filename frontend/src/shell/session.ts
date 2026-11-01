import { recent as fetchRecent, type RecentItem } from '../engine/service';

const RECENT_KEY = 'formrig.recent';
const OUTPUTS_KEY = 'formrig.outputs';

export const baseName = (p: string): string => p.split(/[\\/]/).pop() ?? p;

function readList(key: string): RecentItem[] {
  try {
    const v: unknown = JSON.parse(localStorage.getItem(key) ?? '[]');
    if (!Array.isArray(v)) return [];
    return v.filter((x): x is RecentItem => !!x && typeof x === 'object' && typeof (x as RecentItem).path === 'string')
      .map((x) => ({ path: x.path, name: typeof x.name === 'string' ? x.name : baseName(x.path), kind: x.kind === 'project' ? 'project' : 'model', time: typeof x.time === 'number' ? x.time : 0 }));
  } catch { return []; }
}

function writeList(key: string, list: RecentItem[]): void {
  try { localStorage.setItem(key, JSON.stringify(list)); } catch { return; }
}

export class Session {
  path: string | null = null;
  docName = '';
  dirty = false;
  active = false;
  private readonly listeners = new Set<() => void>();
  private remote: RecentItem[] | null = null;

  name(): string {
    return this.docName || (this.path ? baseName(this.path) : 'Untitled');
  }

  title(): string {
    return this.active ? `${this.dirty ? '• ' : ''}${this.name()} - FormRig` : 'FormRig';
  }

  set(path: string | null, dirty: boolean, name = ''): void {
    this.path = path;
    this.docName = name;
    this.dirty = dirty;
    this.active = true;
    this.emit();
  }

  touch(): void {
    if (this.dirty || !this.active) return;
    this.dirty = true;
    this.emit();
  }

  onChange(fn: () => void): void { this.listeners.add(fn); }

  private emit(): void { for (const fn of this.listeners) fn(); }

  async pull(): Promise<void> {
    const list = await fetchRecent();
    const key = (l: RecentItem[]): string => l.map((i) => `${i.path}|${i.time}`).join('\n');
    if (this.remote && key(this.remote) === key(list)) return;
    if (!list.length && !this.remote) return;
    this.remote = list;
    this.emit();
  }

  items(): RecentItem[] {
    return this.remote && this.remote.length ? this.remote : readList(RECENT_KEY);
  }

  recent(): string[] { return this.items().map((i) => i.path); }

  remember(path: string, kind: RecentItem['kind'], limit: number): void {
    const item: RecentItem = { path, name: baseName(path), kind, time: Math.floor(Date.now() / 1000) };
    writeList(RECENT_KEY, [item, ...readList(RECENT_KEY).filter((i) => i.path !== path)].slice(0, Math.max(1, limit)));
    this.emit();
  }

  forget(path?: string): void {
    const next = path ? this.items().filter((i) => i.path !== path) : [];
    if (this.remote) this.remote = next;
    writeList(RECENT_KEY, next);
    this.emit();
  }

  outputs(): RecentItem[] { return readList(OUTPUTS_KEY); }

  addOutput(path: string): void {
    const item: RecentItem = { path, name: baseName(path), kind: 'model', time: Math.floor(Date.now() / 1000) };
    writeList(OUTPUTS_KEY, [item, ...readList(OUTPUTS_KEY).filter((i) => i.path !== path)].slice(0, 100));
    this.emit();
  }
}
