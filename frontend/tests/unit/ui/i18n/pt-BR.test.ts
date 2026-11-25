import { describe, expect, it } from 'vitest';
import { ptBR } from '@src/ui/i18n/pt-BR';
import { describeTable, pairedCounts, variantBases } from '../../_support/RF03';

describeTable({ file: 'pt-BR', locale: 'pt-BR', table: ptBR, variants: [], script: 'latin' });

describe('Brazilian Portuguese table', () => {
  it('translates common commands', () => {
    expect(ptBR['Seam']).toBe('Costura');
    expect(ptBR['Cancel']).toBe('Cancelar');
    expect(ptBR['Undo']).toBe('Desfazer');
  });

  it('carries no plural variant keys', () => {
    expect(variantBases(ptBR)).toEqual([]);
  });

  it('distinguishes singular and plural counted nouns', () => {
    const pairs = pairedCounts(ptBR);
    expect(pairs.length).toBeGreaterThan(10);
    expect(pairs.filter(([a, b]) => a === b)).toEqual([]);
  });

  it('renders counted phrases with the plural noun', () => {
    expect(ptBR['{n} chain']).toBe('{n} cadeia');
    expect(ptBR['{n} chains']).toBe('{n} cadeias');
  });
});
