import { serviceUrl } from '../engine/service';
import { Dialog, confirmAction } from './dialogs';
import { el, q, setClass, setHidden, setText, setValue } from './dom';
import { icon } from './icons';
import { language, languages, onLanguage, setLanguage, t, type Lang } from './i18n';
import { BIND_METHODS, DEFAULT_PREFS, EXPORT_FORMATS, EXPORT_PROFILES, FINGER_DETAILS, FONT_SIZES, VIEW_MODES, loadPrefs, resetPrefs, updatePrefs, type Prefs } from './prefs';
import { OWN_THEMES, THEMES, readChoice, setAccent, setIntensity, setTheme, themeList } from './themes';
import { onAndroid } from './android';
import { checkOf, numberRow, selectRow, sliderRow, toggleRow, type Row } from './controls';
import { UI_SCALE_EVENT, UI_SCALE_MAX, UI_SCALE_MIN, UI_SCALE_PRESETS, readScale, setScale, syncScale } from './ui-scale';
import { buildKeysForm } from '../workspace/ai/keys';
import { thirdPartyNotices } from './notices';
import { desktopEntryRow } from '../shell/desktop-entry';
import { providersSection } from './providers-prefs';
import { desktopTitlebar, onDesktopTitlebar, readDesktopTitlebar, setDesktopTitlebar } from '../shell/titlebar-mode';
import { loadProviders } from '../engine/providers';

export const PREF_SECTIONS = ['General', 'Interface', 'Workspace', 'Performance', 'Rigging Defaults', 'File Handling', 'Plugins', 'AI Models', 'Providers'] as const;
export type PrefSection = (typeof PREF_SECTIONS)[number];

const RAIL_ICONS: Record<PrefSection, string> = {
  General: 'pfGeneral', Interface: 'pfInterface', Workspace: 'pfWorkspace', Performance: 'pfPerformance',
  'Rigging Defaults': 'pfRig', 'File Handling': 'pfFile', Plugins: 'pfPlugins', 'AI Models': 'pfModels', Providers: 'agent',
};

const RAIL_KEY = 'formrig.prefsRailCollapsed';
const NUMERIC = ['framePacingMs', 'antialias', 'maxInfluences'];

function stored(key: string): boolean {
  try { return localStorage.getItem(key) === '1'; } catch { return false; }
}

function store(key: string, on: boolean): void {
  try { localStorage.setItem(key, on ? '1' : '0'); } catch { return; }
}

function readonlyRow(label: string): { root: HTMLElement; input: HTMLInputElement } {
  const input = el<HTMLInputElement>('<input class="cv-input" type="text" readonly spellcheck="false">');
  input.setAttribute('aria-label', label);
  const root = el('<label class="cv-field"><span></span></label>');
  setText(q(root, 'span'), label);
  root.appendChild(input);
  return { root, input };
}

export class SettingsDialog extends Dialog {
  private readonly nav = el('<div class="cv-prefs-nav" role="tablist"></div>');
  private readonly grid = el('<div class="nm-theme-grid" role="group" aria-label="Theme"></div>');
  private readonly accent = el<HTMLInputElement>('<input class="cv-input" type="color" aria-label="Accent color">');
  private readonly sections = new Map<string, HTMLElement>();
  private readonly rows = new Map<keyof Prefs, Row<never>>();
  private readonly dataDir: HTMLInputElement;
  private readonly gofDir: HTMLInputElement;
  private readonly folder: HTMLInputElement;
  private readonly intensity: Row<number>;
  private pagesEl!: HTMLElement;
  private shell!: { frame: HTMLElement; rail: HTMLElement; port: HTMLElement; shade: SVGPathElement; line: SVGPathElement };
  private current = '';
  private wireRaf = 0;
  private spyRaf = 0;
  private spyMuted = 0;
  private wireD = '';
  private portY = Number.NaN;
  private prefs: Prefs = loadPrefs();
  private capsAsked = false;
  private keysRefresh: () => void = () => undefined;

