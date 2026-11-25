import { describe, expect, it } from 'vitest';
import { nl } from '@src/ui/i18n/nl';
import { describeTable, pairedCounts, variantBases } from '../../_support/RF03';

describeTable({ file: 'nl', locale: 'nl', table: nl, variants: [], script: 'latin' });

describe('Dutch table', () => {
  it('translates common commands', () => {
    expect(nl['Seam']).toBe('Naad');
    expect(nl['Cancel']).toBe('Annuleren');
    expect(nl['Undo']).toBe('Ongedaan maken');
  });

  it('carries no plural variant keys because Dutch has only one and other', () => {
    expect(variantBases(nl)).toEqual([]);
  });

  it('distinguishes singular and plural counted nouns', () => {
    const pairs = pairedCounts(nl);
    expect(pairs.length).toBeGreaterThan(10);
    expect(pairs.filter(([a, b]) => a === b)).toEqual([]);
  });

  it('keeps the count in front of the noun', () => {
    expect(nl['{n} chains'].startsWith('{n} ')).toBe(true);
    expect(nl['{n} errors']).toBe('{n} fouten');
  });
});
