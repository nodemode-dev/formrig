export type Layout = 'inspector' | 'viewport';
const KEY = 'formrig.layout';
const isLayout = (v: unknown): v is Layout => v === 'inspector' || v === 'viewport';

export class LayoutState {
  private value: Layout;
  private readonly listeners = new Set<(l: Layout) => void>();

  constructor() {
    let saved: unknown = null;
    try { saved = localStorage.getItem(KEY); } catch { saved = null; }
    this.value = isLayout(saved) ? saved : 'inspector';
  }

  get(): Layout { return this.value; }

  set(next: Layout): void {
    if (next === this.value) return;
    this.value = next;
    try { localStorage.setItem(KEY, next); } catch { return; }
    for (const fn of this.listeners) fn(next);
    document.dispatchEvent(new CustomEvent('frg:layout', { detail: { layout: next } }));
  }

  onChange(fn: (l: Layout) => void): () => void {
    this.listeners.add(fn);
    return () => { this.listeners.delete(fn); };
  }
}
