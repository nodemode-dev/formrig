import { beforeEach, describe, expect, it, vi } from 'vitest';

type Mod = typeof import('@src/ui/prefs');

async function load(stored?: unknown, raw?: string): Promise<Mod> {
  localStorage.clear();
  if (raw !== undefined) localStorage.setItem('formrig.prefs', raw);
  else if (stored !== undefined) localStorage.setItem('formrig.prefs', JSON.stringify(stored));
  vi.resetModules();
  return (await import('@src/ui/prefs')) as Mod;
}

beforeEach(() => {
  localStorage.clear();
});

describe('loadPrefs defaults', () => {
  it('returns the defaults when nothing is stored', async () => {
    const p = await load();
    const prefs = p.loadPrefs();
    expect(prefs).toEqual(p.DEFAULT_PREFS);
    expect(prefs.language).toBe('en');
    expect(prefs.dialogValues).toEqual({});
    expect(prefs.shortcuts).toEqual({});
    expect(prefs.shortcutSets).toEqual({});
  });

  it('falls back to defaults on corrupt JSON', async () => {
    const p = await load(undefined, '{not json');
    expect(p.loadPrefs()).toEqual(p.DEFAULT_PREFS);
  });

  it('falls back to defaults when the stored value is not an object', async () => {
    for (const raw of ['[1,2]', '"text"', '12', 'null', 'true']) {
      const p = await load(undefined, raw);
      expect(p.loadPrefs()).toEqual(p.DEFAULT_PREFS);
    }
  });

  it('returns the same object on every call', async () => {
    const p = await load();
    expect(p.loadPrefs()).toBe(p.loadPrefs());
  });
});

describe('loadPrefs validation', () => {
  it('keeps valid stored values', async () => {
    const p = await load({ language: 'fr', recentFileCount: 25, uiFontSize: 'large', antialias: 2, useGpu: false, themeDark: 'midnight' });
    const prefs = p.loadPrefs();
    expect(prefs.language).toBe('fr');
    expect(prefs.recentFileCount).toBe(25);
    expect(prefs.uiFontSize).toBe('large');
    expect(prefs.antialias).toBe(2);
    expect(prefs.useGpu).toBe(false);
    expect(prefs.themeDark).toBe('midnight');
  });

  it('replaces values outside an allowed list with the default', async () => {
    const p = await load({ language: 'xx', uiFontSize: 'huge', antialias: 3, maxInfluences: 6, renderer: 'metal', exportProfile: 'blender' });
    const prefs = p.loadPrefs();
    expect(prefs.language).toBe('en');
    expect(prefs.uiFontSize).toBe('normal');
    expect(prefs.antialias).toBe(4);
    expect(prefs.maxInfluences).toBe(4);
    expect(prefs.renderer).toBe('auto');
    expect(prefs.exportProfile).toBe('generic');
  });

  it('clamps numbers into their range', async () => {
    const p = await load({ recentFileCount: 500, noticeSeconds: -3, workerThreads: 17 });
    const prefs = p.loadPrefs();
    expect(prefs.recentFileCount).toBe(40);
    expect(prefs.noticeSeconds).toBe(0);
    expect(prefs.workerThreads).toBe(16);
  });

  it('uses the default for numbers that are not finite or not numbers', async () => {
    const p = await load({ recentFileCount: '12', noticeSeconds: null, workerThreads: [3] });
    const prefs = p.loadPrefs();
    expect(prefs.recentFileCount).toBe(10);
    expect(prefs.noticeSeconds).toBe(0);
    expect(prefs.workerThreads).toBe(0);
  });

  it('accepts only real booleans for flags', async () => {
    const p = await load({ autoShowHome: 'false', animations: 0, homeOnLastClose: 1, localOnly: false });
    const prefs = p.loadPrefs();
    expect(prefs.autoShowHome).toBe(true);
    expect(prefs.animations).toBe(true);
    expect(prefs.homeOnLastClose).toBe(false);
    expect(prefs.localOnly).toBe(false);
  });

  it('truncates long text and rejects non text', async () => {
    const p = await load({ modelFolder: 'a'.repeat(900), themeLight: 'b'.repeat(100), themeDark: 5 });
    const prefs = p.loadPrefs();
    expect(prefs.modelFolder).toHaveLength(400);
    expect(prefs.themeLight).toHaveLength(60);
    expect(prefs.themeDark).toBe('studio');
  });

  it('keeps only strings in the favourite themes list and caps its length', async () => {
    const many = Array.from({ length: 260 }, (_, i) => `t${i}`);
    const p = await load({ favouriteThemes: ['a', 3, null, 'b', ...many] });
    const prefs = p.loadPrefs();
    expect(prefs.favouriteThemes.slice(0, 2)).toEqual(['a', 'b']);
    expect(prefs.favouriteThemes).toHaveLength(200);
  });

  it('uses an empty list when favourite themes is not an array', async () => {
    const p = await load({ favouriteThemes: 'a,b' });
    expect(p.loadPrefs().favouriteThemes).toEqual([]);
  });

  it('keeps only string and boolean dialog values', async () => {
    const p = await load({ dialogValues: { Export: { name: 'x', open: true, count: 3, nested: { a: 1 }, none: null }, Bad: 'nope', Also: [1] } });
    expect(p.loadPrefs().dialogValues).toEqual({ Export: { name: 'x', open: true } });
  });

  it('keeps only string keys in shortcut bindings', async () => {
    const p = await load({ shortcuts: { 'file.save': ['Mod+S', 5, 'Mod+Shift+S'], 'edit.undo': 'Mod+Z', 'edit.redo': [] } });
    expect(p.loadPrefs().shortcuts).toEqual({ 'file.save': ['Mod+S', 'Mod+Shift+S'], 'edit.redo': [] });
  });

  it('cleans every named shortcut set', async () => {
    const p = await load({ shortcutSets: { Mine: { a: ['X', 1] }, Other: 'bad', Third: { b: 'Y' } } });
    expect(p.loadPrefs().shortcutSets).toEqual({ Mine: { a: ['X'] }, Other: {}, Third: {} });
  });

  it('ignores unknown stored fields', async () => {
    const p = await load({ surprise: 1 });
    expect(Object.keys(p.loadPrefs())).not.toContain('surprise');
  });
});

