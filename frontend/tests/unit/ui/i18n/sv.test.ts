import { describe, expect, it } from 'vitest';
import { sv } from '@src/ui/i18n/sv';
import { describeTable, pairedCounts, variantBases } from '../../_support/RF03';

describeTable({ file: 'sv', locale: 'sv', table: sv, variants: [], script: 'latin' });

describe('Swedish table', () => {
  it('translates common commands', () => {
    expect(sv['Seam']).toBe('Söm');
    expect(sv['Cancel']).toBe('Avbryt');
    expect(sv['Undo']).toBe('Ångra');
  });

  it('carries no plural variant keys', () => {
    expect(variantBases(sv)).toEqual([]);
  });

  it('distinguishes most singular and plural counted nouns', () => {
    const pairs = pairedCounts(sv);
    expect(pairs.filter(([a, b]) => a !== b).length).toBeGreaterThan(pairs.length / 2);
    expect(sv['{n} chain']).toBe('{n} kedja');
    expect(sv['{n} chains']).toBe('{n} kedjor');
  });
});
