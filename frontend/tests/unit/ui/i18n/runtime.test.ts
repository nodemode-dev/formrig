import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fi } from '@src/ui/i18n/fi';
import { fr } from '@src/ui/i18n/fr';
import { frCA } from '@src/ui/i18n/fr-CA';
import { hi } from '@src/ui/i18n/hi';
import { hu } from '@src/ui/i18n/hu';
import { id } from '@src/ui/i18n/id';
import { it as itTable } from '@src/ui/i18n/it';
import { ja } from '@src/ui/i18n/ja';
import { ko } from '@src/ui/i18n/ko';
import { nb } from '@src/ui/i18n/nb';
import type { Lang } from '@src/ui/i18n/langs';

type I18n = typeof import('@src/ui/i18n');

const fresh = async (saved?: Lang): Promise<I18n> => {
  vi.resetModules();
  localStorage.clear();
  if (saved) localStorage.setItem('formrig.prefs', JSON.stringify({ language: saved }));
  return import('@src/ui/i18n');
};

const TABLES: ReadonlyArray<readonly [Lang, Record<string, string>]> = [
  ['fi', fi], ['fr', fr], ['hi', hi], ['hu', hu], ['id', id], ['it', itTable], ['ja', ja], ['ko', ko], ['nb', nb],
];

const fmt = (lang: string, n: number): string => new Intl.NumberFormat(lang).format(n);

beforeEach(() => {
  document.documentElement.lang = 'en';
  document.documentElement.dir = 'ltr';
});

describe('loading each table through the language switch', () => {
  for (const [code, table] of TABLES) {
    it(`switches to ${code} and translates its entries`, async () => {
      const i = await fresh();
      await i.setLanguage(code);
      expect(i.language()).toBe(code);
      expect(document.documentElement.lang).toBe(code);
      expect(document.documentElement.dir).toBe('ltr');
      const keys = Object.keys(table);
      for (const k of [keys[0], keys[Math.floor(keys.length / 2)], keys[keys.length - 1]]) expect(i.t(k)).toBe(table[k]);
      expect(i.t('A sentence no table contains 12345')).toBe('A sentence no table contains 12345');
    });
  }

  it('starts in the saved language without notifying listeners', async () => {
    const i = await fresh('ko');
    const heard = vi.fn();
    i.onLanguage(heard);
    await i.startLanguage();
    expect(i.language()).toBe('ko');
    expect(i.t('Seam')).toBe(ko.Seam);
    expect(heard).not.toHaveBeenCalled();
  });

  it('notifies listeners once per real change and not after unsubscribing', async () => {
    const i = await fresh();
    const heard = vi.fn();
    const off = i.onLanguage(heard);
    await i.setLanguage('it');
    await i.setLanguage('it');
    expect(heard).toHaveBeenCalledTimes(1);
    off();
    await i.setLanguage('nb');
    expect(heard).toHaveBeenCalledTimes(1);
    expect(i.t('Seam')).toBe(nb.Seam);
  });

  it('keeps the last requested language when two switches overlap', async () => {
    const i = await fresh();
    const a = i.setLanguage('ja');
    const b = i.setLanguage('hu');
    await Promise.all([a, b]);
    expect(i.language()).toBe('hu');
    expect(i.t('Seam')).toBe(hu.Seam);
  });

  it('returns to the English text after switching back', async () => {
    const i = await fresh();
    await i.setLanguage('fi');
    expect(i.t('Seam')).toBe(fi.Seam);
    await i.setLanguage('en');
    expect(i.t('Seam')).toBe('Seam');
  });
});

describe('trailing punctuation', () => {
  it('appends an ellipsis or colon to the translated base text', async () => {
    const i = await fresh();
    await i.setLanguage('fr');
    expect(i.t('Seam...')).toBe(`${fr.Seam}...`);
    expect(i.t('Seam:')).toBe(`${fr.Seam}:`);
  });

  it('uses the full entry for keys that carry their own ellipsis', async () => {
    const i = await fresh();
    await i.setLanguage('ja');
    for (const k of Object.keys(ja).filter((x) => x.endsWith('...'))) expect(i.t(k)).toBe(ja[k]);
  });

  it('leaves a double colon untouched when the text is unknown', async () => {
    const i = await fresh();
    await i.setLanguage('it');
    expect(i.t('Seam::')).toBe('Seam::');
  });
});

