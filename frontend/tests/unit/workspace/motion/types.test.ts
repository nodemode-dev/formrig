import { describe, expect, it } from 'vitest';
import { PARAM_SPECS, PARAMS, chainValue, readBudget, readFit, readGridWarnings, readGrids, readJiggle, readParts, readState, readStep, type SpringChain } from '@src/workspace/motion/types';

function chain(joints: Array<Partial<SpringChain['joints'][number]>>): SpringChain {
  return {
    name: 'c', center: null, colliderGroups: [],
    joints: joints.map((j) => ({ joint: 'j', hitRadius: 0, stiffness: 0, gravityPower: 0, gravityDir: [0, 0, 0], dragForce: 0, ...j })),
  };
}

describe('readGrids', () => {
  it('reads an array of grids', () => {
    expect(readGrids([{ name: 'skirt', chains: ['a', 'b'], links: 3, loop: true }])).toEqual([{ name: 'skirt', chains: ['a', 'b'], links: 3, loop: true }]);
  });

  it('reads an object keyed by name and uses the key when the record has no name', () => {
    const out = readGrids({ cape: { chains: ['x'], links: 1 }, hem: { name: 'Hem', chains: [] } });
    expect(out.map((g) => g.name)).toEqual(['cape', 'Hem']);
  });

  it('counts a links list when links is not a number', () => {
    expect(readGrids([{ name: 'g', links: [1, 2, 3, 4] }])[0]?.links).toBe(4);
    expect(readGrids([{ name: 'g' }])[0]?.links).toBe(0);
  });

  it('drops nameless array entries and non string chain names', () => {
    const out = readGrids([{ chains: ['a'] }, { name: 'ok', chains: ['a', 2, '', 'b'] }]);
    expect(out).toHaveLength(1);
    expect(out[0]?.chains).toEqual(['a', 'b']);
  });

  it('only loops on a real true', () => {
    expect(readGrids([{ name: 'g', loop: 1 }])[0]?.loop).toBe(false);
  });

  it('returns nothing for empty or invalid input', () => {
    expect(readGrids(null)).toEqual([]);
    expect(readGrids(undefined)).toEqual([]);
    expect(readGrids(5)).toEqual([]);
  });
});

describe('readGridWarnings', () => {
  it('reads warnings from spring or from source.spring', () => {
    expect(readGridWarnings({ spring: { gridWarnings: ['a', 'b'] } })).toEqual(['a', 'b']);
    expect(readGridWarnings({ source: { spring: { gridWarnings: ['c'] } } })).toEqual(['c']);
  });

  it('prefers the direct list when both exist', () => {
    expect(readGridWarnings({ spring: { gridWarnings: ['own'] }, source: { spring: { gridWarnings: ['src'] } } })).toEqual(['own']);
  });

  it('drops empty and non string warnings', () => {
    expect(readGridWarnings({ spring: { gridWarnings: ['a', '', 3, null, 'b'] } })).toEqual(['a', 'b']);
  });

  it('returns nothing without warnings', () => {
    expect(readGridWarnings(null)).toEqual([]);
    expect(readGridWarnings({})).toEqual([]);
  });
});

describe('readJiggle', () => {
  it('reads name, joint and preset', () => {
    expect(readJiggle([{ name: 'a', joint: 'chest', preset: 'breast' }])).toEqual([{ name: 'a', joint: 'chest', preset: 'breast' }]);
  });

  it('fills missing fields with empty text', () => {
    expect(readJiggle([{ name: 'a' }])).toEqual([{ name: 'a', joint: '', preset: '' }]);
  });

  it('accepts a keyed object', () => {
    expect(readJiggle({ belly: { joint: 'hips', preset: 'belly' } })).toEqual([{ name: 'belly', joint: 'hips', preset: 'belly' }]);
  });
});

describe('readFit', () => {
  it('reads columns with their percent and flag', () => {
    const out = readFit({ columns: [{ name: 'a', rms_percent: 4.5, flagged: true }, { name: 'b' }], warning: 'tight' }, 'g1');
    expect(out).toEqual({ grid: 'g1', columns: [{ name: 'a', percent: 4.5, flagged: true }, { name: 'b', percent: 0, flagged: false }], warning: 'tight' });
  });

  it('falls back to a chains list and the chain field for the name', () => {
    const out = readFit({ chains: [{ chain: 'x', rms_percent: 1 }] }, 'g');
    expect(out.columns).toEqual([{ name: 'x', percent: 1, flagged: false }]);
  });

  it('drops columns without a name', () => {
    expect(readFit({ columns: [{ rms_percent: 3 }, { name: '' }] }, 'g').columns).toEqual([]);
  });

  it('returns an empty fit for nothing', () => {
    expect(readFit(null, 'g')).toEqual({ grid: 'g', columns: [], warning: '' });
  });
});

