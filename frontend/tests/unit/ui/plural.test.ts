import { describe, expect, it } from 'vitest';
import { REQUIRED, pluralCategory } from '@src/ui/plural';

describe('pluralCategory', () => {
  it('uses only the other form for languages without plurals', () => {
    for (const lang of ['ja', 'ko', 'zh-CN', 'zh-TW', 'id', 'th', 'vi']) {
      for (const n of [0, 1, 2, 5, 21, 100]) expect(pluralCategory(lang, n)).toBe('other');
    }
  });

  it('splits one from other for English style languages', () => {
    for (const lang of ['en', 'de', 'nl', 'fi', 'sv', 'el', 'hu', 'nb', 'tr', 'da']) {
      expect(pluralCategory(lang, 1)).toBe('one');
      expect(pluralCategory(lang, 0)).toBe('other');
      expect(pluralCategory(lang, 2)).toBe('other');
      expect(pluralCategory(lang, 11)).toBe('other');
    }
  });

  it('treats negative counts like their absolute value', () => {
    expect(pluralCategory('en', -1)).toBe('one');
    expect(pluralCategory('ru', -21)).toBe('one');
    expect(pluralCategory('pl', -3)).toBe('few');
  });

  it('truncates fractional counts before choosing a form', () => {
    expect(pluralCategory('en', 1.9)).toBe('one');
    expect(pluralCategory('ru', 2.99)).toBe('few');
    expect(pluralCategory('en', 0.5)).toBe('other');
  });

  it('follows the Russian and Ukrainian rules', () => {
    for (const lang of ['ru', 'uk']) {
      expect(pluralCategory(lang, 1)).toBe('one');
      expect(pluralCategory(lang, 21)).toBe('one');
      expect(pluralCategory(lang, 101)).toBe('one');
      expect(pluralCategory(lang, 11)).toBe('many');
      expect(pluralCategory(lang, 111)).toBe('many');
      expect(pluralCategory(lang, 2)).toBe('few');
      expect(pluralCategory(lang, 4)).toBe('few');
      expect(pluralCategory(lang, 22)).toBe('few');
      expect(pluralCategory(lang, 12)).toBe('many');
      expect(pluralCategory(lang, 14)).toBe('many');
      expect(pluralCategory(lang, 0)).toBe('many');
      expect(pluralCategory(lang, 5)).toBe('many');
      expect(pluralCategory(lang, 20)).toBe('many');
    }
  });

  it('uses other instead of many for Serbian Latin', () => {
    expect(pluralCategory('sr-Latn', 1)).toBe('one');
    expect(pluralCategory('sr-Latn', 21)).toBe('one');
    expect(pluralCategory('sr-Latn', 3)).toBe('few');
    expect(pluralCategory('sr-Latn', 11)).toBe('other');
    expect(pluralCategory('sr-Latn', 0)).toBe('other');
  });

  it('follows the Polish rules', () => {
    expect(pluralCategory('pl', 1)).toBe('one');
    expect(pluralCategory('pl', 21)).toBe('many');
    expect(pluralCategory('pl', 2)).toBe('few');
    expect(pluralCategory('pl', 22)).toBe('few');
    expect(pluralCategory('pl', 12)).toBe('many');
    expect(pluralCategory('pl', 0)).toBe('many');
    expect(pluralCategory('pl', 5)).toBe('many');
  });

  it('follows the Czech rules', () => {
    expect(pluralCategory('cs', 1)).toBe('one');
    expect(pluralCategory('cs', 2)).toBe('few');
    expect(pluralCategory('cs', 4)).toBe('few');
    expect(pluralCategory('cs', 5)).toBe('other');
    expect(pluralCategory('cs', 0)).toBe('other');
  });

  it('follows the Arabic rules', () => {
    expect(pluralCategory('ar', 0)).toBe('zero');
    expect(pluralCategory('ar', 1)).toBe('one');
    expect(pluralCategory('ar', 2)).toBe('two');
    expect(pluralCategory('ar', 3)).toBe('few');
    expect(pluralCategory('ar', 10)).toBe('few');
    expect(pluralCategory('ar', 11)).toBe('many');
    expect(pluralCategory('ar', 99)).toBe('many');
    expect(pluralCategory('ar', 100)).toBe('other');
    expect(pluralCategory('ar', 102)).toBe('other');
    expect(pluralCategory('ar', 103)).toBe('few');
  });

  it('counts zero as one for French, Brazilian Portuguese and Hindi', () => {
    for (const lang of ['fr', 'fr-CA', 'pt-BR', 'hi']) {
      expect(pluralCategory(lang, 0)).toBe('one');
      expect(pluralCategory(lang, 1)).toBe('one');
      expect(pluralCategory(lang, 2)).toBe('other');
    }
  });

  it('uses many for exact millions in Romance languages', () => {
    for (const lang of ['es', 'es-MX', 'fr', 'fr-CA', 'it', 'pt-BR']) {
      expect(pluralCategory(lang, 1_000_000)).toBe('many');
      expect(pluralCategory(lang, 3_000_000)).toBe('many');
      expect(pluralCategory(lang, 1_000_001)).toBe('other');
      expect(pluralCategory(lang, 999_999)).toBe('other');
    }
  });

  it('keeps zero as other for Spanish and Italian', () => {
    expect(pluralCategory('es', 0)).toBe('other');
    expect(pluralCategory('it', 0)).toBe('other');
    expect(pluralCategory('es', 1)).toBe('one');
  });

  it('does not use many for millions in English', () => {
    expect(pluralCategory('en', 1_000_000)).toBe('other');
  });

  it('falls back to other for unknown languages', () => {
    expect(pluralCategory('xx', 1)).toBe('other');
    expect(pluralCategory('', 0)).toBe('other');
  });
});

describe('REQUIRED', () => {
  it('lists every category pluralCategory can produce for the language', () => {
    for (const [lang, cats] of Object.entries(REQUIRED)) {
      for (let n = 0; n < 1200; n++) expect(cats).toContain(pluralCategory(lang, n));
    }
  });
});