describe('the Canadian French overlay', () => {
  it('only overrides keys the French table already has', () => {
    const extra = Object.keys(frCA).filter((k) => !(k in fr));
    expect(extra).toEqual([]);
    expect(Object.keys(frCA).length).toBeGreaterThan(0);
  });

  it('keeps every overlay value non-empty and trimmed', () => {
    for (const v of Object.values(frCA)) {
      expect(v.trim()).toBe(v);
      expect(v.length).toBeGreaterThan(0);
    }
  });

  it('prefers its own entries and falls back to French for the rest', async () => {
    const i = await fresh();
    await i.setLanguage('fr-CA');
    expect(i.language()).toBe('fr-CA');
    for (const k of Object.keys(frCA)) expect(i.t(k)).toBe(frCA[k]);
    expect(i.t('Seam')).toBe(fr.Seam);
    expect(i.t('Free Seam...')).toBe(`${fr['Free Seam']}...`);
    expect(i.t('Keyboard Shortcuts:')).toBe(`${frCA['Keyboard Shortcuts']}:`);
  });
});

describe('counted phrases', () => {
  const ONE = '{n} joint';
  const OTHER = '{n} joints';

  it('uses the singular form for zero and one in French and Hindi', async () => {
    for (const [code, table] of [['fr', fr], ['hi', hi]] as const) {
      const i = await fresh();
      await i.setLanguage(code);
      expect(i.tn(0, ONE, OTHER)).toBe(table[ONE].split('{n}').join(fmt(code, 0)));
      expect(i.tn(1, ONE, OTHER)).toBe(table[ONE].split('{n}').join(fmt(code, 1)));
      expect(i.tn(2, ONE, OTHER)).toBe(table[OTHER].split('{n}').join(fmt(code, 2)));
    }
  });

  it('uses the plural form for zero in Finnish, Hungarian, Norwegian and Italian', async () => {
    for (const [code, table] of [['fi', fi], ['hu', hu], ['nb', nb], ['it', itTable]] as const) {
      const i = await fresh();
      await i.setLanguage(code);
      expect(i.tn(0, ONE, OTHER)).toBe(table[OTHER].split('{n}').join(fmt(code, 0)));
      expect(i.tn(1, ONE, OTHER)).toBe(table[ONE].split('{n}').join(fmt(code, 1)));
    }
  });

  it('uses one form for every count in languages without plurals', async () => {
    for (const [code, table] of [['ja', ja], ['ko', ko], ['id', id]] as const) {
      const i = await fresh();
      await i.setLanguage(code);
      expect(i.tn(1, ONE, OTHER)).toBe(table[OTHER].split('{n}').join(fmt(code, 1)));
      expect(i.tn(7, ONE, OTHER)).toBe(table[OTHER].split('{n}').join(fmt(code, 7)));
    }
  });

  it('formats large counts with the language number grouping', async () => {
    const i = await fresh();
    await i.setLanguage('fr');
    const shown = i.tn(1234567, ONE, OTHER);
    expect(shown).toBe(fr[OTHER].split('{n}').join(fmt('fr', 1234567)));
    expect(shown).not.toContain('1234567');
  });

  it('falls back to the plural entry for an exact million in French', async () => {
    const i = await fresh();
    await i.setLanguage('fr');
    expect(i.tn(2_000_000, ONE, OTHER)).toBe(fr[OTHER].split('{n}').join(fmt('fr', 2_000_000)));
  });

  it('has both forms of every counted phrase pair the tables share', () => {
    for (const [, table] of [['fr', fr], ['ja', ja]] as const) {
      for (const k of Object.keys(table).filter((x) => x.includes('{n}'))) expect(table[k]).toContain('{n}');
    }
    for (const pair of [['{n} joint', '{n} joints'], ['{n} vertex', '{n} vertices'], ['{n} landmark', '{n} landmarks']]) {
      for (const table of [fi, fr, hi, hu, id, itTable, ja, ko, nb]) for (const k of pair) expect(table[k]).toContain('{n}');
    }
  });
});
