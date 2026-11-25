import { existsSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';
import { LANG_CODES, LANG_NAMES, LANG_PARENT, RTL_LANGS, isLang } from '@src/ui/i18n/langs';
import { I18N_DIR } from '../../_support/RF02';

describe('language codes', () => {
  it('lists English first and every code once', () => {
    expect(LANG_CODES[0]).toBe('en');
    expect(new Set(LANG_CODES).size).toBe(LANG_CODES.length);
  });

  it('uses well formed language tags', () => {
    for (const c of LANG_CODES) expect(c).toMatch(/^[a-z]{2}(-[A-Z]{2}|-[A-Z][a-z]{3})?$/);
  });

  it('names every code exactly once in the same order', () => {
    expect(LANG_NAMES.map(([c]) => c)).toEqual([...LANG_CODES]);
  });

  it('gives every language a distinct non-empty display name', () => {
    const names = LANG_NAMES.map(([, n]) => n);
    for (const n of names) expect(n.trim()).toBe(n);
    for (const n of names) expect(n.length).toBeGreaterThan(1);
    expect(new Set(names).size).toBe(names.length);
  });

  it('shows English as English', () => {
    expect(LANG_NAMES.find(([c]) => c === 'en')?.[1]).toBe('English');
  });

  it('has a table file exporting a table for every language but English', () => {
    for (const c of LANG_CODES) {
      const path = resolve(I18N_DIR, `${c}.ts`);
      if (c === 'en') { expect(existsSync(path)).toBe(false); continue; }
      expect(existsSync(path)).toBe(true);
      expect(readFileSync(path, 'utf-8')).toMatch(/^export const [A-Za-z]+: Record<string, string> = \{/);
    }
  });
});

describe('right to left languages', () => {
  it('marks Arabic as right to left', () => {
    expect(RTL_LANGS.has('ar')).toBe(true);
  });

  it('marks no left to right script as right to left', () => {
    for (const c of ['en', 'fr', 'ja', 'hi', 'ko', 'fi'] as const) expect(RTL_LANGS.has(c)).toBe(false);
  });

  it('only contains known codes', () => {
    for (const c of RTL_LANGS) expect(isLang(c)).toBe(true);
  });
});

describe('regional variants', () => {
  it('fall back to the base language of the same family', () => {
    expect(LANG_PARENT['fr-CA']).toBe('fr');
    expect(LANG_PARENT['es-MX']).toBe('es');
  });

  it('only point at known codes that have no parent themselves', () => {
    for (const [child, parent] of Object.entries(LANG_PARENT)) {
      expect(isLang(child)).toBe(true);
      expect(isLang(parent)).toBe(true);
      expect(parent).not.toBe('en');
      expect(LANG_PARENT[parent as keyof typeof LANG_PARENT]).toBeUndefined();
      expect(child.startsWith(`${parent}-`)).toBe(true);
    }
  });

  it('give base languages no parent', () => {
    expect(LANG_PARENT.fr).toBeUndefined();
    expect(LANG_PARENT.en).toBeUndefined();
  });
});

describe('isLang', () => {
  it('accepts every listed code', () => {
    for (const c of LANG_CODES) expect(isLang(c)).toBe(true);
  });

  it('rejects unknown, differently cased and partial codes', () => {
    for (const v of ['', 'xx', 'EN', 'fr-ca', 'fr_CA', 'zh', 'sr', 'en ', ' en', 'fr-CA-x']) expect(isLang(v)).toBe(false);
  });

  it('rejects values that are not strings', () => {
    for (const v of [null, undefined, 0, 1, true, {}, ['en'], new String('en')]) expect(isLang(v)).toBe(false);
  });

  it('does not accept inherited object property names', () => {
    for (const v of ['constructor', 'toString', '__proto__', 'length']) expect(isLang(v)).toBe(false);
  });
});