  private readonly tourSay = el('<p class="cv-note cv-tour-say" role="status"></p>');

  constructor(private readonly onPrefs: (p: Prefs, keys: string[]) => void, private readonly showTour: () => boolean) {
    super('Preferences', 620);
    this.onClose = () => this.markOpeners(false);
    this.nav.addEventListener('keydown', (e) => this.railKey(e));
    const pages = el('<div class="cv-prefs-pages"></div>');
    const grp = (label: string, ...content: HTMLElement[]): HTMLElement => {
      const g = el('<section class="cv-prefs-group"><h3 class="cv-prefs-label"></h3></section>');
      const h = q<HTMLElement>(g, '.cv-prefs-label');
      setText(h, t(label));
      onLanguage(() => setText(h, t(label)));
      g.append(...content);
      return g;
    };
    const note = (text: string): HTMLElement => { const n = el('<p class="cv-note"></p>'); setText(n, t(text)); onLanguage(() => setText(n, t(text))); return n; };
    const cols = (...content: HTMLElement[]): HTMLElement => { const c = el('<div class="cv-prefs-cols"></div>'); c.append(...content); return c; };
    const add = (name: PrefSection, ...content: HTMLElement[]): void => {
      const tab = el<HTMLButtonElement>(`<button class="cv-prefs-railtab" type="button" role="tab"><span class="cv-prefs-tabicon">${icon(RAIL_ICONS[name], 18)}</span><span class="cv-prefs-tablabel"></span></button>`);
      tab.dataset.section = name;
      const tabLabel = q<HTMLElement>(tab, '.cv-prefs-tablabel');
      const paint = (): void => { setText(tabLabel, t(name)); tab.title = t(name); };
      paint();
      onLanguage(paint);
      tab.addEventListener('click', () => this.showSection(name, 'smooth'));
      this.nav.appendChild(tab);
      const page = el(`<section class="cv-prefs-page cv-prefs-sec" role="tabpanel"><button class="cv-prefs-sechead" type="button" aria-expanded="true"><span class="cv-prefs-secicon">${icon(RAIL_ICONS[name], 16)}</span><span class="cv-prefs-seclabel"></span><span class="cv-prefs-chev">${icon('chevronDown', 16)}</span></button><div class="cv-prefs-secbody"></div></section>`);
      page.dataset.section = name;
      const headLabel = q<HTMLElement>(page, '.cv-prefs-seclabel');
      const paintHead = (): void => setText(headLabel, t(name));
      paintHead();
      onLanguage(paintHead);
      q(page, '.cv-prefs-sechead').addEventListener('click', () => this.foldSection(name));
      q<HTMLElement>(page, '.cv-prefs-secbody').append(...content);
      pages.appendChild(page);
      this.sections.set(name, page);
    };

    const toggle = (key: keyof Prefs, label: string): Row<boolean> => this.keep(key, toggleRow(label, (v) => this.change({ [key]: v } as Partial<Prefs>)));
    const slider = (key: keyof Prefs, label: string, min: number, max: number, step: number): Row<number> => this.keep(key, sliderRow(label, min, max, step, (v) => this.change({ [key]: v } as Partial<Prefs>), DEFAULT_PREFS[key] as number));
    const pickRow = (key: keyof Prefs, label: string, options: ReadonlyArray<readonly [string, string]>, map: (v: string) => unknown = (v) => v): Row<string> => this.keep(key, selectRow(label, options, (v) => this.change({ [key]: map(v) } as Partial<Prefs>)));
    const cap = (s: string): string => s[0].toUpperCase() + s.slice(1);

    const reset = el<HTMLButtonElement>('<button class="cv-btn cv-btn-danger" type="button">Reset All Preferences...</button>');
    reset.addEventListener('click', () => {
      void confirmAction('Reset all preferences?', 'Every preference and the theme go back to how FormRig comes; your projects are kept. FormRig reloads.', 'Reset', true).then((ok) => {
        if (!ok) return;
        resetPrefs();
        void setScale(1).finally(() => location.reload());
      });
    });

    const titleBar = checkOf(t("Use the desktop's titlebar (Linux, next start)"), () => desktopTitlebar.desktop, (on) => { void setDesktopTitlebar(on); });
    const paintTitleBar = (): void => { titleBar.set(desktopTitlebar.desktop); titleBar.disable(!desktopTitlebar.setting); };
    paintTitleBar();
    onDesktopTitlebar(paintTitleBar);
    void readDesktopTitlebar();

    const dataRow = readonlyRow('Data folder');
    this.dataDir = dataRow.input;
    const gofRow = readonlyRow('GoF folder');
    this.gofDir = gofRow.input;

    add('General',
      grp('Startup', toggle('autoShowHome', 'Show Home at start').el, toggle('homeOnLastClose', 'Show Home when the last document closes').el, desktopEntryRow()),
      grp('Settings Storage', dataRow.root, note('Preferences and the theme live in this window; projects, imports and engine files live in the data folder.')),
      grp('Reset', reset),
      grp('About FormRig', thirdPartyNotices()));

    for (const [id, th] of themeList()) {
      if (id === OWN_THEMES[0]) {
        const more = el('<p class="nm-theme-more"></p>');
        const paintMore = (): void => setText(more, t('More looks'));
        paintMore();
        onLanguage(paintMore);
        this.grid.append(more);
      }
      const sw = document.createElement('button');
      sw.className = 'nm-theme-swatch';
      sw.type = 'button';
      sw.dataset.themeId = id;
      sw.title = th.label;
      sw.setAttribute('aria-label', th.label);
      sw.style.background = th.vars['--bg-secondary'];
      sw.style.borderColor = th.vars['--border-color'];
      this.grid.append(sw);
    }
    const accentRow = el('<label class="cv-field"><span>Accent</span></label>');
    accentRow.appendChild(this.accent);
    this.intensity = sliderRow('Accent intensity (%)', 0, 150, 5, (v) => setIntensity(v / 100), 100);
    const listed = themeList();
    const presets: readonly number[] = UI_SCALE_PRESETS;
    const sizePick = selectRow('Interface size', [...presets.map((s) => [String(s), `${Math.round(s * 100)}%`] as const), ['custom', 'Custom']], (v) => { if (v !== 'custom') void setScale(Number(v)); });
    const sizeCustom = numberRow('Custom size (%)', UI_SCALE_MIN * 100, UI_SCALE_MAX * 100, 5, (v) => void setScale(v / 100));
    const paintSize = (scale: number): void => { sizePick.set(presets.includes(scale) ? String(scale) : 'custom'); sizeCustom.set(Math.round(scale * 100)); };
    paintSize(readScale());
    document.addEventListener(UI_SCALE_EVENT, (e) => paintSize((e as CustomEvent<{ scale: number }>).detail.scale));
    void syncScale().then(paintSize);
    const lights = listed.filter(([, th]) => th.light).map(([k, th]) => [k, th.label] as const);
    const darks = listed.filter(([, th]) => !th.light).map(([k, th]) => [k, th.label] as const);
    add('Interface',
      grp('Theme', this.grid, accentRow, this.intensity.el, toggle('themeAuto', 'Match system appearance').el, cols(pickRow('themeLight', 'Light theme', lights).el, pickRow('themeDark', 'Dark theme', darks).el),
        note('Right-click a theme to favorite it. Theme and accent are shared with the other NodeMode apps on this device.')),
      grp('Language and Text', pickRow('language', 'Language', languages() as ReadonlyArray<readonly [string, string]>, (v) => { void setLanguage(v as Lang); return v; }).el,
        pickRow('uiFontSize', 'Interface text size', FONT_SIZES.map((s) => [s, cap(s)] as const)).el),
      grp('Interface size', cols(sizePick.el, sizeCustom.el)),
      grp('Motion and Notices', toggle('animations', 'Enable animations').el, slider('noticeSeconds', 'Notice stays (seconds, 0 is automatic)', 0, 30, 1).el));

    const tourAgain = el<HTMLButtonElement>('<button class="cv-btn" type="button"></button>');
    const paintTour = (): void => setText(tourAgain, t('Show agent dock tour again'));
    paintTour();
    onLanguage(() => { paintTour(); setText(this.tourSay, ''); });
    tourAgain.addEventListener('click', () => {
      if (this.showTour()) { this.close(); return; }
      setText(this.tourSay, t('The tour starts the next time you open the agent dock.'));
    });

    add('Workspace',
      grp('Viewport', pickRow('defaultView', 'View style at start', VIEW_MODES.map((m) => [m, m === 'xray' ? 'X-ray' : cap(m)] as const)).el, toggle('skeletonAtOpen', 'Show the skeleton when a character opens').el),
      grp('Window', titleBar.el, note("On Linux and Windows FormRig draws its own titlebar with the menus in it. On Linux you can use the desktop's titlebar instead, with the menus in a row under it. On a Mac the menus are in the menu bar at the top of the screen.")),
      ...(onAndroid() ? [] : [grp('Agents', tourAgain, this.tourSay)]));

    add('Performance',
      grp('Graphics', toggle('useGpu', 'Use the graphics processor').el,
        pickRow('renderer', 'Renderer', [['auto', 'Automatic'], ['webgpu', 'WebGPU'], ['webgl', 'WebGL']]).el,
        pickRow('antialias', 'Antialiasing', [['0', 'Off'], ['2', '2x'], ['4', '4x']], Number).el,
        pickRow('framePacingMs', 'Frame pacing', [['0', 'Display rate'], ['16', '60 frames a second'], ['33', '30 frames a second']], Number).el),
      grp('Threads', slider('workerThreads', 'Worker threads (0 is automatic)', 0, 16, 1).el));

    add('Rigging Defaults',
      grp('Skinning',
        pickRow('bindMethod', 'Default bind method', BIND_METHODS.map((m) => [m, m === 'closest' ? 'Closest bone' : m === 'heat' ? 'Heat diffusion' : 'Voxel'] as const)).el,
        pickRow('maxInfluences', 'Maximum influences per vertex', [['4', '4'], ['8', '8']], Number).el),
      grp('Hands', pickRow('fingerDetail', 'Finger detail', FINGER_DETAILS.map((m) => [m, m === 'none' ? 'None' : m === 'simple' ? 'Simple, one chain per finger' : 'Full, every joint'] as const)).el),
      grp('Export', pickRow('exportProfile', 'Default export profile', EXPORT_PROFILES.map((m) => [m, cap(m)] as const)).el,
        note('These defaults are stored now and used when rigging arrives in a later version.')));

    add('File Handling',
      grp('Recent Files', slider('recentFileCount', 'Recent files listed', 0, 40, 1).el),
      grp('Opening', toggle('askBeforeReplace', 'Ask before replacing an open document').el),
      grp('Export', pickRow('exportFormat', 'Default export format', EXPORT_FORMATS.map((f) => [f, f === 'glb' ? 'GLB' : 'glTF'] as const)).el,
        note('GLB, glTF, FBX, OBJ, VRM, PLY and STL open; GLB and glTF export in this version.')));

    const keys = buildKeysForm();
    this.keysRefresh = keys.refresh;
    const mcp = readonlyRow('Agent address');
    mcp.input.value = `${location.origin}/api/mcp`;
    add('Plugins',
      grp('Connected Apps', gofRow.root, note('Characters sent from other Form apps arrive through the GoF folder.')),
      grp('Outside Agents', toggle('agentsAllowed', 'Allow outside agents').el, mcp.root,
        note('Agents connect to the address above; every command in the menus is also a tool for them.')),
      grp('Keys and Models', keys.root, note('Cloud rigging models need your own key. Nothing is sent while Local only is on.')),
      grp('Updates', note('Updates are handled by FormPortal. FormRig does not check for them itself.')));

    this.folder = el<HTMLInputElement>('<input class="cv-input" type="text" aria-label="Model folder" spellcheck="false" placeholder="Default model folder">');
    this.folder.addEventListener('change', () => this.change({ modelFolder: this.folder.value.trim() }));
    const folderRow = el('<label class="cv-field"><span>Model folder</span></label>');
    folderRow.appendChild(this.folder);
    add('AI Models',
      grp('Models', toggle('localOnly', 'Local only').el, folderRow,
        note('With Local only on, FormRig makes no outbound network call for models: cloud rigging, model downloads and add-on installs are refused until you turn it off.')));

    add('Providers', grp('Assistant and language model provider', providersSection()));

    this.pagesEl = pages;
    const wrap = el('<div class="cv-prefs"></div>');
    wrap.append(pages);
    this.body.appendChild(wrap);
    const frame = q<HTMLElement>(this.scrim, '.cv-dialog');
    frame.classList.add('cv-prefs-dlg');
    q<HTMLElement>(this.scrim, '.cv-dialog-head').prepend(el(`<span class="cv-prefs-headicon">${icon('settings', 16)}</span>`));
    let collapsed = stored(RAIL_KEY);
    const fold = el<HTMLButtonElement>(`<button class="cv-prefs-fold" type="button">${icon('pfFold', 16)}</button>`);
    const paintRail = (): void => {
      setClass(frame, 'is-rail-collapsed', collapsed);
      fold.title = t(collapsed ? 'Expand tabs' : 'Collapse tabs');
      fold.setAttribute('aria-label', fold.title);
      fold.setAttribute('aria-expanded', String(!collapsed));
    };
    fold.addEventListener('click', () => { collapsed = !collapsed; store(RAIL_KEY, collapsed); paintRail(); this.queueWire(); });
    paintRail();
    onLanguage(paintRail);
    const rail = el('<div class="cv-prefs-rail"></div>');
    rail.append(this.nav, fold);
    const wire = el<HTMLElement>('<svg class="cv-prefs-wire" aria-hidden="true"><path class="cv-prefs-wire-shade"></path><path class="cv-prefs-wire-line"></path></svg>') as unknown as SVGSVGElement;
    const port = el('<span class="cv-prefs-port" aria-hidden="true"></span>');
    frame.append(rail, wire, port);
    this.shell = { frame, rail, port, shade: q<SVGPathElement>(wire, '.cv-prefs-wire-shade'), line: q<SVGPathElement>(wire, '.cv-prefs-wire-line') };
    pages.addEventListener('scroll', () => this.queueSpy(), { passive: true });
    new ResizeObserver(() => this.queueWire()).observe(frame);
    window.addEventListener('resize', () => this.queueWire());
    this.button('Done', 'primary', () => this.close());
    this.grid.addEventListener('contextmenu', (e) => {
      const id = (e.target as HTMLElement).closest<HTMLElement>('[data-theme-id]')?.dataset.themeId;
      if (!id) return;
      e.preventDefault();
      const cur = this.prefs.favouriteThemes;
      this.change({ favouriteThemes: cur.includes(id) ? cur.filter((x) => x !== id) : [...cur, id] });
      this.sync();
    });
    this.grid.addEventListener('click', (e) => {
      const b = (e.target as HTMLElement).closest<HTMLElement>('[data-theme-id]');
      if (!b?.dataset.themeId) return;
      setTheme(b.dataset.themeId);
      this.sync();
    });
    this.accent.addEventListener('input', () => { setAccent(this.accent.value); this.sync(); });
    this.showSection('General');
  }