describe('readBudget', () => {
  it('returns null when there is no budget record', () => {
    expect(readBudget({})).toBeNull();
    expect(readBudget({ budget: {} })).toBeNull();
    expect(readBudget(null)).toBeNull();
  });

  it('reads the limits and the over budget names', () => {
    const out = readBudget({ budget: { ok: false, over_budget: ['a', { name: 'b' }, { x: 1 }, ''], transforms_per_component: 120, global_colliders: 8 } });
    expect(out).toEqual({ ok: false, over: ['a', 'b'], transforms: 120, colliders: 8 });
  });

  it('counts a budget as ok unless it says false', () => {
    expect(readBudget({ budget: { transforms_per_component: 1 } })?.ok).toBe(true);
    expect(readBudget({ budget: { ok: 0, global_colliders: 1 } })?.ok).toBe(true);
  });
});

describe('readState', () => {
  it('returns an empty state for nothing', () => {
    expect(readState(null)).toEqual({ colliders: [], groups: [], springs: [], grids: [], jiggle: [] });
  });

  it('reads from the spring wrapper, the state wrapper or the top level', () => {
    const body = { springs: [{ name: 's', joints: [{ joint: 'j' }] }] };
    expect(readState({ spring: body }).springs).toHaveLength(1);
    expect(readState({ state: body }).springs).toHaveLength(1);
    expect(readState(body).springs).toHaveLength(1);
  });

  it('prefers the spring wrapper over the state wrapper', () => {
    const out = readState({ spring: { springs: [{ name: 'a' }] }, state: { springs: [{ name: 'b' }] } });
    expect(out.springs.map((s) => s.name)).toEqual(['a']);
  });

  it('applies defaults to spring joints', () => {
    const out = readState({ springs: [{ name: 's', joints: [{ joint: 'j' }] }] });
    expect(out.springs[0]?.joints[0]).toEqual({ joint: 'j', hitRadius: 0, stiffness: 1, gravityPower: 0, gravityDir: [0, 0, 0], dragForce: 0.4 });
    expect(out.springs[0]?.center).toBeNull();
  });

  it('keeps explicit joint values including zero', () => {
    const out = readState({ springs: [{ name: 's', center: 'root', colliderGroups: ['g'], joints: [{ joint: 'j', stiffness: 0, dragForce: 0, hitRadius: 0.1, gravityPower: 2, gravityDir: [0, -1, 0] }] }] });
    expect(out.springs[0]).toMatchObject({ center: 'root', colliderGroups: ['g'] });
    expect(out.springs[0]?.joints[0]).toEqual({ joint: 'j', hitRadius: 0.1, stiffness: 0, gravityPower: 2, gravityDir: [0, -1, 0], dragForce: 0 });
  });

  it('drops springs without a name and joints without a joint', () => {
    const out = readState({ springs: [{ joints: [{ joint: 'x' }] }, { name: 'ok', joints: [{ stiffness: 1 }, { joint: 'k' }] }] });
    expect(out.springs).toHaveLength(1);
    expect(out.springs[0]?.joints.map((j) => j.joint)).toEqual(['k']);
  });

  it('pads and trims gravity direction to three numbers', () => {
    const out = readState({ springs: [{ name: 's', joints: [{ joint: 'a', gravityDir: [1] }, { joint: 'b', gravityDir: [1, 2, 3, 4] }, { joint: 'c', gravityDir: ['x', 5] }] }] });
    expect(out.springs[0]?.joints.map((j) => j.gravityDir)).toEqual([[1, 0, 0], [1, 2, 3], [0, 5, 0]]);
  });

  it('reads a sphere collider with the default radius', () => {
    const out = readState({ colliders: [{ name: 'c', joint: 'head', shape: { sphere: { offset: [0, 1, 0] } } }] });
    expect(out.colliders[0]).toEqual({ name: 'c', joint: 'head', shape: { kind: 'sphere', offset: [0, 1, 0], radius: 0.05 } });
  });

  it('reads a capsule collider and prefers it over a sphere', () => {
    const out = readState({ colliders: [{ name: 'c', joint: 'arm', shape: { capsule: { offset: [0, 0, 0], tail: [0, 1, 0], radius: 0.2 }, sphere: { radius: 9 } } }] });
    expect(out.colliders[0]?.shape).toEqual({ kind: 'capsule', offset: [0, 0, 0], tail: [0, 1, 0], radius: 0.2 });
  });

  it('turns a collider with no shape into a default sphere and drops nameless colliders', () => {
    const out = readState({ colliders: [{ name: 'c', joint: 'j' }, { joint: 'j' }] });
    expect(out.colliders).toHaveLength(1);
    expect(out.colliders[0]?.shape).toEqual({ kind: 'sphere', offset: [0, 0, 0], radius: 0.05 });
  });

  it('reads collider groups', () => {
    expect(readState({ colliderGroups: [{ name: 'g', colliders: ['a', 3, 'b'] }] }).groups).toEqual([{ name: 'g', colliders: ['a', '', 'b'] }]);
  });
});

