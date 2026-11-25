import { describe, expect, it } from 'vitest';
import { jsonLegacy, moveLegacy, readSeen, readState, type DockStore } from '@src/dock/state';

class MemStore implements DockStore {
  data = new Map<string, string>();
  getItem(k: string): string | null { return this.data.has(k) ? (this.data.get(k) as string) : null; }
  setItem(k: string, v: string): void { this.data.set(k, v); }
  removeItem(k: string): void { this.data.delete(k); }
}

const defaults = { h: 300, w: 420 };

describe('readState', () => {
  it('returns closed bottom defaults for an empty store', () => {
    expect(readState(new MemStore(), 'k', undefined, defaults)).toEqual({ open: false, side: 'bottom', h: 300, w: 420, tab: '' });
  });

  it('reads stored values', () => {
    const s = new MemStore();
    s.setItem('k', JSON.stringify({ open: true, side: 'right', h: 111, w: 222, tab: 'chat' }));
    expect(readState(s, 'k', undefined, defaults)).toEqual({ open: true, side: 'right', h: 111, w: 222, tab: 'chat' });
  });

  it('repairs wrong typed fields', () => {
    const s = new MemStore();
    s.setItem('k', JSON.stringify({ open: 'yes', side: 'left', h: '5', w: null, tab: 4 }));
    expect(readState(s, 'k', undefined, defaults)).toEqual({ open: false, side: 'bottom', h: 300, w: 420, tab: '' });
  });

  it('falls back to defaults for corrupt json', () => {
    const s = new MemStore();
    s.setItem('k', '{nope');
    expect(readState(s, 'k', undefined, defaults).h).toBe(300);
  });

  it('ignores a stored json value that is not an object', () => {
    const s = new MemStore();
    s.setItem('k', '42');
    expect(readState(s, 'k', undefined, defaults).open).toBe(false);
  });

  it('prefers the own key over legacy keys', () => {
    const s = new MemStore();
    s.setItem('k', JSON.stringify({ h: 1 }));
    s.setItem('old', JSON.stringify({ h: 2 }));
    expect(readState(s, 'k', ['old'], defaults).h).toBe(1);
  });

  it('reads the first legacy key that holds an object', () => {
    const s = new MemStore();
    s.setItem('old1', 'garbage');
    s.setItem('old2', JSON.stringify({ open: true, h: 9 }));
    const st = readState(s, 'k', ['old1', 'old2'], defaults);
    expect(st.open).toBe(true);
    expect(st.h).toBe(9);
  });

  it('survives a store that throws', () => {
    const bad: DockStore = { getItem() { throw new Error('denied'); }, setItem() { throw new Error('denied'); }, removeItem() { throw new Error('denied'); } };
    expect(readState(bad, 'k', ['o'], defaults)).toEqual({ open: false, side: 'bottom', h: 300, w: 420, tab: '' });
  });

  it('survives a legacy reader that throws', () => {
    const s = new MemStore();
    expect(readState(s, 'k', { keys: ['o'], read() { throw new Error('x'); } }, defaults).w).toBe(420);
  });
});

describe('readSeen', () => {
  it('is true only when seen is exactly true', () => {
    const s = new MemStore();
    expect(readSeen(s, 'k')).toBe(false);
    s.setItem('k', JSON.stringify({ seen: true }));
    expect(readSeen(s, 'k')).toBe(true);
    s.setItem('k', JSON.stringify({ seen: 'true' }));
    expect(readSeen(s, 'k')).toBe(false);
  });

  it('is false for corrupt json or a failing store', () => {
    const s = new MemStore();
    s.setItem('k', '{');
    expect(readSeen(s, 'k')).toBe(false);
    expect(readSeen({ getItem() { throw new Error('x'); }, setItem() { return; }, removeItem() { return; } }, 'k')).toBe(false);
  });
});

describe('jsonLegacy', () => {
  it('reads the first valid object and tags the seen flag', () => {
    const s = new MemStore();
    s.setItem('b', JSON.stringify({ open: true }));
    expect(jsonLegacy(['a', 'b'], true).read(s)).toEqual({ open: true, seen: true });
    expect(jsonLegacy(['a', 'b']).read(s)).toEqual({ open: true, seen: false });
  });

  it('returns null when nothing usable is stored', () => {
    const s = new MemStore();
    s.setItem('a', '"text"');
    s.setItem('b', 'null');
    expect(jsonLegacy(['a', 'b', 'c']).read(s)).toBeNull();
  });
});

describe('moveLegacy', () => {
  it('copies the legacy state to the own key and removes the old keys', () => {
    const s = new MemStore();
    s.setItem('old', JSON.stringify({ open: true, side: 'right', h: 50, w: 60, tab: 't' }));
    expect(moveLegacy(s, 'k', ['old'], defaults)).toBe(true);
    expect(JSON.parse(s.getItem('k') as string)).toEqual({ open: true, side: 'right', h: 50, w: 60, tab: 't' });
    expect(s.getItem('old')).toBeNull();
  });

  it('carries the seen flag when the legacy reader reports it', () => {
    const s = new MemStore();
    s.setItem('old', JSON.stringify({ open: false }));
    moveLegacy(s, 'k', jsonLegacy(['old'], true), defaults);
    expect(JSON.parse(s.getItem('k') as string).seen).toBe(true);
  });

  it('does not add a seen flag when it is false', () => {
    const s = new MemStore();
    s.setItem('old', JSON.stringify({ open: false }));
    moveLegacy(s, 'k', ['old'], defaults);
    expect('seen' in JSON.parse(s.getItem('k') as string)).toBe(false);
  });

  it('does nothing when the own key already exists', () => {
    const s = new MemStore();
    s.setItem('k', '{}');
    s.setItem('old', JSON.stringify({ open: true }));
    expect(moveLegacy(s, 'k', ['old'], defaults)).toBe(false);
    expect(s.getItem('old')).not.toBeNull();
    expect(s.getItem('k')).toBe('{}');
  });

  it('does nothing without legacy data or a legacy definition', () => {
    const s = new MemStore();
    expect(moveLegacy(s, 'k', ['old'], defaults)).toBe(false);
    expect(moveLegacy(s, 'k', undefined, defaults)).toBe(false);
    expect(s.getItem('k')).toBeNull();
  });

  it('returns false when the store throws', () => {
    const bad: DockStore = { getItem() { throw new Error('x'); }, setItem() { return; }, removeItem() { return; } };
    expect(moveLegacy(bad, 'k', ['old'], defaults)).toBe(false);
  });
});