  private markOpeners(on: boolean): void {
    for (const b of Array.from(document.querySelectorAll<HTMLElement>('[data-prefs-open]'))) b.setAttribute('aria-expanded', String(on));
  }

  private railKey(e: KeyboardEvent): void {
    if (e.altKey || e.ctrlKey || e.metaKey || e.shiftKey) return;
    const names = Array.from(this.sections.keys()), at = names.indexOf(this.current);
    const to = e.key === 'ArrowDown' ? (at + 1) % names.length : e.key === 'ArrowUp' ? (at + names.length - 1) % names.length : e.key === 'Home' ? 0 : e.key === 'End' ? names.length - 1 : -1;
    if (to < 0) return;
    e.preventDefault();
    e.stopPropagation();
    this.showSection(names[to], 'smooth');
    (this.nav.children[to] as HTMLElement).focus({ preventScroll: true });
  }

  private keep<T>(key: keyof Prefs, row: Row<T>): Row<T> {
    this.rows.set(key, row as unknown as Row<never>);
    return row;
  }

  private async capabilities(): Promise<void> {
    if (this.capsAsked) return;
    this.capsAsked = true;
    try {
      const response = await fetch(serviceUrl('/api/capabilities'), { cache: 'no-store' });
      if (!response.ok) { this.capsAsked = false; return; }
      const body = (await response.json()) as { dataDir?: string };
      if (typeof body.dataDir !== 'string') return;
      const sep = body.dataDir.includes('\\') ? '\\' : '/';
      setValue(this.dataDir, body.dataDir);
      setValue(this.gofDir, `${body.dataDir.replace(/[\\/]$/, '')}${sep}GoF`);
    } catch { this.capsAsked = false; }
  }

