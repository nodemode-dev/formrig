import { DOCK_KEY } from './dock-adapter';

function kept(): Record<string, unknown> {
  try {
    const v: unknown = JSON.parse(localStorage.getItem(DOCK_KEY) ?? 'null');
    return v && typeof v === 'object' ? v as Record<string, unknown> : {};
  } catch { return {}; }
}

export function setDockTourSeen(on: boolean): void {
  const { seen: _seen, ...rest } = kept();
  try { localStorage.setItem(DOCK_KEY, JSON.stringify(on ? { ...rest, seen: true } : rest)); } catch { return; }
}
