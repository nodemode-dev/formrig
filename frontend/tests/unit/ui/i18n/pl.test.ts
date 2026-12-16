import { describe, expect, it } from 'vitest';
import { pl } from '@src/ui/i18n/pl';
import { ru } from '@src/ui/i18n/ru';
import { describeTable, pairedCounts, pluralize, variantBases } from '../../_support/RF03';

describeTable({ file: 'pl', locale: 'pl', table: pl, variants: ['few', 'many'], script: 'latin' });

describe('Polish table', () => {
  it('translates common commands', () => {
    expect(pl['Seam']).toBe('Szew');
    expect(pl['Cancel']).toBe('Anuluj');
    expect(pl['Undo']).toBe('Cofnij');
  });

  it('pluralises the same forty-one counted keys as the other tables with plural forms', () => {
    expect(variantBases(pl)).toHaveLength(41);
    expect(variantBases(pl)).toEqual(variantBases(ru));
  });

  it('picks the few form for counts ending in two to four outside the teens', () => {
    for (const n of [2, 3, 4, 22, 23, 24, 102]) {
      expect(pluralize(pl, 'pl', '{n} chains', n)).toBe('{n} łańcuchy'.replace('{n}', String(n)));
    }
  });

  it('picks the many form for five and above and for the teens', () => {
    for (const n of [5, 6, 11, 12, 13, 14, 15, 25, 112]) {
      expect(pluralize(pl, 'pl', '{n} chains', n)).toBe('{n} łańcuchów'.replace('{n}', String(n)));
    }
  });

  it('keeps the many form as the plain plural fallback', () => {
    const bad = variantBases(pl).filter((b) => pl[b] !== pl[`${b}#many`]);
    expect(bad).toEqual([]);
  });

  it('gives most pluralised keys a few form that differs from the many form', () => {
    const differ = variantBases(pl).filter((b) => pl[`${b}#few`] !== pl[`${b}#many`]);
    expect(differ.length).toBeGreaterThanOrEqual(30);
  });

  it('distinguishes singular and plural counted nouns', () => {
    const pairs = pairedCounts(pl);
    expect(pairs.length).toBeGreaterThan(10);
    expect(pairs.filter(([a, b]) => a !== b).length).toBeGreaterThan(pairs.length / 2);
  });
});
