import type { RecentItem } from '../engine/service';
import { el, q, setClass, setHidden, setText } from '../ui/dom';
import { icon } from '../ui/icons';
import { brandMark } from '../ui/brand';
import { t } from '../ui/i18n';
import { loadPrefs } from '../ui/prefs';
import { toast } from '../ui/toast';
import { VERSION } from '../version';
import { HomeFiles, type Tab } from './home-files';

export interface HomeDeps {
  autoShow: () => boolean;
  afterClose: () => boolean;
  items: (tab: Tab) => RecentItem[];
  openPath: (path: string) => void;
  removeRecent: (path: string) => void;
  hasProject: () => boolean;
  can: (command: string) => boolean;
  run: (command: string) => void;
  template: (name: string) => void;
  projectName: () => string;
  ready: () => boolean;
  agents: () => void;
  drop: (files: File[]) => void;
  onVisible?: (open: boolean) => void;
}

const NAV_W = 'formrig.homeNav';
const NAV_HIDDEN = 'formrig.homeNavHidden';

type Page = 'start' | 'recent' | 'projects' | 'outputs';

const SVG = (body: string): string => `<svg viewBox="0 0 48 48" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${body}</svg>`;

const TEMPLATES: Array<{ name: string; art: string }> = [
  { name: 'Humanoid', art: SVG('<circle cx="24" cy="8" r="4"/><path d="M24 12v14M24 16l-10 8M24 16l10 8M24 26l-7 16M24 26l7 16"/>') },
  { name: 'Humanoid with face', art: SVG('<circle cx="24" cy="10" r="6"/><circle cx="22" cy="9" r=".8" fill="currentColor"/><circle cx="26" cy="9" r=".8" fill="currentColor"/><path d="M22 12.5c1.2.8 2.8.8 4 0M24 16v10M24 19l-9 7M24 19l9 7M24 26l-6 16M24 26l6 16"/>') },
  { name: 'Quadruped', art: SVG('<path d="M12 20h20c3 0 5 2 5 5H12z"/><path d="M14 25v14M20 25v14M30 25v14M35 25v14M12 21l-5-5h-4M37 22l5-6"/><circle cx="6" cy="14" r="3"/>') },
  { name: 'Bird', art: SVG('<ellipse cx="22" cy="24" rx="11" ry="8"/><circle cx="34" cy="16" r="4"/><path d="M38 16l5 2-5 1M11 22L4 18M13 28l-7 4M20 32l-2 10M25 32l2 10M18 42h-3M27 42h3M20 20c3 2 8 2 11 0"/>') },
  { name: 'Multi-leg', art: SVG('<ellipse cx="24" cy="24" rx="7" ry="5"/><path d="M18 22l-8-8-5 2M18 25l-10 2-3 8M19 28l-5 8v6M21 29l-2 12M30 22l8-8 5 2M30 25l10 2 3 8M29 28l5 8v6M27 29l2 12"/>') },
  { name: 'Tentacle', art: SVG('<path d="M12 22c0-9 5-15 12-15s12 6 12 15z"/><path d="M14 22c0 8-5 9-5 15s5 6 5 6M20 22c0 8-3 10-3 16s3 5 3 5M28 22c0 8 3 10 3 16s-3 5-3 5M34 22c0 8 5 9 5 15s-5 6-5 6"/>') },
  { name: 'Prop', art: SVG('<path d="M24 8l14 7v16l-14 7-14-7V15z"/><path d="M24 22l14-7M24 22L10 15M24 22v16"/>') },
  { name: 'Mechanical', art: SVG('<circle cx="24" cy="24" r="6"/><path d="M24 7v6M24 35v6M7 24h6M35 24h6M12 12l4.500 4.500M31.500 31.500L36 36M12 36l4.500-4.500M31.500 16.500L36 12"/><circle cx="24" cy="24" r="12"/>') },
];

const FORMATS = ['GLB', 'GLTF', 'FBX', 'OBJ', 'VRM', 'PLY', 'STL', 'FRIG'];

export class HomeScreen {
  readonly root = el('<section class="cv-home" aria-label="Home" hidden></section>');
  private readonly pages = new Map<Page, HomeFiles>();
  private page: Page = 'start';
  private forced = false;
  private hadProject = false;
  private lastHas = false;
  private readonly openGroup: HTMLElement;
  private wasShown = false;