  show(section?: string): void {
    this.prefs = loadPrefs();
    for (const [key, row] of this.rows) {
      const v = this.prefs[key];
      (row as unknown as Row<unknown>).set(typeof v === 'number' && NUMERIC.includes(key) ? String(v) : v);
    }
    this.rows.get('language')?.set(language() as never);
    this.intensity.set(Math.round((readChoice().intensity ?? 1) * 100));
    setValue(this.folder, this.prefs.modelFolder);
    void this.capabilities();
    this.keysRefresh();
    void loadProviders().catch(() => undefined);
    this.sync();
    setText(this.tourSay, '');
    if (section && this.sections.has(section)) this.showSection(section);
    this.open();
    this.markOpeners(true);
    if (section && this.sections.has(section)) this.scrollToSection(section, 'auto');
    this.queueWire();
  }

  private change(patch: Partial<Prefs>): void {
    this.prefs = updatePrefs(patch);
    this.onPrefs(this.prefs, Object.keys(patch));
  }

  private sync(): void {
    const c = readChoice();
    setValue(this.accent, c.accentColor);
    for (const b of Array.from(this.grid.querySelectorAll<HTMLElement>('[data-theme-id]'))) {
      const id = b.dataset.themeId ?? '';
      const active = id === c.theme;
      setClass(b, 'is-active', active);
      b.setAttribute('aria-pressed', String(active));
      const fav = this.prefs.favouriteThemes.includes(id);
      setClass(b, 'is-fav', fav);
      const order = fav ? '-1' : '0';
      if (b.style.order !== order) b.style.order = order;
      const title = `${THEMES[id]?.label ?? id} (${fav ? 'favorite, right-click to remove' : 'right-click to add to favorites'})`;
      if (b.title !== title) b.title = title;
      const border = active ? c.accentColor : THEMES[id]?.vars['--border-color'] ?? '';
      if (b.dataset.border !== border) { b.dataset.border = border; b.style.borderColor = border; }
    }
  }

