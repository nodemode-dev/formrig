import { describe, expect, it } from 'vitest';
import { ru } from '@src/ui/i18n/ru';
import { pl } from '@src/ui/i18n/pl';
import { describeTable, pairedCounts, pluralize, variantBases } from '../../_support/RF03';

describeTable({ file: 'ru', locale: 'ru', table: ru, variants: ['few', 'many'], script: 'cyrillic' });

describe('Russian table', () => {
  it('translates common commands', () => {
    expect(ru['Seam']).toBe('Шов');
    expect(ru['Cancel']).toBe('Отмена');
    expect(ru['Undo']).toBe('Отменить');
  });

  it('pluralises the same forty-one counted keys as the other tables with plural forms', () => {
    expect(variantBases(ru)).toHaveLength(41);
    expect(variantBases(ru)).toEqual(variantBases(pl));
  });

  it('picks the few form for counts ending in two to four outside the teens', () => {
    for (const n of [2, 3, 4, 22, 23, 24, 102]) {
      expect(pluralize(ru, 'ru', '{n} chains', n)).toBe('{n} цепочки'.replace('{n}', String(n)));
    }
  });

  it('picks the many form for five and above and for the teens', () => {
    for (const n of [5, 6, 11, 12, 13, 14, 15, 25, 112]) {
      expect(pluralize(ru, 'ru', '{n} chains', n)).toBe('{n} цепочек'.replace('{n}', String(n)));
    }
  });

  it('keeps the many form as the plain plural fallback', () => {
    const bad = variantBases(ru).filter((b) => ru[b] !== ru[`${b}#many`]);
    expect(bad).toEqual([]);
  });

  it('gives most pluralised keys a few form that differs from the many form', () => {
    const differ = variantBases(ru).filter((b) => ru[`${b}#few`] !== ru[`${b}#many`]);
    expect(differ.length).toBeGreaterThanOrEqual(30);
  });

  it('distinguishes singular and plural counted nouns', () => {
    const pairs = pairedCounts(ru);
    expect(pairs.length).toBeGreaterThan(10);
    expect(pairs.filter(([a, b]) => a !== b).length).toBeGreaterThan(pairs.length / 2);
  });
});