  constructor(host: HTMLElement, private readonly d: HomeDeps) {
    const mod = /Mac|iPhone|iPad/.test(navigator.platform) ? '⌘' : 'Ctrl';
    const navItem = (v: Page, ic: string, label: string): string => `<button class="cv-home-nav-item" type="button" data-v="${v}">${icon(ic, 16)}<span>${label}</span>${v === 'start' ? '' : '<span class="cv-home-count">0</span>'}</button>`;
    const cmdItem = (cmd: string, ic: string, label: string): string => `<button class="cv-home-nav-item" type="button" data-cmd="${cmd}">${icon(ic, 16)}<span>${label}</span></button>`;
    const key = (k: string): string => `<kbd class="cv-key">${mod}</kbd><kbd class="cv-key">${k}</kbd>`;
    const formats = FORMATS.map((f) => `<span class="cv-home-format">${f}</span>`).join('');
    const tiles = TEMPLATES.map((tpl, i) => `<button class="cv-home-size" type="button" data-tpl="${i}"><span class="cv-home-size-box">${tpl.art}</span><span class="cv-home-size-body"><span class="cv-home-size-name">${tpl.name}</span><span class="cv-home-size-meta">Empty rig</span></span></button>`).join('');
    this.root.innerHTML = `<nav class="cv-home-nav" aria-label="Home">
      <div class="cv-home-brand">${brandMark(26)}<span class="cv-home-brand-text" translate="no" data-no-i18n><b>FormRig</b><span>by nodemode.ai</span></span></div>
      ${navItem('start', 'image', 'Start')}${navItem('recent', 'history', 'Recent')}${navItem('projects', 'folder', 'Projects')}${navItem('outputs', 'download', 'Outputs')}
      <div class="cv-home-open" hidden><div class="cv-home-nav-sep"></div><div class="cv-home-nav-title">Open rig</div><button class="cv-home-nav-item" type="button" data-back title="Back to Workspace">${icon('skeleton', 16)}<span class="cv-home-open-name" translate="no" data-no-i18n></span></button></div>
      <div class="cv-home-nav-sep"></div>
      <div class="cv-home-nav-title">Create</div>
      ${cmdItem('file.new', 'newFile', 'New rig')}${cmdItem('file.import', 'import', 'Import character')}${cmdItem('file.open', 'folderOpen', 'Open project')}
      <div class="cv-home-nav-sep"></div>
      <div class="cv-home-nav-title">Agents</div>
      <button class="cv-home-nav-item cv-home-nav-agents" type="button" data-a="agents">${icon('agent', 16)}<span translate="no">Claude Code, Codex, Cursor, Antigravity, Grok Build</span></button>
      <div class="cv-home-nav-foot">
        <button class="cv-home-nav-item" type="button" data-a="local" title="Your rigs stay on this computer">${icon('cloudOff', 16)}<span>Local only</span></button>
        <div class="cv-home-version"><span>Version</span> <span translate="no">${VERSION}</span></div>
        ${cmdItem('app.about', 'info', 'About')}
        <button class="cv-home-nav-item" type="button" data-cmd="app.settings" data-prefs-open aria-haspopup="dialog" aria-expanded="false">${icon('settings', 16)}<span>Preferences</span></button>
      </div>
    </nav>
    <div class="cv-home-resizer" role="separator" aria-orientation="vertical" aria-label="Resize the side panel" tabindex="0" aria-valuemin="180" aria-valuemax="420" aria-valuenow="232"></div>
    <button class="cv-home-nav-hide" type="button" title="Hide the side panel" aria-label="Hide the side panel">${icon('chevronLeft', 14)}</button>
    <button class="cv-home-nav-show" type="button" title="Show the side panel" aria-label="Show the side panel">${icon('chevronRight', 14)}</button>
    <div class="cv-home-main" tabindex="-1">
      <div class="cv-home-narrow">${navItem('start', 'image', 'Start')}${navItem('recent', 'history', 'Recent')}${navItem('projects', 'folder', 'Projects')}${navItem('outputs', 'download', 'Outputs')}</div>
      <div class="cv-home-page" data-page="start">
        <div class="cv-home-head"><div><h1 class="cv-home-title"></h1><p class="cv-home-sub">Open a character or a project, or start a new rig.</p></div><div class="cv-home-head-actions"><button class="cv-btn" type="button" data-cmd="file.open" aria-keyshortcuts="${mod === 'Ctrl' ? 'Control' : 'Meta'}+O">${icon('folderOpen', 14)}Open project</button><button class="cv-btn" type="button" data-cmd="file.new" aria-keyshortcuts="${mod === 'Ctrl' ? 'Control' : 'Meta'}+N">${icon('newFile', 14)}New rig</button></div></div>
        <div class="cv-home-hero">
          <span class="cv-home-hero-icon">${icon('skeleton', 26)}</span>
          <div class="cv-home-hero-text"><div class="cv-home-hero-title">Start from a character</div>
            <div class="cv-home-hero-sub">Drop a character or a mesh anywhere in the window to open it. Projects open with the skeleton, skin and controls still editable.</div>
            <div class="cv-home-formats">${formats}</div></div>
          <div class="cv-home-hero-actions">
            <button class="cv-home-action is-primary" type="button" data-cmd="file.import">${icon('import', 16)}<span class="cv-home-label">Import character...</span>${key('I')}</button>
            <button class="cv-home-action is-ghost" type="button" data-a="agents">${icon('agent', 16)}<span class="cv-home-label">Use your agent</span></button>
          </div>
        </div>
        <section class="cv-home-section"><div class="cv-home-section-head"><h2 class="cv-home-section-title">Received</h2></div><div class="cv-home-slot" data-slot="received"></div></section>
        <section class="cv-home-section"><div class="cv-home-section-head"><h2 class="cv-home-section-title">Recent</h2><button class="cv-btn cv-btn-ghost" type="button" data-v="recent">See all</button></div><div class="cv-home-slot" data-slot="start"></div></section>
        <section class="cv-home-section"><div class="cv-home-section-head"><h2 class="cv-home-section-title">New rig</h2><span class="cv-home-section-meta">Each starts a rig on the character you have open</span></div><div class="cv-home-sizes">${tiles}</div></section>
      </div>
      <div class="cv-home-page" data-page="recent" hidden><div class="cv-home-head"><div><h1 class="cv-home-title">Recent</h1><p class="cv-home-sub">Characters and projects you opened or saved, newest first.</p></div></div><div class="cv-home-slot" data-slot="recent"></div></div>
      <div class="cv-home-page" data-page="projects" hidden><div class="cv-home-head"><div><h1 class="cv-home-title">Projects</h1><p class="cv-home-sub">Rigs you saved as FormRig projects.</p></div></div><div class="cv-home-slot" data-slot="projects"></div></div>
      <div class="cv-home-page" data-page="outputs" hidden><div class="cv-home-head"><div><h1 class="cv-home-title">Outputs</h1><p class="cv-home-sub">Characters you exported, newest first.</p></div></div><div class="cv-home-slot" data-slot="outputs"></div></div>
    </div>`;
    this.openGroup = q(this.root, '.cv-home-open');
    const deps = { items: d.items, openPath: d.openPath, removeRecent: d.removeRecent, ready: d.ready };
    const count = (v: Page) => (n: number): void => { for (const c of Array.from(this.root.querySelectorAll(`[data-v="${v}"] .cv-home-count`))) setText(c, String(n)); };
    const mount = (slot: Page, files: HomeFiles): void => { q(this.root, `[data-slot="${slot}"]`).appendChild(files.root); this.pages.set(slot, files); };
    mount('start', new HomeFiles(deps, { fixed: 'recent', limit: 8, compact: true, onCount: count('recent') }));
    mount('recent', new HomeFiles(deps, { fixed: 'recent', onCount: count('recent') }));
    mount('projects', new HomeFiles(deps, { fixed: 'projects', onCount: count('projects') }));
    mount('outputs', new HomeFiles(deps, { fixed: 'outputs', onCount: count('outputs') }));
    this.root.addEventListener('click', (e) => {
      const target = e.target as HTMLElement;
      if (target.closest('[data-back]')) { this.forced = false; this.sync(); return; }
      const v = target.closest<HTMLElement>('[data-v]')?.dataset.v as Page | undefined;
      if (v) { this.show(v); return; }
      const cmd = target.closest<HTMLElement>('[data-cmd]')?.dataset.cmd;
      if (cmd) { this.d.run(cmd); return; }
      const a = target.closest<HTMLElement>('[data-a]')?.dataset.a;
      if (a === 'agents') { this.d.agents(); return; }
      if (a === 'local') { toast(t('Your characters, projects and exports stay in your FormRig folder on this computer.')); return; }
      const tpl = target.closest<HTMLElement>('[data-tpl]')?.dataset.tpl;
      if (tpl !== undefined) this.d.template(TEMPLATES[Number(tpl)].name);
    });
    const hero = q(this.root, '.cv-home-hero');
    const files = (e: DragEvent): boolean => !!e.dataTransfer && Array.from(e.dataTransfer.types).includes('Files');
    this.root.addEventListener('dragover', (e) => { if (!files(e)) return; e.preventDefault(); if (e.dataTransfer) e.dataTransfer.dropEffect = 'copy'; });
    this.root.addEventListener('drop', (e) => {
      if (!files(e)) return;
      e.preventDefault();
      setClass(hero, 'is-drag-over', false);
      const list = Array.from(e.dataTransfer?.files ?? []);
      if (list.length) this.d.drop(list);
    });
    hero.addEventListener('dragover', (e) => { if (files(e)) setClass(hero, 'is-drag-over', true); });
    hero.addEventListener('dragleave', (e) => { if (!hero.contains(e.relatedTarget as Node | null)) setClass(hero, 'is-drag-over', false); });
    host.appendChild(this.root);
    document.addEventListener('keydown', (e) => { if (e.key === 'Escape' && !e.defaultPrevented && this.forced && this.d.hasProject() && !this.root.hidden) { this.forced = false; this.sync(); } });
    this.sidePanel();
    this.paint();
    this.refresh();
    this.sync();
  }

