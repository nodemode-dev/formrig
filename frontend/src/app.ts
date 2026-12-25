import { VERSION } from './version';
import { call, catalogue, fetchGlb, fetchVersion, onEngineChanged, onEngineLink, recent, upload, type Link } from './engine/service';
import { mountWorkspace, type WorkspaceHandle } from './workspace';
import { CaptionButtons } from './ui/caption-buttons';
import { Commands, engineCommands } from './ui/commands';
import { CommandPalette } from './ui/command-palette';
import { Dialog, anyDialogOpen, askSaveChanges } from './ui/dialogs';
import { el, isMac, q, revealApp, setText } from './ui/dom';
import { enhanceAllSelects } from './ui/dropdown';
import { brandMark } from './ui/brand';
import { language, onLanguage, t } from './ui/i18n';
import { MenuBar } from './ui/menu';
import { NativeMenus, textFieldFocused, wantsNativeMenus } from './ui/native-menu';
import { installNumberFields } from './ui/number-fields';
import { loadPrefs, type Prefs } from './ui/prefs';
import { SettingsDialog } from './ui/settings';
import { ShortcutsDialog, applyShortcuts } from './ui/shortcuts';
import { applyTheme } from './ui/themes';
import { toast } from './ui/toast';
import type { ShellDeps } from './shell/deps';
import { installDrop } from './shell/drop';
import { Files, fileCommands, type DocSummary } from './shell/file-commands';
import { probeGpu } from './shell/gpu';
import { HomeScreen } from './shell/home';
import { LayoutState } from './shell/layout';
import { buildMenus } from './shell/menus';
import { bindNative } from './shell/native-events';
import { Session } from './shell/session';
import { StatusBar } from './shell/statusbar';
import { TitleBar } from './shell/titlebar';
import { registerWindowCommands } from './shell/window-commands';
import { Dock } from './dock/dock';
import { dockAvailability, formrigDock, reserveDock, type OwnKind } from './dock-adapter';
import { setDockTourSeen } from './dock-tour';
import type { DockAppTab } from './dock/adapter';
import { ASSISTANT, mountAssistant } from './ui/assistant';
import { mountAndroid, onAndroid } from './ui/android';
import { OLLAMA, mountOllama } from './ui/ollama-tab';
import { TERMUX, mountTermux } from './ui/termux';
import { icon } from './ui/icons';
import { startDesktopEntry } from './shell/desktop-entry';

const SHELL = '<div class="cv-app"><header class="cv-titlebar"></header><main class="cv-main"><div class="cv-stage" data-region="workspace"></div></main><footer class="cv-status"></footer></div>';
const FONT_BASE = [9, 10, 11, 12, 13, 14, 16, 18];
const FONT_SCALE = { small: 0.92, normal: 1, large: 1.1 };
const message = (err: unknown): string => (err instanceof Error ? err.message : String(err));
const RIG_WHY = 'Arrives in a later version';
const RIG_LATER = ['rig.controls'];
const ANDROID_LATER = /^view\.(new_terminal|claude_code|install_)/;
const ANDROID_WHY = 'Not available on Android: agents run in Termux, from the dock';
const TILE_KINDS: Record<string, { kind: string; face: boolean }> = {
  Humanoid: { kind: 'humanoid', face: false },
  'Humanoid with face': { kind: 'humanoid', face: true },
  Quadruped: { kind: 'quadruped', face: false },
  Bird: { kind: 'bird', face: false },
  'Multi-leg': { kind: 'multileg', face: false },
  Tentacle: { kind: 'tentacle', face: false },
  Prop: { kind: 'prop', face: false },
  Mechanical: { kind: 'mechanical', face: false },
};
type ViewMode = 'shaded' | 'wire' | 'xray';

class AboutDialog extends Dialog {
  constructor() {
    super('About FormRig', 380);
    this.body.append(el(`<div class="cv-about">${brandMark(48)}<p class="cv-about-name">FormRig</p><p class="cv-note">Version ${VERSION}</p><p class="cv-note">Character rigging for the Form family. Apache-2.0, by NodeMode.</p></div>`));
    this.button('Close', 'primary', () => this.close());
  }
}

function applyPrefs(p: Prefs): void {
  const k = FONT_SCALE[p.uiFontSize];
  FONT_BASE.forEach((n) => document.documentElement.style.setProperty(`--fs-${n}`, `${Math.round(n * k * 10) / 10}px`));
  document.body.classList.toggle('animations-disabled', !p.animations);
}

