import { describe, expect, it } from 'vitest';
import { srLatn } from '@src/ui/i18n/sr-Latn';
import { pl } from '@src/ui/i18n/pl';
import { describeTable, pairedCounts, pluralize, variantBases } from '../../_support/RF03';

describeTable({ file: 'sr-Latn', locale: 'sr-Latn', table: srLatn, variants: ['few', 'other'], script: 'latin' });

describe('Serbian Latin table', () => {
  it('translates common commands', () => {
    expect(srLatn['Seam']).toBe('Šav');
    expect(srLatn['Cancel']).toBe('Otkaži');
    expect(srLatn['Undo']).toBe('Poništi');
  });

  it('pluralises the same forty-one counted keys as the other tables with plural forms', () => {
    expect(variantBases(srLatn)).toHaveLength(41);
    expect(variantBases(srLatn)).toEqual(variantBases(pl));
  });

  it('picks the few form for counts ending in two to four outside the teens', () => {
    for (const n of [2, 3, 4, 22, 23, 24, 102]) {
      expect(pluralize(srLatn, 'sr-Latn', '{n} chains', n)).toBe('{n} lanca'.replace('{n}', String(n)));
    }
  });

  it('picks the other form for five and above and for the teens', () => {
    for (const n of [5, 6, 11, 12, 13, 14, 15, 25, 112]) {
      expect(pluralize(srLatn, 'sr-Latn', '{n} chains', n)).toBe('{n} lanaca'.replace('{n}', String(n)));
    }
  });

  it('keeps the other form as the plain plural fallback', () => {
    const bad = variantBases(srLatn).filter((b) => srLatn[b] !== srLatn[`${b}#other`]);
    expect(bad).toEqual([]);
  });

  it('gives most pluralised keys a few form that differs from the other form', () => {
    const differ = variantBases(srLatn).filter((b) => srLatn[`${b}#few`] !== srLatn[`${b}#other`]);
    expect(differ.length).toBeGreaterThanOrEqual(30);
  });

  it('distinguishes singular and plural counted nouns', () => {
    const pairs = pairedCounts(srLatn);
    expect(pairs.length).toBeGreaterThan(10);
    expect(pairs.filter(([a, b]) => a !== b).length).toBeGreaterThan(pairs.length / 2);
  });
});
