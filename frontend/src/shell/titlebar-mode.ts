export const desktopTitlebar = { setting: false, desktop: false };
const listeners = new Set<() => void>();

export function onDesktopTitlebar(fn: () => void): void { listeners.add(fn); }

async function ask(name: string, args?: Record<string, unknown>): Promise<void> {
  if (!('__TAURI_INTERNALS__' in window)) return;
  try {
    const said = await (await import('@tauri-apps/api/core')).invoke<{ setting?: unknown; desktop?: unknown }>(name, args);
    desktopTitlebar.setting = said.setting === true;
    desktopTitlebar.desktop = said.desktop === true;
  } catch { return; }
  for (const fn of listeners) fn();
}

export function setDesktopTitlebar(on: boolean): Promise<void> {
  return ask('titlebar_set', { desktop: on });
}

export function readDesktopTitlebar(): Promise<void> {
  return ask('titlebar_get');
}