describe('readStep', () => {
  const m16 = Array.from({ length: 16 }, (_, i) => i);

  it('reads joints with an index and a sixteen number local matrix', () => {
    expect(readStep({ joints: [{ index: 2, name: 'hand', local: m16 }] }, ['a', 'b', 'c'])).toEqual([{ index: 2, name: 'hand', local: m16 }]);
  });

  it('looks the index up by joint name when it is missing', () => {
    const out = readStep({ joints: [{ joint: 'b', local: m16 }] }, ['a', 'b', 'c']);
    expect(out).toEqual([{ index: 1, name: 'b', local: m16 }]);
  });

  it('takes the name from the joint names list when only an index is given', () => {
    expect(readStep({ joints: [{ index: 0, local: m16 }] }, ['root'])[0]?.name).toBe('root');
  });

  it('skips entries with a short matrix or an unknown joint', () => {
    const out = readStep({ joints: [{ index: 0, local: [1, 2, 3] }, { joint: 'zzz', local: m16 }, { local: m16 }, { index: 1, local: m16 }] }, ['a', 'b']);
    expect(out.map((j) => j.index)).toEqual([1]);
  });

  it('accepts the alternative list and matrix field names', () => {
    expect(readStep({ locals: [{ index: 0, matrix: m16 }] }, ['a'])).toHaveLength(1);
    expect(readStep({ spring_joints: [{ index: 0, m: m16 }] }, ['a'])).toHaveLength(1);
  });

  it('replaces non numbers in the matrix with zero', () => {
    const local = [...m16];
    local[3] = NaN;
    local[4] = 'x' as unknown as number;
    const out = readStep({ joints: [{ index: 0, local }] }, ['a']);
    expect(out[0]?.local[3]).toBe(0);
    expect(out[0]?.local[4]).toBe(0);
  });

  it('returns nothing for invalid input', () => {
    expect(readStep(null, [])).toEqual([]);
    expect(readStep({ joints: 'x' }, [])).toEqual([]);
  });
});

describe('chainValue', () => {
  it('averages a parameter over the joints', () => {
    expect(chainValue(chain([{ stiffness: 1 }, { stiffness: 3 }]), 'stiffness')).toBe(2);
    expect(chainValue(chain([{ dragForce: 0.2 }, { dragForce: 0.4 }, { dragForce: 0.6 }]), 'dragForce')).toBeCloseTo(0.4);
  });

  it('is zero for a chain without joints', () => {
    expect(chainValue(chain([]), 'hitRadius')).toBe(0);
  });

  it('reads the parameter that was asked for', () => {
    const c = chain([{ stiffness: 1, gravityPower: 5, hitRadius: 0.1 }]);
    expect(chainValue(c, 'gravityPower')).toBe(5);
    expect(chainValue(c, 'hitRadius')).toBe(0.1);
  });
});

describe('readParts', () => {
  it('reads parts and applies defaults', () => {
    expect(readParts({ parts: [{ mesh_index: 2, mesh: 'Body', component: 1, kind: 'wheel', vertices: 40 }, {}] })).toEqual([
      { mesh: 2, meshName: 'Body', component: 1, kind: 'wheel', vertices: 40 },
      { mesh: 0, meshName: '', component: 0, kind: '', vertices: 0 },
    ]);
  });

  it('returns nothing for invalid input', () => {
    expect(readParts(null)).toEqual([]);
    expect(readParts({ parts: 4 })).toEqual([]);
  });
});

describe('parameter specs', () => {
  it('has a spec for every parameter id', () => {
    expect(PARAM_SPECS.map((s) => s.id)).toEqual([...PARAMS]);
  });

  it('has sane ranges and steps', () => {
    for (const s of PARAM_SPECS) {
      expect(s.min).toBeLessThan(s.max);
      expect(s.step).toBeGreaterThan(0);
      expect(s.step).toBeLessThanOrEqual(s.max - s.min);
    }
  });
});
