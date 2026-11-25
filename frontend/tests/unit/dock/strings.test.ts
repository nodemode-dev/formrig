import { describe, expect, it } from 'vitest';
import { fill, lead, SENTENCES, STRINGS, strings } from '@src/dock/strings';

type A = Parameters<typeof strings>[0];
const words = { app: 'FormRig', noun: 'rig', lead: 'Talk about your {noun} in {app}', example: 'add a bone', start: './formrig start' };
const adapter = (extra: Partial<A> = {}): A => ({ words, t: (_k, fallback) => fallback, ...extra }) as A;

describe('fill', () => {
  it('replaces every placeholder', () => {
    expect(fill('{a} and {b} and {a}', { a: 'x', b: 2 })).toBe('x and 2 and x');
  });

  it('leaves unknown placeholders in place', () => {
    expect(fill('hello {who}', {})).toBe('hello {who}');
  });

  it('keeps a zero value', () => {
    expect(fill('{n} left', { n: 0 })).toBe('0 left');
  });

  it('does not touch braces that are not word placeholders', () => {
    expect(fill('{} {a b} {a}', { a: '1' })).toBe('{} {a b} 1');
  });
});

describe('strings', () => {
  it('fills app, noun, example and start from the adapter words', () => {
    const say = strings(adapter());
    expect(say('offlineStart')).toBe('The FormRig engine is not reachable. Start it with ./formrig start.');
    expect(say('chatAbout')).toContain('your rig');
  });

  it('uses an empty start when the words have none', () => {
    const say = strings(adapter({ words: { ...words, start: undefined } }));
    expect(say('offlineStart')).toBe('The FormRig engine is not reachable. Start it with .');
  });

  it('lets call time variables fill and override placeholders', () => {
    const say = strings(adapter());
    expect(say('tourCount', { n: 2, total: 5 })).toBe('Step 2 of 5');
    expect(say('programMissing', { program: 'Codex' })).toContain('Codex is not on this computer');
    expect(say('offline', { app: 'Other' })).toContain('Other engine');
  });

  it('prefers adapter overrides over the built in text', () => {
    const say = strings(adapter({ strings: { stop: 'Halt {app}' } }));
    expect(say('stop')).toBe('Halt FormRig');
    expect(say('send')).toBe(STRINGS.send);
  });

  it('passes the key and the chosen text through the translator', () => {
    const seen: Array<[string, string]> = [];
    const say = strings(adapter({ t: (k, f) => { seen.push([k, f]); return `<${f}>`; } }));
    expect(say('copy')).toBe(`<${STRINGS.copy}>`);
    expect(seen).toEqual([['copy', STRINGS.copy]]);
  });

  it('fills placeholders after translation', () => {
    const say = strings(adapter({ t: (k) => (k === 'tourCount' ? 'Paso {n} de {total}' : '') }));
    expect(say('tourCount', { n: 1, total: 4 })).toBe('Paso 1 de 4');
  });
});

describe('lead', () => {
  it('fills the lead sentence from the words', () => {
    expect(lead(adapter())).toBe('Talk about your rig in FormRig');
  });

  it('translates the lead under the lead key', () => {
    const keys: string[] = [];
    lead({ words, t: (k, f) => { keys.push(k); return f; } });
    expect(keys).toEqual(['lead']);
  });
});

describe('built in sentences', () => {
  it('lists one sentence per key', () => {
    expect(SENTENCES).toHaveLength(Object.keys(STRINGS).length);
  });

  it('only uses placeholders that the adapter words or callers can supply', () => {
    const allowed = new Set(['app', 'noun', 'example', 'start', 'program', 'chord', 'agent', 'what', 'n', 'total', 'tool']);
    const found = new Set<string>();
    for (const s of SENTENCES) for (const m of s.matchAll(/\{(\w+)\}/g)) found.add(m[1]);
    for (const name of found) expect(allowed.has(name)).toBe(true);
  });
});
