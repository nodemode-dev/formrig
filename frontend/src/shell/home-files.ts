import type { RecentItem } from '../engine/service';
import { el, patchList, q, setClass, setHidden, setText, setTitle } from '../ui/dom';
import { icon } from '../ui/icons';
import { t } from '../ui/i18n';

export type Tab = 'recent' | 'projects' | 'outputs';
type Sort = 'opened' | 'name' | 'kind';
type View = 'grid' | 'list';

export interface HomeFilesDeps {
  items: (tab: Tab) => RecentItem[];
  openPath: (path: string) => void;
  removeRecent: (path: string) => void;
  ready?: () => boolean;
}

interface Row { key: string; name: string; kind: string; when: number; where: string }

const PREFS = 'formrig.home';

function readPrefs(): { tab: Tab; sort: Sort; view: View } {
  const out = { tab: 'recent' as Tab, sort: 'opened' as Sort, view: 'grid' as View };
  try {
    const v = JSON.parse(localStorage.getItem(PREFS) ?? '{}') as Partial<typeof out>;
    if (v.tab === 'recent' || v.tab === 'projects' || v.tab === 'outputs') out.tab = v.tab;
    if (v.sort === 'opened' || v.sort === 'name' || v.sort === 'kind') out.sort = v.sort;
    if (v.view === 'grid' || v.view === 'list') out.view = v.view;
  } catch { /* defaults */ }
  return out;
}

function whenText(time: number): string {
  if (!time) return '';
  const ms = time < 1e12 ? time * 1000 : time, s = (Date.now() - ms) / 1000;
  if (s < 60) return t('Just now');
  if (s < 3600) return `${Math.round(s / 60)} ${t('min ago')}`;
  if (s < 86400) return `${Math.round(s / 3600)} ${t('h ago')}`;
  if (s < 86400 * 7) return `${Math.round(s / 86400)} ${t('d ago')}`;
  return new Date(ms).toLocaleDateString(undefined, { dateStyle: 'medium' });
}

const kindOf = (name: string): string => (/\.([A-Za-z0-9]+)$/.exec(name)?.[1] ?? 'frig').toUpperCase();

export class HomeFiles {
  readonly root = el(`<div class="cv-hf">
    <div class="cv-hf-bar">
      <div class="cv-hf-tabs" role="tablist" aria-label="Files">
        <button class="cv-hf-tab" type="button" role="tab" data-tab="recent">Recent</button>
        <button class="cv-hf-tab" type="button" role="tab" data-tab="projects">Projects</button>
        <button class="cv-hf-tab" type="button" role="tab" data-tab="outputs">Outputs</button>
      </div>
      <label class="cv-hf-filter">${icon('search', 14)}<input class="cv-hf-input" type="search" placeholder="Filter files" aria-label="Filter files" spellcheck="false"></label>
      <label class="cv-hf-sortbox"><span>Sort</span><select class="cv-hf-sort" aria-label="Sort by"><option value="opened">Most recent</option><option value="name">Name</option><option value="kind">Kind</option></select></label>
      <div class="cv-hf-views" role="group" aria-label="View">
        <button class="cv-hf-view" type="button" data-view="grid" title="Thumbnails" aria-label="Thumbnails">${icon('viewGrid', 16)}</button>
        <button class="cv-hf-view" type="button" data-view="list" title="List" aria-label="List">${icon('viewList', 16)}</button>
      </div>
    </div>
    <div class="cv-hf-head" aria-hidden="true"><span></span><span>Name</span><span>Kind</span><span>Modified</span><span></span></div>
    <div class="cv-hf-items" role="list"></div>
    <div class="cv-hf-items cv-hf-skeleton" aria-hidden="true" hidden><div class="cv-hf-item is-skeleton"><span class="cv-hf-open"><span class="cv-hf-thumb"></span><span class="cv-hf-name">&nbsp;</span><span class="cv-hf-kind">&nbsp;</span><span class="cv-hf-when">&nbsp;</span></span></div></div>
    <div class="cv-hf-items cv-hf-none" hidden><div class="cv-hf-item is-empty"><span class="cv-hf-open"><span class="cv-hf-thumb"><span class="cv-hf-glyph">${icon('fileModel', 24)}</span></span><span class="cv-hf-name cv-hf-empty"></span><span class="cv-hf-kind cv-hf-empty-hint"></span><span class="cv-hf-when">&nbsp;</span></span></div></div>
  </div>`);
  private readonly items = q(this.root, '.cv-hf-items');
  private readonly empty = q(this.root, '.cv-hf-empty');
  private readonly none = q(this.root, '.cv-hf-none');
  private readonly skeleton = q(this.root, '.cv-hf-skeleton');
  private readonly filter = q<HTMLInputElement>(this.root, '.cv-hf-input');
  private readonly sort = q<HTMLSelectElement>(this.root, '.cv-hf-sort');
  private prefs = readPrefs();
  private all: Row[] = [];