describe('updatePrefs', () => {
  it('merges the patch, persists it and returns the new prefs', async () => {
    const p = await load({ language: 'de' });
    const next = p.updatePrefs({ useGpu: false });
    expect(next.useGpu).toBe(false);
    expect(next.language).toBe('de');
    expect(p.loadPrefs()).toBe(next);
    const stored = JSON.parse(localStorage.getItem('formrig.prefs') as string);
    expect(stored.useGpu).toBe(false);
    expect(stored.language).toBe('de');
  });

  it('announces which keys changed', async () => {
    const p = await load();
    const seen: string[][] = [];
    document.addEventListener(p.PREFS_EVENT, (e) => seen.push((e as CustomEvent<{ keys: string[] }>).detail.keys), { once: true });
    p.updatePrefs({ animations: false, themeLight: 'sand' });
    expect(seen).toEqual([['animations', 'themeLight']]);
  });

  it('survives a reload through storage', async () => {
    const p = await load();
    p.updatePrefs({ recentFileCount: 3, shortcuts: { 'file.save': ['Mod+S'] } });
    const stored = localStorage.getItem('formrig.prefs') as string;
    const again = await load(undefined, stored);
    expect(again.loadPrefs().recentFileCount).toBe(3);
    expect(again.loadPrefs().shortcuts).toEqual({ 'file.save': ['Mod+S'] });
  });

  it('keeps working in memory when storage refuses writes', async () => {
    const p = await load();
    const refuse = vi.spyOn(localStorage, 'setItem').mockImplementation(() => { throw new Error('full'); });
    try {
      const next = p.updatePrefs({ animations: false });
      expect(next.animations).toBe(false);
      expect(p.loadPrefs().animations).toBe(false);
    } finally {
      refuse.mockRestore();
    }
  });
});

describe('resetPrefs', () => {
  it('removes formrig keys and the theme key but keeps unrelated keys', async () => {
    const p = await load({ language: 'de' });
    localStorage.setItem('formrig.keys', '{}');
    localStorage.setItem('nodemode_ui_settings', '{}');
    localStorage.setItem('other.app', 'keep');
    p.resetPrefs();
    expect(localStorage.getItem('formrig.prefs')).toBeNull();
    expect(localStorage.getItem('formrig.keys')).toBeNull();
    expect(localStorage.getItem('nodemode_ui_settings')).toBeNull();
    expect(localStorage.getItem('other.app')).toBe('keep');
  });

  it('makes the next load read storage again', async () => {
    const p = await load({ language: 'de' });
    expect(p.loadPrefs().language).toBe('de');
    p.resetPrefs();
    expect(p.loadPrefs().language).toBe('en');
  });
});

describe('savePrefs', () => {
  it('stores what it is given and returns it from loadPrefs', async () => {
    const p = await load();
    const custom = { ...p.DEFAULT_PREFS, modelFolder: '/models' };
    p.savePrefs(custom);
    expect(p.loadPrefs()).toBe(custom);
    expect(JSON.parse(localStorage.getItem('formrig.prefs') as string).modelFolder).toBe('/models');
  });
});
