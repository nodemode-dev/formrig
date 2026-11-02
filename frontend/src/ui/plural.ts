export type PluralCategory = 'zero' | 'one' | 'two' | 'few' | 'many' | 'other';

const NONE = new Set(['ja', 'ko', 'zh-CN', 'zh-TW', 'id', 'th', 'vi']);
const SINGULAR = new Set(['en', 'de', 'nl', 'fi', 'sv', 'el', 'hu', 'nb', 'tr', 'da']);
const MILLIONS = new Set(['es', 'es-MX', 'fr', 'fr-CA', 'it', 'pt-BR']);
const ZERO_IS_ONE = new Set(['fr', 'fr-CA', 'pt-BR', 'hi']);
const SLAVIC = new Set(['ru', 'uk', 'sr-Latn']);

export const REQUIRED: Readonly<Record<string, readonly PluralCategory[]>> = {
  ar: ['zero', 'one', 'two', 'few', 'many', 'other'],
  pl: ['one', 'few', 'many', 'other'],
  ru: ['one', 'few', 'many', 'other'],
  uk: ['one', 'few', 'many', 'other'],
  cs: ['one', 'few', 'other'],
  'sr-Latn': ['one', 'few', 'other'],
};

export function pluralCategory(lang: string, count: number): PluralCategory {
  const n = Math.abs(Math.trunc(count));
  if (NONE.has(lang)) return 'other';
  const m10 = n % 10;
  const m100 = n % 100;
  if (lang === 'ar') {
    if (n === 0) return 'zero';
    if (n === 1) return 'one';
    if (n === 2) return 'two';
    if (m100 >= 3 && m100 <= 10) return 'few';
    if (m100 >= 11) return 'many';
    return 'other';
  }
  if (SLAVIC.has(lang)) {
    if (m10 === 1 && m100 !== 11) return 'one';
    if (m10 >= 2 && m10 <= 4 && (m100 < 12 || m100 > 14)) return 'few';
    return lang === 'sr-Latn' ? 'other' : 'many';
  }
  if (lang === 'pl') {
    if (n === 1) return 'one';
    if (m10 >= 2 && m10 <= 4 && (m100 < 12 || m100 > 14)) return 'few';
    return 'many';
  }
  if (lang === 'cs') return n === 1 ? 'one' : n >= 2 && n <= 4 ? 'few' : 'other';
  if (ZERO_IS_ONE.has(lang) && n <= 1) return 'one';
  if (SINGULAR.has(lang) || lang === 'es' || lang === 'es-MX' || lang === 'it') return n === 1 ? 'one' : n !== 0 && MILLIONS.has(lang) && n % 1_000_000 === 0 ? 'many' : 'other';
  if (MILLIONS.has(lang) && n !== 0 && n % 1_000_000 === 0) return 'many';
  return 'other';
}