  private sidePanel(): void {
    const root = this.root;
    const bar = q(root, '.cv-home-resizer');
    const save = (): void => {
      try {
        localStorage.setItem(NAV_W, root.style.getPropertyValue('--cv-home-nav-w'));
        localStorage.setItem(NAV_HIDDEN, root.classList.contains('is-nav-hidden') ? '1' : '0');
      } catch { return; }
    };
    const hide = (on: boolean): void => {
      setClass(root, 'is-nav-hidden', on);
      save();
      q(root, on ? '.cv-home-nav-show' : '.cv-home-nav-hide').focus();
    };
    let width = 232;
    const paint = (w: number): void => {
      width = Math.round(Math.max(180, Math.min(420, w)));
      root.style.setProperty('--cv-home-nav-w', `${width}px`);
      bar.setAttribute('aria-valuenow', String(width));
    };
    try {
      const w = parseFloat(localStorage.getItem(NAV_W) ?? '');
      if (Number.isFinite(w)) paint(w);
      if (localStorage.getItem(NAV_HIDDEN) === '1') root.classList.add('is-nav-hidden');
    } catch { void 0; }
    q(root, '.cv-home-nav-hide').addEventListener('click', () => hide(true));
    q(root, '.cv-home-nav-show').addEventListener('click', () => hide(false));
    bar.addEventListener('dblclick', () => { paint(232); save(); });
    bar.addEventListener('keydown', (e) => {
      const step = e.shiftKey ? 32 : 8;
      const to = e.key === 'ArrowRight' ? width + step : e.key === 'ArrowLeft' ? width - step : e.key === 'Home' ? 180 : e.key === 'End' ? 420 : e.key === 'Enter' ? 232 : Number.NaN;
      if (Number.isNaN(to)) return;
      e.preventDefault();
      paint(to);
      save();
    });
    bar.addEventListener('pointerdown', (e) => {
      if (e.button !== 0) return;
      e.preventDefault();
      const x0 = e.clientX;
      const start = q(root, '.cv-home-nav').getBoundingClientRect().width || 232;
      bar.classList.add('is-dragging');
      const mv = (ev: PointerEvent): void => {
        const raw = start + ev.clientX - x0;
        const collapse = raw < 120;
        if (root.classList.contains('is-nav-hidden') !== collapse) setClass(root, 'is-nav-hidden', collapse);
        if (!collapse) paint(raw);
      };
      const up = (): void => {
        bar.classList.remove('is-dragging');
        window.removeEventListener('pointermove', mv);
        window.removeEventListener('pointerup', up);
        window.removeEventListener('pointercancel', up);
        save();
      };
      window.addEventListener('pointermove', mv);
      window.addEventListener('pointerup', up);
      window.addEventListener('pointercancel', up);
    });
  }

