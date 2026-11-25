import { describe, expect, it } from 'vitest';
import { th } from '@src/ui/i18n/th';
import { describeTable, pairedCounts, variantBases } from '../../_support/RF03';

describeTable({ file: 'th', locale: 'th', table: th, variants: [], script: 'thai' });

describe('Thai table', () => {
  it('translates common commands', () => {
    expect(th['Seam']).toBe('ตะเข็บ');
    expect(th['Cancel']).toBe('ยกเลิก');
    expect(th['Undo']).toBe('เลิกทำ');
  });

  it('carries no plural variant keys because Thai has a single plural category', () => {
    expect(new Intl.PluralRules('th').resolvedOptions().pluralCategories).toEqual(['other']);
    expect(variantBases(th)).toEqual([]);
  });

  it('uses the same phrase for singular and plural counts', () => {
    const pairs = pairedCounts(th);
    expect(pairs.length).toBeGreaterThan(10);
    expect(pairs.filter(([a, b]) => a !== b)).toEqual([]);
  });

  it('places the count between noun and classifier', () => {
    expect(th['{n} chain']).toBe('เชน {n} เส้น');
    expect(th['{n} errors'].startsWith('{n}')).toBe(false);
  });
});