  private showSection(name: string, scroll: ScrollBehavior | null = null): void {
    if (!this.sections.has(name)) return;
    this.markSection(name);
    if (scroll) this.scrollToSection(name, scroll);
  }

  private markSection(name: string): void {
    if (this.current === name) return;
    this.current = name;
    for (const [n, page] of this.sections) setClass(page, 'is-current', n === name);
    for (const tab of Array.from(this.nav.children) as HTMLElement[]) { const on = tab.dataset.section === name; setClass(tab, 'is-active', on); tab.setAttribute('aria-selected', String(on)); tab.tabIndex = on ? 0 : -1; }
    this.queueWire();
  }

  private scrollToSection(name: string, behavior: ScrollBehavior): void {
    const sec = this.sections.get(name);
    if (!sec) return;
    if (sec.classList.contains('is-folded')) this.foldSection(name);
    const top = sec.getBoundingClientRect().top - this.pagesEl.getBoundingClientRect().top + this.pagesEl.scrollTop - 12;
    this.spyMuted = performance.now() + 700;
    this.pagesEl.scrollTo({ top, behavior });
  }

  private foldSection(name: string): void {
    const sec = this.sections.get(name);
    if (!sec) return;
    const folded = !sec.classList.contains('is-folded');
    setClass(sec, 'is-folded', folded);
    setHidden(q(sec, '.cv-prefs-secbody'), folded);
    q(sec, '.cv-prefs-sechead').setAttribute('aria-expanded', String(!folded));
    this.queueWire();
    this.queueSpy();
  }