  private paint(): void {
    for (const n of Array.from(this.root.querySelectorAll<HTMLElement>('.cv-home-page'))) setHidden(n, n.dataset.page !== this.page);
    for (const n of Array.from(this.root.querySelectorAll<HTMLElement>('.cv-home-nav-item[data-v]'))) setClass(n, 'is-active', n.dataset.v === this.page);
    const h = new Date().getHours();
    setText(this.root.querySelector('[data-page="start"] .cv-home-title'), t(h < 12 ? 'Good morning' : h < 18 ? 'Good afternoon' : 'Good evening'));
  }

  refresh(): void {
    for (const f of this.pages.values()) f.refresh();
    for (const b of Array.from(this.root.querySelectorAll<HTMLButtonElement>('[data-cmd]'))) {
      const ok = this.d.can(b.dataset.cmd ?? '');
      if (b.disabled === ok) b.disabled = !ok;
    }
    setHidden(q(this.root, '[data-a="local"]'), !loadPrefs().localOnly);
    setText(q(this.root, '.cv-home-open-name'), this.d.projectName());
  }

  get isShown(): boolean { return !this.root.hidden; }

  show(page?: Page): void {
    if (page && page !== this.page) { this.page = page; this.paint(); }
    this.forced = true;
    this.sync();
  }

  sync(): void {
    const has = this.d.hasProject();
    if (has && !this.lastHas) this.forced = false;
    this.lastHas = has;
    if (has) this.hadProject = true;
    const on = this.forced || (!has && (this.hadProject ? this.d.afterClose() : this.d.autoShow()));
    if (on && this.root.hidden) { this.paint(); this.refresh(); }
    setHidden(this.root, !on);
    setHidden(this.openGroup, !has);
    setClass(document.body, 'nm-home', on);
    if (on !== this.wasShown) { this.wasShown = on; this.d.onVisible?.(on); }
  }
}
