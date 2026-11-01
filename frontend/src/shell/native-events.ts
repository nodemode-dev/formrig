export interface NativeHooks {
  openPaths: (paths: string[]) => void;
  allowExit: () => Promise<boolean>;
}

const asPaths = (v: unknown): string[] => (Array.isArray(v) ? v.filter((p): p is string => typeof p === 'string' && p.length > 0) : typeof v === 'string' && v ? [v] : []);

export async function bindNative(hooks: NativeHooks): Promise<void> {
  if (!('__TAURI_INTERNALS__' in window)) return;
  try {
    const [core, events] = await Promise.all([import('@tauri-apps/api/core'), import('@tauri-apps/api/event')]);
    await events.listen<unknown>('formrig://open-paths', (e) => {
      const paths = asPaths(e.payload);
      if (paths.length) hooks.openPaths(paths);
    });
    await events.listen('formrig://exit-requested', () => {
      void hooks.allowExit().then((ok) => { if (ok) return core.invoke('confirm_exit'); return undefined; }).catch(() => undefined);
    });
    const pending = asPaths(await core.invoke<unknown>('take_pending_opens'));
    if (pending.length) hooks.openPaths(pending);
  } catch { return; }
}