export function startApp(): void {
  applyTheme();
  installNumberFields();
  enhanceAllSelects();
  const root = q(document, '#app');
  root.innerHTML = SHELL;
  const app = q(root, '.cv-app');
  applyPrefs(loadPrefs());

  const commands = new Commands();
  const session = new Session();
  const layout = new LayoutState();
  const status = new StatusBar(q(app, '.cv-status'));
  let link: Link = 'connecting';
  let loaded = false;
  let version = '';
  let summary: DocSummary | null = null;
  let handle: WorkspaceHandle | null = null;
  let viewMode: ViewMode = loadPrefs().defaultView;
  let skeletonOn = true;
  let native: NativeMenus | null = null;
  const androidOnly = onAndroid();
  commands.blocked = (cmd) => (RIG_LATER.includes(cmd.id) ? RIG_WHY : androidOnly && ANDROID_LATER.test(cmd.id) ? ANDROID_WHY : link === 'down' && !cmd.id.startsWith('app.') && !cmd.id.startsWith('view.') ? t('The engine is not running') : '');

  const prefsListeners: Array<(p: Prefs, keys: string[]) => void> = [];
  const deps: ShellDeps = {
    commands, status, layout,
    engine: { call, catalogue, onEngineChanged, fetchGlb, upload, recent },
    toast,
    prefs: loadPrefs,
    onPrefs: (cb) => { prefsListeners.push(cb); },
  };

  const onSummary = (s: DocSummary | null): void => {
    summary = s;
    if (!s) { status.setCounts(null, null); return; }
    if (!session.active && (s.meshes.length > 0 || s.path)) session.set(s.path, s.dirty, s.name);
    status.setCounts(s.skeleton?.joints.length ?? 0, s.meshes.reduce((n, m) => n + m.triangles, 0));
    session.docName = s.name || session.docName;
    title();
  };

  const files = new Files({ commands, engine: deps.engine, status, session, prefs: loadPrefs, toast, onSummary });
  const settings = new SettingsDialog((p, keys) => {
    applyPrefs(p);
    home.sync();
    for (const cb of prefsListeners) cb(p, keys);
  }, () => showDockTour());
  let showDockTour = (): boolean => false;
  const shortcuts = new ShortcutsDialog(commands);
  const about = new AboutDialog();
  new TitleBar(q(app, '.cv-titlebar'), commands);
  new CaptionButtons(q(app, '.cv-titlebar'));

  const menus = () => buildMenus(commands, () => session.items().length);
  const palette = new CommandPalette(commands, menus);
  const home = new HomeScreen(root, {
    autoShow: () => loadPrefs().autoShowHome,
    afterClose: () => loadPrefs().homeOnLastClose,
    items: (tab) => (tab === 'outputs' ? session.outputs() : tab === 'projects' ? session.items().filter((i) => i.kind === 'project') : session.items()),
    openPath: (path) => { void files.openPath(path); },
    removeRecent: (path) => session.forget(path),
    hasProject: () => session.active,
    can: (id) => { const c = commands.get(id); return !!c && commands.enabled(c); },
    run: (id) => { commands.run(id); },
    template: (name) => { void applyTile(name); },
    projectName: () => session.name(),
    ready: () => loaded || link === 'down',
    agents: () => { if (commands.get('app.agents')) commands.run('app.agents'); else settings.show('Plugins'); },
    drop: (list) => { void files.importFile(list[0]); },
  });

  const applyTile = async (name: string): Promise<void> => {
    const tile = TILE_KINDS[name];
    if (!tile || !handle) return;
    await files.refresh();
    if (!summary || summary.meshes.length === 0) {
      toast(`${t(name)}: ${t('a mesh is needed first, choose one to import')}`);
      commands.run('file.import');
      return;
    }
    if (await handle.applyTemplate(tile.kind, tile.face)) { await files.refresh(); home.sync(); }
  };

  const setMode = (mode: ViewMode): void => { viewMode = mode; handle?.setView(mode); };
  commands.add(
    ...fileCommands(files, session),
    { id: 'view.frame', label: 'Frame', keys: ['F'], icon: 'frame', run: () => handle?.frame() },
    { id: 'view.shaded', label: 'Shaded', keys: ['1'], icon: 'shaded', checked: () => viewMode === 'shaded', run: () => setMode('shaded') },
    { id: 'view.wire', label: 'Wire', keys: ['2'], icon: 'wireframe', checked: () => viewMode === 'wire', run: () => setMode('wire') },
    { id: 'view.xray', label: 'X-ray', keys: ['3'], icon: 'xray', checked: () => viewMode === 'xray', run: () => setMode('xray') },
    { id: 'view.skeleton', label: 'Skeleton', keys: ['Shift+S'], icon: 'skeleton', checked: () => skeletonOn, run: () => { if (handle) skeletonOn = handle.toggleSkeleton(); } },
    ...(['markers', 'skeleton', 'skin', 'controls', 'face'] as const).map((id) => {
      const live = id === 'markers' || id === 'skeleton' || id === 'skin' || id === 'face';
      const target = id === 'skin' ? 'paint' : id;
      return {
        id: `rig.${id}`,
        label: id === 'skin' ? 'Paint weights' : id[0].toUpperCase() + id.slice(1),
        icon: id === 'markers' ? 'joint' : id === 'skeleton' ? 'bone' : id,
        enabled: () => live && !!handle && (summary?.meshes.length ?? 0) > 0 && (id !== 'skin' || handle.canPaint()),
        checked: () => live && handle?.rigMode() === target,
        run: () => { if (live && handle) handle.setRigMode(handle.rigMode() === target ? 'view' : (target as 'markers' | 'skeleton' | 'paint' | 'face')); },
      };
    }),
  );

  reserveDock();
  const assistantTab: DockAppTab = { id: ASSISTANT.id, label: t(ASSISTANT.label), icon: icon('agent', 16), mount: (host) => mountAssistant(host, commands, menus, () => settings.show('Providers')) };
  const ownTabs = onAndroid()
    ? [assistantTab, { id: TERMUX.id, label: TERMUX.label, icon: icon('terminal', 16), mount: mountTermux }, { id: OLLAMA.id, label: OLLAMA.label, icon: icon('agent', 16), mount: (host: HTMLElement) => mountOllama(host, () => settings.show('Providers')) }]
    : [assistantTab];
  const dock: Dock<OwnKind> = new Dock(formrigDock({
    context: () => (summary && (summary.meshes.length > 0 || summary.path) ? `FormRig window: character "${summary.name || session.name()}"${summary.path ? ` (${summary.path})` : ''}, ${summary.skeleton?.joints.length ?? 0} joints` : 'FormRig window: no character open'),
    openSettings: () => settings.show('Plugins'),
    layerOpen: () => anyDialogOpen(),
    firstRun: () => {
      if (home.isShown || anyDialogOpen() || onAndroid()) return false;
      setDockTourSeen(true);
      return true;
    },
    ownTabs: () => ownTabs,
  }));
  const showOwnTab = (label: string): void => {
    if (!dock.isOpen()) dock.toggle(true, 'none');
    Array.from(app.querySelectorAll<HTMLElement>('.ft-dock-tab.is-app')).find((tab) => tab.textContent?.trim() === label)?.click();
  };
  dock.onChange = () => native?.refresh();
  dock.mount(app, q(app, '.cv-status'));
  showDockTour = (): boolean => {
    const now = dock.isOpen() && !home.isShown;
    setDockTourSeen(now);
    if (now) queueMicrotask(() => { void dock.guide(); });
    return now;
  };
  onEngineLink((state) => { if (state === 'up') void dockAvailability().then((changed) => { if (changed) dock.refresh(); }); });
  commands.add(
    { id: 'view.terminal', label: 'Terminal', icon: 'terminal', keys: ['Mod+`'], checked: () => dock.isOpen(), run: () => dock.toggle() },
    { id: 'view.new_terminal', label: 'New Terminal', icon: 'terminal', run: () => void dock.newTerminal() },
    { id: 'view.claude_code', label: 'Claude Code', icon: 'agent', keys: ['Mod+Shift+`'], run: () => void dock.show('claude') },
    { id: 'view.install_claude', label: 'Install Claude Code', icon: 'agent', run: () => void dock.install('claude') },
    { id: 'view.install_codex', label: 'Install Codex', icon: 'agent', run: () => void dock.install('codex') },
    { id: 'view.install_cursor', label: 'Install Cursor', icon: 'agent', run: () => void dock.install('cursor') },
    { id: 'view.install_antigravity', label: 'Install Antigravity', icon: 'agent', run: () => void dock.install('antigravity') },
    { id: 'view.install_grok', label: 'Install Grok Build', icon: 'agent', run: () => void dock.install('grok') },
    { id: 'view.install_opencode', label: 'Install OpenCode', icon: 'agent', run: () => void dock.install('opencode') },
    { id: 'view.install_ollama', label: 'Install Ollama', icon: 'agent', run: () => void dock.install('ollama') },
    { id: 'app.assistant', label: 'Assistant', icon: 'agent', description: "Open the Assistant in the agent dock: it runs FormRig's own commands with the provider chosen in Preferences, Providers.", run: () => showOwnTab(assistantTab.label) },
  );
  document.addEventListener('keydown', (e) => {
    if (e.defaultPrevented || anyDialogOpen() || e.code !== 'Backquote' || !e.shiftKey || e.altKey || !(isMac ? e.metaKey && !e.ctrlKey : e.ctrlKey && !e.metaKey)) return;
    e.preventDefault();
    commands.run('view.claude_code');
  });

  registerWindowCommands({
    commands, layout, session,
    openSettings: (s) => settings.show(s),
    openPalette: () => palette.show(),
    openShortcuts: () => shortcuts.show(),
    openAbout: () => about.open(),
    showHome: () => home.show(),
    toggleJobs: () => status.jobs.toggle(),
    openPath: (path) => { void files.openPath(path); },
  });
  applyShortcuts(commands);

  new MenuBar(q(app, '.cv-menubar'), commands, menus(), (e) => dock.keeps(e));
  if (wantsNativeMenus()) {
    native = new NativeMenus(commands, menus);
    void native.build().catch(() => undefined);
    onLanguage(() => { void native?.build().catch(() => undefined); });
  }

  function title(): void {
    const text = session.title();
    document.title = text;
    setText(q(app, '.cv-tb-doc'), session.active ? text : '');
    status.setDocument(session.active ? `${session.dirty ? '• ' : ''}${session.name()}` : null);
    if ('__TAURI_INTERNALS__' in window) void import('@tauri-apps/api/core').then((m) => m.invoke('set_window_title', { title: text })).catch(() => undefined);
    home.refresh();
    home.sync();
    native?.refresh();
  }
  session.onChange(title);
  title();

  const load = async (): Promise<void> => {
    if (loaded) return;
    try {
      const cat = await catalogue(true);
      loaded = true;
      status.setEngine('up', cat.version);
      version = cat.version;
      const extra = engineCommands(cat, (c, p) => call(c.id, p ?? {})).filter((c) => !commands.get(c.id) && !Object.values(c.params ?? {}).some((p) => p.required));
      commands.add(...extra);
      applyShortcuts(commands);
      native?.refresh();
      home.refresh();
      void session.pull();
    } catch { loaded = false; }
  };

  document.addEventListener('keydown', (e) => {
    if (e.defaultPrevented || anyDialogOpen()) return;
    const cmd = commands.forEvent(e);
    if (!cmd) return;
    const field = textFieldFocused();
    const nativeEdit = ['history.undo', 'history.redo', 'app.cut', 'app.copy', 'app.paste', 'app.select_all'].includes(cmd.id);
    if (field && (nativeEdit || !(e.ctrlKey || e.metaKey))) return;
    e.preventDefault();
    commands.run(cmd.id);
  });

  onEngineLink((state) => {
    link = state;
    status.setEngine(state, version);
    if (state === 'up') void load().then(() => { home.refresh(); void session.pull(); });
    if (state === 'down') loaded = false;
    home.refresh();
  });
  onEngineChanged((e) => {
    if (!e.name.startsWith('file.')) session.touch();
    void files.refresh();
  });
  void fetchVersion().then((v) => { if (v) { version = v.version; status.setEngine(link, v.version); } });
  void probeGpu().then((g) => status.setGpu(g));
  void load();
  onLanguage(() => { document.documentElement.lang = language(); });

  const stage = q<HTMLElement>(app, '[data-region="workspace"]');
  handle = mountWorkspace(stage, deps);
  const prefs0 = loadPrefs();
  handle.setView(prefs0.defaultView);
  if (handle.toggleSkeleton() !== prefs0.skeletonAtOpen) handle.toggleSkeleton();
  skeletonOn = prefs0.skeletonAtOpen;
  handle.onSelect((index) => {
    const joint = index === null ? null : summary?.skeleton?.joints.find((j) => j.index === index);
    status.setSelected(joint ? joint.name : null);
  });

  const overlay = el('<div class="cv-drop" hidden></div>');
  stage.appendChild(overlay);
  installDrop(app, overlay, (list) => { void files.importFile(list[0]); });

  mountAndroid((path) => { void files.openPath(path); });
  void bindNative({
    openPaths: (paths) => { void files.openPath(paths[0]); },
    allowExit: async () => {
      if (!session.active || !session.dirty) return true;
      const choice = await askSaveChanges(session.name());
      if (choice === 'cancel') return false;
      if (choice === 'save') return files.save();
      return true;
    },
  });

  const fonts = (document as Document & { fonts?: { ready: Promise<unknown> } }).fonts;
  void Promise.race([fonts?.ready ?? Promise.resolve(), new Promise((r) => setTimeout(r, 2500))]).then(() => { revealApp(); startDesktopEntry(); });
}
