import { describe, expect, it } from 'vitest';
import { tr } from '@src/ui/i18n/tr';
import { describeTable, pairedCounts, variantBases } from '../../_support/RF03';

describeTable({ file: 'tr', locale: 'tr', table: tr, variants: [], script: 'latin' });

describe('Turkish table', () => {
  it('translates common commands', () => {
    expect(tr['Seam']).toBe('Dikiş');
    expect(tr['Cancel']).toBe('İptal');
    expect(tr['Undo']).toBe('Geri Al');
  });

  it('carries no plural variant keys', () => {
    expect(variantBases(tr)).toEqual([]);
  });

  it('keeps the noun singular after a numeral in every counted pair', () => {
    const pairs = pairedCounts(tr);
    expect(pairs.length).toBeGreaterThan(10);
    expect(pairs.filter(([a, b]) => a !== b)).toEqual([]);
    expect(tr['{n} errors']).toBe('{n} hata');
  });
});
