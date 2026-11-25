import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { nl } from '@src/ui/i18n/nl';

type Table = Record<string, string>;

export type TableSpec = {
  file: string;
  locale: string;
  table: Table;
  variants: string[];
  script: 'latin' | 'cyrillic' | 'thai';
};

const here = dirname(fileURLToPath(import.meta.url));

export const sourceKeys = (file: string): string[] => {
  const text = readFileSync(resolve(here, '../../../src/ui/i18n', `${file}.ts`), 'utf8');
  return [...text.matchAll(/^ {2}("(?:[^"\\]|\\.)*"): /gm)].map((m) => JSON.parse(m[1]) as string);
};

export const placeholders = (s: string): string[] => (s.match(/\{[^{}]*\}/g) ?? []).slice().sort();

export const baseOf = (key: string): string => key.split('#')[0];

export const baseKeys = (table: Table): string[] => Object.keys(table).filter((k) => !k.includes('#'));

export const variantBases = (table: Table): string[] =>
  [...new Set(Object.keys(table).filter((k) => k.includes('#')).map(baseOf))].sort();

export const pluralize = (table: Table, locale: string, base: string, n: number): string => {
  const cat = new Intl.PluralRules(locale).select(n);
  const form = table[`${base}#${cat}`] ?? table[base];
  return form.replace('{n}', String(n));
};

const stripPlaceholders = (s: string): string => s.replace(/\{[^{}]*\}/g, '');
const scriptRe = {
  latin: /\p{Script=Latin}/u,
  cyrillic: /\p{Script=Cyrillic}/u,
  thai: /\p{Script=Thai}/u,
};
const foreignLetter = /[\p{Script=Cyrillic}\p{Script=Greek}\p{Script=Han}\p{Script=Arabic}\p{Script=Hangul}\p{Script=Hiragana}\p{Script=Katakana}\p{Script=Devanagari}]/u;

export const pairedCounts = (table: Table): Array<[string, string]> =>
  baseKeys(table)
    .filter((k) => k.startsWith('{n} ') && `${k}s` in table)
    .map((k) => [table[k], table[`${k}s`]]);

export const describeTable = (spec: TableSpec): void => {
  const { file, locale, table, variants, script } = spec;
  const entries = Object.entries(table);

  describe(`translation table ${file} invariants`, () => {
    it('declares every key once in the source file', () => {
      const keys = sourceKeys(file);
      expect(keys.length).toBe(entries.length);
      expect(new Set(keys).size).toBe(keys.length);
    });

    it('covers exactly the same base keys as the reference table', () => {
      expect(baseKeys(table).slice().sort()).toEqual(Object.keys(nl).slice().sort());
    });

    it('maps every key to a non empty trimmed string', () => {
      const bad = entries.filter(([, v]) => typeof v !== 'string' || v.length === 0 || v !== v.trim());
      expect(bad).toEqual([]);
    });

    it('keeps exactly the placeholders of the source sentence', () => {
      const bad = entries.filter(([k, v]) => placeholders(baseOf(k)).join() !== placeholders(v).join());
      expect(bad).toEqual([]);
    });

    it('keeps braces balanced in every value', () => {
      const bad = entries.filter(([, v]) => (v.match(/\{/g) ?? []).length !== (v.match(/\}/g) ?? []).length);
      expect(bad).toEqual([]);
    });

    it('holds no control characters, replacement characters or doubled spaces', () => {
      const bad = entries.filter(([, v]) => /[\u0000-\u001f\u007f\ufffd\u200b]| {2}/.test(v));
      expect(bad).toEqual([]);
    });

    it('keeps a trailing ellipsis where the source sentence has one', () => {
      const ends = (s: string): boolean => s.endsWith('...') || s.endsWith('\u2026');
      const bad = entries.filter(([k, v]) => ends(baseOf(k)) !== ends(v));
      expect(bad).toEqual([]);
    });

    it('translates the large majority of entries', () => {
      const same = entries.filter(([k, v]) => baseOf(k) === v).length;
      expect(same / entries.length).toBeLessThan(0.1);
    });

    it('writes its values in the expected script', () => {
      const lettered = entries.filter(([, v]) => /\p{L}/u.test(stripPlaceholders(v)));
      const native = lettered.filter(([, v]) => scriptRe[script].test(stripPlaceholders(v)));
      expect(native.length / lettered.length).toBeGreaterThan(0.95);
      if (script === 'latin') {
        expect(lettered.filter(([, v]) => foreignLetter.test(stripPlaceholders(v)))).toEqual([]);
      }
    });

    it('uses only plural suffixes the locale defines', () => {
      const cats = new Intl.PluralRules(locale).resolvedOptions().pluralCategories as string[];
      const suffixes = [...new Set(Object.keys(table).filter((k) => k.includes('#')).map((k) => k.split('#')[1]))].sort();
      expect(suffixes).toEqual(variants.slice().sort());
      for (const s of suffixes) {
        expect(cats).toContain(s);
        expect(s).not.toBe('one');
      }
    });

    it('attaches plural variants only to counted keys that exist', () => {
      const bad = Object.keys(table)
        .filter((k) => k.includes('#'))
        .filter((k) => k.split('#').length !== 2 || !(baseOf(k) in table) || !baseOf(k).includes('{n}'));
      expect(bad).toEqual([]);
    });

    it('gives every pluralised key the full set of variants', () => {
      for (const base of variantBases(table)) {
        for (const v of variants) expect(table[`${base}#${v}`], `${base}#${v}`).toBeTypeOf('string');
      }
    });

    it('renders a count in every pluralised key for counts across the plural range', () => {
      const counts = [0, 1, 2, 3, 4, 5, 11, 12, 14, 21, 22, 25, 101, 112, 1000];
      for (const base of variantBases(table)) {
        for (const n of counts) {
          const out = pluralize(table, locale, base, n);
          expect(out).toContain(String(n));
          expect(out).not.toContain('{n}');
        }
      }
    });
  });
};
