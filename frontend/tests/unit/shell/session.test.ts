import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const recentMock = vi.fn();
vi.mock('@src/engine/service', () => ({ recent: () => recentMock() }));

import { Session, baseName } from '@src/shell/session';

const item = (path: string, time = 1, kind: 'project' | 'model' = 'model') => ({ path, name: baseName(path), kind, time });

beforeEach(() => { localStorage.clear(); recentMock.mockReset(); recentMock.mockResolvedValue([]); });
afterEach(() => { vi.useRealTimers(); });

describe('baseName', () => {
  it('takes the last segment of posix and windows paths', () => {
    expect(baseName('/a/b/rig.frg')).toBe('rig.frg');
    expect(baseName('C:\\work\\rig.frg')).toBe('rig.frg');
    expect(baseName('plain')).toBe('plain');
  });

  it('returns an empty string for a path ending in a separator', () => {
    expect(baseName('/a/b/')).toBe('');
  });
});

describe('Session title and name', () => {
  it('shows only the app name when no document is active', () => {
    expect(new Session().title()).toBe('FormRig');
  });

  it('names an untitled active document', () => {
    const s = new Session();
    s.set(null, false);
    expect(s.name()).toBe('Untitled');
    expect(s.title()).toBe('Untitled - FormRig');
  });

  it('prefers the document name over the file name', () => {
    const s = new Session();
    s.set('/x/file.frg', false, 'Hero');
    expect(s.name()).toBe('Hero');
    s.set('/x/file.frg', false);
    expect(s.name()).toBe('file.frg');
  });

  it('marks a dirty document in the title', () => {
    const s = new Session();
    s.set('/x/file.frg', true);
    expect(s.title()).toBe('\u2022 file.frg - FormRig');
  });
});

describe('Session dirty tracking', () => {
  it('touch marks dirty once and notifies once', () => {
    const s = new Session();
    s.set('/a.frg', false);
    const fn = vi.fn();
    s.onChange(fn);
    s.touch();
    s.touch();
    expect(s.dirty).toBe(true);
    expect(fn).toHaveBeenCalledTimes(1);
  });

  it('touch does nothing before any document is active', () => {
    const s = new Session();
    const fn = vi.fn();
    s.onChange(fn);
    s.touch();
    expect(s.dirty).toBe(false);
    expect(fn).not.toHaveBeenCalled();
  });

  it('set replaces path, name and dirty and notifies', () => {
    const s = new Session();
    const fn = vi.fn();
    s.onChange(fn);
    s.set('/a.frg', true, 'A');
    s.set(null, false);
    expect([s.path, s.docName, s.dirty, s.active]).toEqual([null, '', false, true]);
    expect(fn).toHaveBeenCalledTimes(2);
  });
});

describe('Session recent list', () => {
  it('puts the newest first and removes an older copy of the same path', () => {
    const s = new Session();
    s.remember('/a', 'model', 10);
    s.remember('/b', 'project', 10);
    s.remember('/a', 'model', 10);
    expect(s.recent()).toEqual(['/a', '/b']);
  });

  it('trims to the limit and keeps at least one', () => {
    const s = new Session();
    for (const p of ['/1', '/2', '/3', '/4']) s.remember(p, 'model', 2);
    expect(s.recent()).toEqual(['/4', '/3']);
    s.remember('/5', 'model', 0);
    expect(s.recent()).toEqual(['/5']);
  });

  it('stores the kind, base name and a whole second timestamp', () => {
    vi.useFakeTimers();
    vi.setSystemTime(new Date('2030-01-01T00:00:00.900Z'));
    const s = new Session();
    s.remember('C:\\w\\rig.frg', 'project', 5);
    const [first] = s.items();
    expect(first).toEqual({ path: 'C:\\w\\rig.frg', name: 'rig.frg', kind: 'project', time: Math.floor(Date.parse('2030-01-01T00:00:00.900Z') / 1000) });
  });

  it('notifies listeners when remembering and forgetting', () => {
    const s = new Session();
    const fn = vi.fn();
    s.onChange(fn);
    s.remember('/a', 'model', 5);
    s.forget('/a');
    s.forget();
    expect(fn).toHaveBeenCalledTimes(3);
  });

  it('forgets one path or all', () => {
    const s = new Session();
    s.remember('/a', 'model', 5);
    s.remember('/b', 'model', 5);
    s.forget('/a');
    expect(s.recent()).toEqual(['/b']);
    s.forget();
    expect(s.recent()).toEqual([]);
  });

  it('survives corrupt storage and wrong shapes', () => {
    localStorage.setItem('formrig.recent', '{oops');
    expect(new Session().items()).toEqual([]);
    localStorage.setItem('formrig.recent', JSON.stringify({ not: 'a list' }));
    expect(new Session().items()).toEqual([]);
  });

  it('repairs entries with missing fields and drops entries without a path', () => {
    localStorage.setItem('formrig.recent', JSON.stringify([{ path: '/x/a.frg' }, { name: 'nopath' }, null, 3, { path: '/y.frg', kind: 'project', time: 9, name: 'Y' }]));
    expect(new Session().items()).toEqual([
      { path: '/x/a.frg', name: 'a.frg', kind: 'model', time: 0 },
      { path: '/y.frg', name: 'Y', kind: 'project', time: 9 },
    ]);
  });
});

