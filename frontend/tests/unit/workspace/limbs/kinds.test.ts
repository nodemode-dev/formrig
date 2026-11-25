import { describe, expect, it } from 'vitest';
import { KIND_KEYS, KIND_SPEC, specOf, templateFor } from '@src/workspace/limbs/kinds';

describe('specOf', () => {
  it('returns the spec of a known kind', () => {
    expect(specOf('bird')).toBe(KIND_SPEC.bird);
    expect(specOf('mechanical').parts).toBe(true);
  });

  it('falls back to the humanoid spec for an unknown kind', () => {
    expect(specOf('dragon')).toBe(KIND_SPEC.humanoid);
    expect(specOf('')).toBe(KIND_SPEC.humanoid);
  });

  it('falls back to the humanoid spec for names inherited from Object', () => {
    for (const kind of ['constructor', 'toString', '__proto__', 'hasOwnProperty']) expect(specOf(kind)).toBe(KIND_SPEC.humanoid);
    expect(templateFor('constructor').fingers).toBe(templateFor('humanoid').fingers);
  });
});

describe('templateFor', () => {
  it('starts from humanoid style defaults for the humanoid kind', () => {
    expect(templateFor('humanoid')).toEqual({ kind: 'humanoid', fingers: 5, spine: 3, neck: 1, tail: 0, face: false });
  });

  it('applies the kind defaults over the base', () => {
    const t = templateFor('quadruped');
    expect(t).toMatchObject({ kind: 'quadruped', fingers: 0, spine: 3, neck: 2, tail: 6, digitigrade: true, ears: false, jaw: true });
    expect(t.face).toBe(false);
  });

  it('lets caller overrides win over the kind defaults', () => {
    const t = templateFor('quadruped', { tail: 10, ears: true });
    expect(t.tail).toBe(10);
    expect(t.ears).toBe(true);
    expect(t.neck).toBe(2);
  });

  it('never lets an override change the kind', () => {
    const t = templateFor('bird', { kind: 'humanoid' });
    expect(t.kind).toBe('bird');
  });

  it('keeps the requested kind name for an unknown kind but uses humanoid defaults', () => {
    const t = templateFor('dragon');
    expect(t.kind).toBe('dragon');
    expect(t.fingers).toBe(5);
    expect(t.spine).toBe(3);
  });

  it('returns a fresh object each time', () => {
    const a = templateFor('humanoid');
    const b = templateFor('humanoid');
    expect(a).not.toBe(b);
    a.spine = 40;
    expect(templateFor('humanoid').spine).toBe(3);
  });

  it('gives a multi leg creature leg and segment counts', () => {
    expect(templateFor('multileg')).toMatchObject({ legs: 3, segments: 3, fingers: 0 });
  });
});

describe('kind specs', () => {
  it('lists every spec key', () => {
    expect(KIND_KEYS).toEqual(Object.keys(KIND_SPEC));
    expect(KIND_KEYS).toContain('humanoid');
  });

  it('keeps each default number inside the range of its field', () => {
    for (const kind of KIND_KEYS) {
      const spec = specOf(kind);
      const defaults = spec.defaults as Record<string, number | undefined>;
      for (const f of spec.nums) {
        const v = defaults[f.id];
        if (typeof v !== 'number') continue;
        expect(v, `${kind}.${f.id}`).toBeGreaterThanOrEqual(f.min);
        expect(v, `${kind}.${f.id}`).toBeLessThanOrEqual(f.max);
      }
    }
  });

  it('has a valid range on every number field', () => {
    for (const kind of KIND_KEYS) {
      for (const f of specOf(kind).nums) expect(f.min).toBeLessThan(f.max);
    }
  });

  it('only offers fingers on the humanoid kind', () => {
    expect(KIND_KEYS.filter((k) => specOf(k).fingers)).toEqual(['humanoid']);
  });

  it('gives a longer neck range to animals than to people', () => {
    const maxNeck = (k: string): number => specOf(k).nums.find((f) => f.id === 'neck')?.max ?? 0;
    expect(maxNeck('quadruped')).toBeGreaterThan(maxNeck('humanoid'));
    expect(maxNeck('bird')).toBeGreaterThan(maxNeck('humanoid'));
  });
});
