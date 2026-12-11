import type { Command, Commands } from '../ui/commands';
import { textFieldFocused } from '../ui/native-menu';
import { PREF_SECTIONS } from '../ui/settings';
import { readChoice, setTheme } from '../ui/themes';
import { zoomIn, zoomOut, zoomReset } from '../ui/ui-scale';
import type { LayoutState } from './layout';
import type { Session } from './session';

export interface WindowCtx {
  commands: Commands;
  layout: LayoutState;
  session: Session;
  openSettings: (section?: string) => void;
  openPalette: () => void;
  openShortcuts: () => void;
  openAbout: () => void;
  showHome: () => void;
  toggleJobs: () => void;
  openPath: (path: string) => void;
}

const inTauri = (): boolean => '__TAURI_INTERNALS__' in window;
const isMac = /Mac/.test(navigator.platform);

function flag(key: string): boolean {
  try { return localStorage.getItem(key) === '1'; } catch { return false; }
}

function flip(key: string): void {
  try { localStorage.setItem(key, flag(key) ? '0' : '1'); } catch { return; }
}

function edit(action: 'cut' | 'copy' | 'paste' | 'selectAll'): void {
  if (textFieldFocused()) { document.execCommand(action); return; }
  document.dispatchEvent(new CustomEvent('frg:edit', { detail: { action } }));
}

export function registerWindowCommands(ctx: WindowCtx): void {
  const { commands, layout, session } = ctx;
  const list: Command[] = [
    { id: 'app.none', label: 'Nothing here yet', enabled: () => false, run: () => undefined },
    { id: 'app.settings', label: 'Preferences...', keys: ['Mod+,'], icon: 'settings', run: () => ctx.openSettings() },
    { id: 'app.palette', label: 'Command Palette...', keys: ['Mod+K'], icon: 'search', run: () => ctx.openPalette() },
    { id: 'app.shortcuts', label: 'Keyboard Shortcuts...', keys: ['Mod+/'], run: () => ctx.openShortcuts() },
    { id: 'app.home', label: 'Home', run: () => ctx.showHome() },
    { id: 'app.jobs', label: 'Jobs', run: () => ctx.toggleJobs() },
    { id: 'app.about', label: 'About FormRig', run: () => ctx.openAbout() },
    { id: 'app.cut', label: 'Cut', keys: ['Mod+X'], run: () => edit('cut') },
    { id: 'app.copy', label: 'Copy', keys: ['Mod+C'], run: () => edit('copy') },
    { id: 'app.paste', label: 'Paste', keys: ['Mod+V'], run: () => edit('paste') },
    { id: 'app.select_all', label: 'Select All', keys: ['Mod+A'], run: () => edit('selectAll') },
    { id: 'view.zoom_in', label: 'Zoom In', keys: ['Mod+=', 'Mod+Shift+='], run: () => void zoomIn() },
    { id: 'view.zoom_out', label: 'Zoom Out', keys: ['Mod+-'], run: () => void zoomOut() },
    { id: 'view.zoom_reset', label: 'Actual Size', keys: ['Mod+0'], run: () => void zoomReset() },
    { id: 'app.layout_inspector', label: 'Toggle Inspector', checked: () => layout.get() === 'inspector', run: () => layout.set(layout.get() === 'inspector' ? 'viewport' : 'inspector') },
    { id: 'app.theme_toggle', label: 'Light or Dark', run: () => setTheme(readChoice().theme === 'light' ? 'studio' : 'light') },
    { id: 'app.custom_title_bar', label: 'Custom Title Bar', enabled: () => inTauri() && !isMac, checked: () => flag('formrig.customTitleBar'), run: () => { flip('formrig.customTitleBar'); document.dispatchEvent(new CustomEvent('frg:title-bar')); } },
    { id: 'app.menus_in_window', label: 'Menus in Window', enabled: () => inTauri() && isMac, checked: () => flag('formrig.menusInWindow'), run: () => flip('formrig.menusInWindow') },
    { id: 'app.clear_recent', label: 'Clear Recent', run: () => session.forget() },
    { id: 'app.exit', label: 'Exit', run: () => {
      if (inTauri()) void import('@tauri-apps/api/window').then((m) => m.getCurrentWindow().close());
      else window.close();
    } },
  ];
  for (const s of PREF_SECTIONS) list.push({ id: `app.prefs.${s}`, label: s, run: () => ctx.openSettings(s) });
  for (let i = 0; i < 10; i++) list.push({ id: `app.recent.${i}`, label: () => session.items()[i]?.name ?? '', enabled: () => !!session.items()[i], run: () => { const p = session.items()[i]; if (p) ctx.openPath(p.path); } });
  commands.add(...list);
}
