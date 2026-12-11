import { toggleRow } from '../ui/controls';
import { t } from '../ui/i18n';
import { toast } from '../ui/toast';

type Status = { outcome: string; appimage: boolean; enabled: boolean; path: string };
type Invoke = (cmd: string, args?: Record<string, unknown>) => Promise<unknown>;

const listeners = new Set<(s: Status) => void>();
let last: Status | null = null;

function shell(): Invoke | null {
  const internals = (window as unknown as { __TAURI_INTERNALS__?: { invoke?: Invoke } }).__TAURI_INTERNALS__;
  return typeof internals?.invoke === 'function' ? internals.invoke : null;
}

function tell(s: Status): void {
  last = s;
  for (const fn of listeners) fn(s);
}

export async function setDesktopEntry(on: boolean): Promise<void> {
  const invoke = shell();
  if (!invoke) return;
  try {
    tell(await invoke('desktop_entry_set', { on }) as Status);
  } catch {
    toast(t('The applications menu entry could not be changed.'), 'error');
    if (last) tell(last);
  }
}

export function startDesktopEntry(): void {
  const invoke = shell();
  if (!invoke) return;
  void (invoke('desktop_entry_status') as Promise<Status>).then((s) => {
    tell(s);
    if (s.outcome === 'added') toast(t('FormRig was added to your applications menu. You can remove it now or turn this off at any time in Preferences.'), 'info', { actions: [{ label: t('Remove'), run: () => void setDesktopEntry(false) }] });
  }).catch(() => undefined);
}

export function desktopEntryRow(): HTMLElement {
  const row = toggleRow('Add to the applications menu (AppImage)', (on) => void setDesktopEntry(on));
  row.el.hidden = true;
  const paint = (s: Status): void => {
    row.set(s.enabled);
    if (row.el.hidden === s.appimage) row.el.hidden = !s.appimage;
  };
  listeners.add(paint);
  if (last) paint(last);
  return row.el;
}
