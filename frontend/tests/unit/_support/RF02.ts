import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

export type Table = Record<string, string>;

export const I18N_DIR = resolve(dirname(fileURLToPath(import.meta.url)), '../../../src/ui/i18n');

export function sourceKeys(code: string): string[] {
  const text = readFileSync(resolve(I18N_DIR, `${code}.ts`), 'utf-8');
  const keys: string[] = [];
  for (const line of text.split('\n')) {
    const m = /^\s*("(?:[^"\\]|\\.)*")\s*:/.exec(line);
    if (m) keys.push(JSON.parse(m[1]) as string);
  }
  return keys;
}

export const placeholders = (s: string): string[] => (s.match(/\{[^{}]*\}/g) ?? []).sort();

const KEPT_EXCEPTIONS = new Set(['AI', 'OK']);
export const acronyms = (s: string): string[] =>
  [...new Set(s.match(/\b[A-Z][A-Z0-9]+\b/g) ?? [])].filter((a) => !KEPT_EXCEPTIONS.has(a));

export interface TableOptions {
  script?: RegExp;
  maxUntranslated: number;
}

export function tableInvariants(code: string, table: Table, reference: Table, opts: TableOptions): void {
  describe(`the ${code} table`, () => {
    const entries = Object.entries(table);

    it('declares every key exactly once in its source', () => {
      const keys = sourceKeys(code);
      const dupes = keys.filter((k, i) => keys.indexOf(k) !== i);
      expect(dupes).toEqual([]);
      expect(keys.length).toBe(entries.length);
    });

    it('has exactly the same keys as the reference table', () => {
      const mine = new Set(Object.keys(table));
      const ref = new Set(Object.keys(reference));
      expect([...ref].filter((k) => !mine.has(k))).toEqual([]);
      expect([...mine].filter((k) => !ref.has(k))).toEqual([]);
    });

    it('maps every key to a non-empty trimmed string', () => {
      const bad = entries.filter(([k, v]) => !k.trim() || typeof v !== 'string' || !v.trim() || v !== v.trim() || /\s{2,}/.test(v));
      expect(bad).toEqual([]);
    });

    it('keeps every placeholder of the key and adds none', () => {
      const bad = entries.filter(([k, v]) => placeholders(k).join() !== placeholders(v).join());
      expect(bad).toEqual([]);
    });

    it('keeps the trailing ellipsis on keys that end with one', () => {
      const bad = entries.filter(([k, v]) => k.endsWith('...') && !/(\.\.\.|\u2026)$/.test(v));
      expect(bad).toEqual([]);
    });

    it('never ends a value with an ellipsis the key does not have', () => {
      const bad = entries.filter(([k, v]) => !k.endsWith('...') && /(\.\.\.|\u2026)$/.test(v));
      expect(bad).toEqual([]);
    });

    it('keeps technical acronyms and product names untranslated', () => {
      const bad = entries.filter(([k, v]) => acronyms(k).some((a) => !v.includes(a)) || (k.includes('Claude') && !v.includes('Claude')));
      expect(bad).toEqual([]);
    });

    it('contains no markup, line breaks or em dashes', () => {
      const bad = entries.filter(([, v]) => /[<>\n\r\u2014]/.test(v));
      expect(bad).toEqual([]);
    });

    it('translates almost every entry rather than echoing the English', () => {
      const same = entries.filter(([k, v]) => k === v).length;
      expect(same / entries.length).toBeLessThan(opts.maxUntranslated);
    });

    if (opts.script) {
      const script = opts.script;
      it('writes nearly every value in the expected script', () => {
        const hits = entries.filter(([, v]) => script.test(v)).length;
        expect(hits / entries.length).toBeGreaterThan(0.95);
      });
    }
  });
}