describe('Session outputs', () => {
  it('keeps outputs separate from the recent list', () => {
    const s = new Session();
    s.addOutput('/out/a.glb');
    expect(s.outputs().map((o) => o.path)).toEqual(['/out/a.glb']);
    expect(s.recent()).toEqual([]);
  });

  it('moves a repeated output to the front and caps the list at 100', () => {
    const s = new Session();
    for (let i = 0; i < 105; i += 1) s.addOutput(`/o/${i}`);
    expect(s.outputs()).toHaveLength(100);
    expect(s.outputs()[0].path).toBe('/o/104');
    s.addOutput('/o/50');
    expect(s.outputs()[0].path).toBe('/o/50');
    expect(s.outputs().filter((o) => o.path === '/o/50')).toHaveLength(1);
  });
});

describe('Session pull', () => {
  it('uses the engine list once it has items', async () => {
    const s = new Session();
    s.remember('/local', 'model', 5);
    recentMock.mockResolvedValue([item('/remote', 5)]);
    const fn = vi.fn();
    s.onChange(fn);
    await s.pull();
    expect(s.recent()).toEqual(['/remote']);
    expect(fn).toHaveBeenCalledTimes(1);
  });

  it('does not notify again for an identical list', async () => {
    const s = new Session();
    recentMock.mockResolvedValue([item('/remote', 5)]);
    await s.pull();
    const fn = vi.fn();
    s.onChange(fn);
    await s.pull();
    expect(fn).not.toHaveBeenCalled();
  });

  it('notifies when only a time changes', async () => {
    const s = new Session();
    recentMock.mockResolvedValue([item('/remote', 5)]);
    await s.pull();
    const fn = vi.fn();
    s.onChange(fn);
    recentMock.mockResolvedValue([item('/remote', 6)]);
    await s.pull();
    expect(fn).toHaveBeenCalledTimes(1);
  });

  it('ignores an empty first answer and keeps the local list', async () => {
    const s = new Session();
    s.remember('/local', 'model', 5);
    const fn = vi.fn();
    s.onChange(fn);
    await s.pull();
    expect(fn).not.toHaveBeenCalled();
    expect(s.recent()).toEqual(['/local']);
  });

  it('falls back to the local list when the engine list becomes empty', async () => {
    const s = new Session();
    s.remember('/local', 'model', 5);
    recentMock.mockResolvedValue([item('/remote')]);
    await s.pull();
    recentMock.mockResolvedValue([]);
    await s.pull();
    expect(s.recent()).toEqual(['/local']);
  });

  it('forget removes a path from the engine list view and from storage', async () => {
    const s = new Session();
    recentMock.mockResolvedValue([item('/r1'), item('/r2')]);
    await s.pull();
    s.forget('/r1');
    expect(s.recent()).toEqual(['/r2']);
    expect(JSON.parse(localStorage.getItem('formrig.recent') as string).map((i: { path: string }) => i.path)).toEqual(['/r2']);
  });
});
