import type { Commands } from '../ui/commands';
import type { MenuDef, MenuItem } from '../ui/menu';
import { PREF_SECTIONS } from '../ui/settings';
import { desktopTitlebar } from './titlebar-mode';

const NONE: MenuItem[] = ['app.none'];
const SEND: MenuItem[] = ['formcraft', 'formfabric', 'formsurface', 'blender', 'unity', 'unreal', 'any'].map((id) => `file.send.${id}`);

export function buildMenus(commands: Commands, recent: () => number): MenuDef[] {
  const has = (id: string): boolean => !!commands.get(id);
  const present = (ids: MenuItem[]): MenuItem[] => ids.filter((i) => typeof i !== 'string' || i === '-' || has(i));
  const tidy = (items: MenuItem[]): MenuItem[] => {
    const out: MenuItem[] = [];
    for (const i of items) {
      if (i === '-' && (!out.length || out[out.length - 1] === '-')) continue;
      out.push(i);
    }
    while (out.length && out[out.length - 1] === '-') out.pop();
    return out;
  };

  const sendMenu = (): MenuItem[] => {
    const ids = present(SEND);
    return ids.length ? [{ label: 'Send to...', items: ids }] : [];
  };

  return [
    { label: 'File', items: () => {
      const files = Array.from({ length: Math.min(10, recent()) }, (_, i) => `app.recent.${i}`);
      return tidy([...present(['file.new', 'file.import', 'file.open']), { label: 'Open Recent', items: files.length ? [...files, '-', 'app.clear_recent'] : NONE }, '-', ...present(['file.save', 'file.save_as']), '-', ...present(['file.export_glb', 'file.export_gltf', 'file.export_vrm', 'file.export_bvh']), ...sendMenu(), '-', ...present(['app.exit'])]);
    } },
    { label: 'Edit', items: () => tidy([...present(['history.undo', 'history.redo', '-', 'app.cut', 'app.copy', 'app.paste', 'app.select_all', '-', 'app.palette', 'app.shortcuts', 'app.settings']), { label: 'Preferences', items: PREF_SECTIONS.map((s) => `app.prefs.${s}`) }]) },
    { label: 'View', items: () => tidy(present(['view.frame', '-', 'view.shaded', 'view.wire', 'view.xray', '-', 'view.skeleton', '-', 'view.terminal', 'view.new_terminal', 'view.claude_code', '-', 'view.zoom_in', 'view.zoom_out', 'view.zoom_reset', '-', ...(desktopTitlebar.setting ? ['app.desktop_titlebar'] : []), '-', 'app.home', 'app.palette'])) },
    { label: 'Rig', items: () => tidy(present(['rig.markers', 'rig.skeleton', 'rig.skin', 'rig.controls', 'rig.face'])) },
    { label: 'Window', items: () => tidy(present(['app.home', 'app.jobs', '-', 'app.assistant'])) },
    { label: 'Help', items: () => tidy(present(['app.about', 'app.shortcuts'])) },
  ];
}