  private queueSpy(): void {
    if (this.spyRaf) return;
    this.spyRaf = requestAnimationFrame(() => {
      this.spyRaf = 0;
      const pages = this.pagesEl;
      if (!pages.clientHeight || performance.now() < this.spyMuted) return;
      const edge = pages.getBoundingClientRect().top + 24;
      const names = Array.from(this.sections.keys());
      let best = '', bestD = Infinity;
      if (pages.scrollHeight > pages.clientHeight + 4 && pages.scrollTop + pages.clientHeight >= pages.scrollHeight - 2) best = names[names.length - 1] ?? '';
      else for (const [n, sec] of this.sections) {
        const top = sec.getBoundingClientRect().top, d = top <= edge ? edge - top : top - edge + 100000;
        if (d < bestD) { bestD = d; best = n; }
      }
      if (best) this.markSection(best);
    });
  }

  private queueWire(): void {
    if (this.wireRaf) return;
    this.wireRaf = requestAnimationFrame(() => { this.wireRaf = 0; this.drawWire(); });
  }

  private drawWire(): void {
    const s = this.shell;
    if (this.scrim.hidden) return;
    const F = s.frame.getBoundingClientRect();
    const tab = this.nav.querySelector<HTMLElement>('.cv-prefs-railtab.is-active');
    const head = s.frame.querySelector<HTMLElement>('.cv-dialog-head');
    if (!F.width || !tab || !head) return;
    const N = this.nav.getBoundingClientRect();
    let T = tab.getBoundingClientRect();
    if (T.top < N.top || T.bottom > N.bottom) {
      this.nav.scrollTop += T.top < N.top ? T.top - N.top - 6 : T.bottom - N.bottom + 6;
      T = tab.getBoundingClientRect();
    }
    const R = s.rail.getBoundingClientRect(), H = head.getBoundingClientRect();
    const portY = Math.round(H.bottom - F.top), sx = Math.round(T.right - F.left), ty = Math.round(T.top - F.top + T.height / 2);
    const rr = R.right - F.left, trunk = Math.round(rr - rr * 0.45), dy = portY - ty, r = 10, dir = dy > 0 ? 1 : -1;
    const d = Math.abs(dy) < 2 * r ? `M ${sx} ${ty} H ${trunk} V ${portY} H -7` : `M ${sx} ${ty} H ${trunk - r} a ${r} ${r} 0 0 ${dir > 0 ? 1 : 0} ${r} ${dir * r} V ${portY - dir * r} a ${r} ${r} 0 0 ${dir > 0 ? 0 : 1} ${r} ${dir * r} H -7`;
    if (d !== this.wireD) { this.wireD = d; s.shade.setAttribute('d', d); s.line.setAttribute('d', d); }
    if (portY !== this.portY) { this.portY = portY; s.port.style.transform = `translateY(${portY}px)`; }
  }
}