  constructor(private readonly d: HomeFilesDeps, private readonly opts: { fixed?: Tab; limit?: number; compact?: boolean; onCount?: (n: number) => void } = {}) {
    if (opts.fixed) this.prefs.tab = opts.fixed;
    if (opts.compact) this.prefs.view = 'grid';
    setClass(this.root, 'is-fixed', !!opts.fixed);
    setClass(this.root, 'is-compact', !!opts.compact);
    for (const b of Array.from(this.root.querySelectorAll<HTMLButtonElement>('.cv-hf-tab'))) b.addEventListener('click', () => { this.prefs.tab = b.dataset.tab as Tab; this.save(); this.refresh(); });
    for (const b of Array.from(this.root.querySelectorAll<HTMLButtonElement>('.cv-hf-view'))) b.addEventListener('click', () => { this.prefs.view = b.dataset.view as View; this.save(); this.chrome(); });
    this.sort.value = this.prefs.sort;
    this.sort.addEventListener('change', () => { this.prefs.sort = this.sort.value as Sort; this.save(); this.render(); });
    this.filter.addEventListener('input', () => this.render());
    this.items.addEventListener('click', (e) => {
      const target = e.target as HTMLElement, row = target.closest<HTMLElement>('.cv-hf-item'), path = row?.dataset.key;
      if (!path) return;
      if (target.closest('.cv-hf-remove')) { this.d.removeRecent(path); return; }
      if (target.closest('.cv-hf-open')) this.d.openPath(path);
    });
    this.items.addEventListener('keydown', (e) => {
      if ((e.key !== 'Delete' && e.key !== 'Backspace') || this.prefs.tab !== 'recent') return;
      const row = (e.target as HTMLElement).closest<HTMLElement>('.cv-hf-item'), path = row?.dataset.key;
      if (!row || !path) return;
      e.preventDefault();
      const next = (row.nextElementSibling ?? row.previousElementSibling) as HTMLElement | null;
      this.d.removeRecent(path);
      const focus = next?.isConnected ? next.querySelector<HTMLElement>('.cv-hf-open') : null;
      (focus ?? this.root.closest<HTMLElement>('.cv-home-main'))?.focus();
    });
    this.chrome();
  }

  private save(): void {
    try {
      const keep = readPrefs();
      localStorage.setItem(PREFS, JSON.stringify({ ...keep, sort: this.prefs.sort, view: this.opts.compact ? keep.view : this.prefs.view, tab: this.opts.fixed ? keep.tab : this.prefs.tab }));
    } catch { return; }
  }

  private chrome(): void {
    for (const b of Array.from(this.root.querySelectorAll<HTMLElement>('.cv-hf-tab'))) {
      const on = b.dataset.tab === this.prefs.tab;
      setClass(b, 'is-active', on);
      if (b.getAttribute('aria-selected') !== String(on)) b.setAttribute('aria-selected', String(on));
    }
    for (const b of Array.from(this.root.querySelectorAll<HTMLElement>('.cv-hf-view'))) {
      const on = b.dataset.view === this.prefs.view;
      setClass(b, 'is-active', on);
      if (b.getAttribute('aria-pressed') !== String(on)) b.setAttribute('aria-pressed', String(on));
    }
    setClass(this.root, 'is-list', this.prefs.view === 'list');
  }

  refresh(): void {
    this.chrome();
    this.all = this.d.items(this.prefs.tab).map((i) => ({ key: i.path, name: i.name.replace(/\.[^.]+$/, ''), kind: kindOf(i.path), when: i.time, where: i.path }));
    this.opts.onCount?.(this.all.length);
    this.render();
  }

  private render(): void {
    const f = this.filter.value.trim().toLowerCase(), sort = this.prefs.sort;
    const shown = this.all.filter((i) => !f || i.name.toLowerCase().includes(f) || i.kind.toLowerCase() === f);
    if (sort === 'name') shown.sort((a, b) => a.name.localeCompare(b.name, undefined, { numeric: true }));
    else if (sort === 'kind') shown.sort((a, b) => a.kind.localeCompare(b.kind) || a.name.localeCompare(b.name));
    else shown.sort((a, b) => b.when - a.when);
    if (this.opts.limit) shown.splice(this.opts.limit);
    patchList(this.items, shown, { key: (i) => i.key, create: (i) => this.row(i), update: (n, i) => this.fillRow(n, i) });
    const tab = this.prefs.tab, blank = this.all.length === 0;
    const none = !blank ? 'No files match the filter.' : tab === 'recent' ? 'No recent files yet' : tab === 'projects' ? 'No projects yet' : 'No exports yet';
    const hint = !blank ? '' : tab === 'recent' ? 'Characters and projects you open or save appear here.' : tab === 'projects' ? 'No projects yet. Save a rig to add it.' : 'Exports appear here once you export a character.';
    setText(this.empty, t(none));
    setText(q(this.none, '.cv-hf-empty-hint'), hint ? t(hint) : ' ');
    const waiting = blank && !!this.d.ready && !this.d.ready();
    setHidden(this.skeleton, !waiting);
    setHidden(this.none, waiting || shown.length > 0);
    setHidden(this.items, shown.length === 0);
  }

  private row(i: Row): HTMLElement {
    const n = el(`<div class="cv-hf-item" role="listitem">
      <button class="cv-hf-open" type="button"><span class="cv-hf-thumb"><span class="cv-hf-glyph">${icon('fileModel', 24)}</span></span><span class="cv-hf-name" translate="no"></span><span class="cv-hf-kind"></span><span class="cv-hf-when"></span></button>
      <button class="cv-hf-remove" type="button" title="Remove from Recent" aria-label="Remove from Recent">${icon('close', 12)}</button>
    </div>`);
    this.fillRow(n, i);
    return n;
  }

  private fillRow(n: HTMLElement, i: Row): void {
    setText(q(n, '.cv-hf-name'), i.name);
    setText(q(n, '.cv-hf-kind'), i.kind);
    setText(q(n, '.cv-hf-when'), whenText(i.when));
    setTitle(q(n, '.cv-hf-open'), i.where);
    setHidden(q(n, '.cv-hf-remove'), this.prefs.tab !== 'recent');
  }
}
