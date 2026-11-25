import { describe, expect, it } from 'vitest';
import { DEFAULTS, ORIENT_DEFAULT, PELVIS_DEFAULT, STRIDE_DEFAULT, optionArgs, readBatch, readChains, readClips, readOptions, readOutcome, type RetargetOptions } from '@src/workspace/retarget/types';

const ALL = new Set(['contact', 'twist', 'quadruped', 'stride', 'ground_speed', 'hands', 'hands_alpha', 'orient_warp', 'pelvis']);

function opts(over: Partial<RetargetOptions> = {}): RetargetOptions {
  return { ...DEFAULTS, ...over };
}

describe('readOptions', () => {
  it('returns the defaults for empty or malformed input', () => {
    expect(readOptions(null)).toEqual(DEFAULTS);
    expect(readOptions(undefined)).toEqual(DEFAULTS);
    expect(readOptions([])).toEqual(DEFAULTS);
    expect(readOptions({})).toEqual(DEFAULTS);
    expect(readOptions('feet')).toEqual(DEFAULTS);
  });

  it('keeps recognised choices', () => {
    const out = readOptions({ feet: 'off', root_motion: 'extract', pose: 't', contact: 'animal', twist: 'off', quadruped: 'off', ground: 'value', hands: 'ik' });
    expect(out).toMatchObject({ feet: 'off', root_motion: 'extract', pose: 't', contact: 'animal', twist: 'off', quadruped: 'off', ground: 'value', hands: 'ik' });
  });

  it('falls back to the default for unknown choices', () => {
    const out = readOptions({ feet: 'weird', root_motion: 'x', pose: 'z', contact: 'q', twist: 1, quadruped: true, ground: 'y', hands: 'fk' });
    expect(out).toMatchObject({ feet: 'plant', root_motion: 'keep', pose: 'auto', contact: 'basic', twist: 'auto', quadruped: 'auto', ground: 'default', hands: 'off' });
  });

  it('accepts a positive number or auto for scale', () => {
    expect(readOptions({ scale: 2.5 }).scale).toBe(2.5);
    expect(readOptions({ scale: 'auto' }).scale).toBe('auto');
  });

  it('rejects zero, negative and non numeric scale', () => {
    for (const bad of [0, -1, '2', null, NaN]) expect(readOptions({ scale: bad }).scale).toBe('auto');
  });

  it('clamps the hands blend between zero and one', () => {
    expect(readOptions({ hands_alpha: 5 }).hands_alpha).toBe(1);
    expect(readOptions({ hands_alpha: -3 }).hands_alpha).toBe(0);
    expect(readOptions({ hands_alpha: 0.3 }).hands_alpha).toBe(0.3);
    expect(readOptions({ hands_alpha: NaN }).hands_alpha).toBe(1);
    expect(readOptions({ hands_alpha: '0.2' }).hands_alpha).toBe(1);
  });

  it('keeps a finite ground value and drops a non finite one', () => {
    expect(readOptions({ ground_value: -2.5 }).ground_value).toBe(-2.5);
    expect(readOptions({ ground_value: Infinity }).ground_value).toBe(0);
    expect(readOptions({ ground_value: 'x' }).ground_value).toBe(0);
  });

  it('reads a stride record and fills the missing fields', () => {
    expect(readOptions({ stride: { forwards: 2 } }).stride).toEqual({ forwards: 2, splay: 1, sideways: 0, alpha: 1, travel: true });
    expect(readOptions({ stride: { travel: false, sideways: -0.5 } }).stride).toEqual({ ...STRIDE_DEFAULT, sideways: -0.5, travel: false });
  });

  it('treats a stride that is not a record as unset', () => {
    expect(readOptions({ stride: 3 }).stride).toBeNull();
    expect(readOptions({ stride: [1] }).stride).toBeNull();
    expect(readOptions({ stride: null }).stride).toBeNull();
  });

  it('fills orient and pelvis fields from their defaults', () => {
    expect(readOptions({ orient: { yaw: 20 } }).orient).toEqual({ ...ORIENT_DEFAULT, yaw: 20 });
    expect(readOptions({ pelvis: { speed: 0.5, vertical: 'x' } }).pelvis).toEqual({ ...PELVIS_DEFAULT, speed: 0.5 });
    expect(readOptions({ orient: 'x', pelvis: [] })).toMatchObject({ orient: null, pelvis: null });
  });

  it('ignores keys it does not know', () => {
    expect(readOptions({ bogus: 1, feet: 'off' })).not.toHaveProperty('bogus');
  });
});

describe('optionArgs', () => {
  it('always sends the four base options', () => {
    expect(optionArgs(opts(), null)).toEqual({ feet: 'plant', root_motion: 'keep', scale: 'auto', pose: 'auto' });
  });

  it('sends nothing extra when everything is at its default', () => {
    expect(optionArgs(opts(), ALL)).toEqual({ feet: 'plant', root_motion: 'keep', scale: 'auto', pose: 'auto' });
  });

  it('sends nothing extra when the engine reports no keys', () => {
    const o = opts({ contact: 'animal', twist: 'off', quadruped: 'off', hands: 'ik', ground: 'auto', stride: STRIDE_DEFAULT });
    expect(optionArgs(o, null)).toEqual({ feet: 'plant', root_motion: 'keep', scale: 'auto', pose: 'auto' });
    expect(optionArgs(o, new Set())).toEqual({ feet: 'plant', root_motion: 'keep', scale: 'auto', pose: 'auto' });
  });

  it('sends changed options the engine supports', () => {
    const out = optionArgs(opts({ contact: 'hysteresis', twist: 'off', quadruped: 'off', stride: STRIDE_DEFAULT }), ALL);
    expect(out).toMatchObject({ contact: 'hysteresis', twist: 'off', quadruped: 'off', stride: STRIDE_DEFAULT });
  });

  it('leaves out an option the engine does not list', () => {
    const out = optionArgs(opts({ contact: 'animal', twist: 'off' }), new Set(['twist']));
    expect(out).not.toHaveProperty('contact');
    expect(out.twist).toBe('off');
  });

  it('sends the ground speed as auto or as the value', () => {
    expect(optionArgs(opts({ ground: 'auto', ground_value: 3 }), ALL).ground_speed).toBe('auto');
    expect(optionArgs(opts({ ground: 'value', ground_value: 3 }), ALL).ground_speed).toBe(3);
    expect(optionArgs(opts({ ground: 'default', ground_value: 3 }), ALL)).not.toHaveProperty('ground_speed');
  });

  it('only sends the hands blend when reach is on and the blend is not one', () => {
    expect(optionArgs(opts({ hands: 'ik', hands_alpha: 1 }), ALL)).toMatchObject({ hands: 'ik' });
    expect(optionArgs(opts({ hands: 'ik', hands_alpha: 1 }), ALL)).not.toHaveProperty('hands_alpha');
    expect(optionArgs(opts({ hands: 'ik', hands_alpha: 0.4 }), ALL)).toMatchObject({ hands: 'ik', hands_alpha: 0.4 });
    expect(optionArgs(opts({ hands: 'off', hands_alpha: 0.4 }), ALL)).not.toHaveProperty('hands');
    expect(optionArgs(opts({ hands: 'off', hands_alpha: 0.4 }), ALL)).not.toHaveProperty('hands_alpha');
    expect(optionArgs(opts({ hands: 'ik', hands_alpha: 0.4 }), new Set(['hands']))).not.toHaveProperty('hands_alpha');
  });

  it('renames orient to orient_warp and adds the limit flag to the pelvis', () => {
    const out = optionArgs(opts({ orient: ORIENT_DEFAULT, pelvis: PELVIS_DEFAULT }), ALL);
    expect(out.orient_warp).toEqual(ORIENT_DEFAULT);
    expect(out.pelvis).toEqual({ limit: true, ...PELVIS_DEFAULT });
    expect(out).not.toHaveProperty('orient');
  });

  it('passes a numeric scale through', () => {
    expect(optionArgs(opts({ scale: 1.5 }), null).scale).toBe(1.5);
  });
});

describe('readClips', () => {
  it('returns an empty list for anything without a clips array', () => {
    expect(readClips(null)).toEqual([]);
    expect(readClips({})).toEqual([]);
    expect(readClips({ clips: 'x' })).toEqual([]);
  });

  it('skips clips without a string name', () => {
    const out = readClips({ clips: [{ name: 'a' }, { name: 3 }, null, { name: 'b' }] });
    expect(out.map((c) => c.name)).toEqual(['a', 'b']);
  });

  it('uses the given index and duration or falls back to the array position and zero', () => {
    const out = readClips({ clips: [{ name: 'a', index: 5, duration: 2.5 }, { name: 'b' }, { name: 'c', index: '9', duration: '1' }] });
    expect(out).toEqual([
      { index: 5, name: 'a', duration: 2.5 },
      { index: 1, name: 'b', duration: 0 },
      { index: 2, name: 'c', duration: 0 },
    ]);
  });
});

describe('readChains', () => {
  it('accepts a bare array or an object with chains', () => {
    expect(readChains([{ name: 'arm' }]).map((c) => c.name)).toEqual(['arm']);
    expect(readChains({ chains: [{ name: 'leg' }] }).map((c) => c.name)).toEqual(['leg']);
  });

  it('returns nothing for other input', () => {
    expect(readChains(null)).toEqual([]);
    expect(readChains({ chains: 4 })).toEqual([]);
    expect(readChains('x')).toEqual([]);
  });

  it('takes the name from name, chain or id in that order and skips nameless chains', () => {
    const out = readChains([{ chain: 'c1' }, { id: 'i1' }, { name: 'n', chain: 'c', id: 'i' }, { kind: 'x' }, { name: '' }]);
    expect(out.map((c) => c.name)).toEqual(['c1', 'i1', 'n']);
  });

  it('reads joint lists, kind and flags with defaults', () => {
    const out = readChains([{ name: 'spine', kind: 'spine', source: ['a', 1, 'b'], target: ['c'], enabled: false, edited: true }, { name: 'bare' }]);
    expect(out[0]).toEqual({ name: 'spine', kind: 'spine', source: ['a', 'b'], target: ['c'], enabled: false, edited: true });
    expect(out[1]).toEqual({ name: 'bare', kind: '', source: [], target: [], enabled: true, edited: false });
  });
});

describe('readOutcome', () => {
  it('returns neutral values for an empty reply', () => {
    expect(readOutcome({})).toEqual({
      name: null, scale: 1, slide: null, legSlides: [], plants: null, stances: null, groundSpeed: null,
      arms: [], pelvis: null, orient: null, twistJoints: null, twistError: null, legs: 0, stride: null,
    });
    expect(readOutcome(null).scale).toBe(1);
  });

  it('keeps the name and a positive scale only', () => {
    expect(readOutcome({ name: 'walk', scale: 0.5 })).toMatchObject({ name: 'walk', scale: 0.5 });
    expect(readOutcome({ name: 4, scale: -2 })).toMatchObject({ name: null, scale: 1 });
    expect(readOutcome({ scale: 0 }).scale).toBe(1);
  });

  it('averages the foot slide of a two legged result', () => {
    const out = readOutcome({ stats: { foot_slide: {
      left: { source_mm: 10, before_mm: 20, after_mm: 2 },
      right: { source_mm: 30, before_mm: 40, after_mm: 4 },
    } } });
    expect(out.slide).toEqual({ source: 20, before: 30, after: 3 });
    expect(out.legSlides).toEqual([]);
  });

  it('lists each leg separately for a four legged result', () => {
    const out = readOutcome({ stats: { foot_slide: {
      leftFront: { source_mm: 1, before_mm: 2, after_mm: 3 },
      rightHind: { source_mm: 4, before_mm: 5, after_mm: 6 },
    } } });
    expect(out.slide).toBeNull();
    expect(out.legSlides).toEqual([
      { leg: 'leftFront', slide: { source: 1, before: 2, after: 3 } },
      { leg: 'rightHind', slide: { source: 4, before: 5, after: 6 } },
    ]);
  });

  it('ignores slide entries without an after value', () => {
    expect(readOutcome({ stats: { foot_slide: { left: { source_mm: 1 } } } }).slide).toBeNull();
  });

  it('reads contact figures from the reply or from stats', () => {
    const top = readOutcome({ contact: { plants: 7, legs: [{ stances: 2 }, { stances: 3 }, null], ground_speed: { mps: 1.5 } } });
    expect(top.plants).toBe(7);
    expect(top.stances).toBe(5);
    expect(top.groundSpeed).toBe(1.5);
    const stats = readOutcome({ stats: { contact: { plants: 4 } } });
    expect(stats.plants).toBe(4);
    expect(stats.stances).toBeNull();
    expect(stats.groundSpeed).toBeNull();
  });

  it('prefers the top level section over the stats section', () => {
    const out = readOutcome({ twist: { max_error_deg: 1 }, stats: { twist: { max_error_deg: 9 } } });
    expect(out.twistError).toBe(1);
  });

  it('counts twist joints and picks the matching error field', () => {
    const out = readOutcome({ twist: { sections: [{ joints: ['a', 'b'] }, { joints: ['c'] }, {}], max_chain_error_deg: 2.5 } });
    expect(out.twistJoints).toBe(3);
    expect(out.twistError).toBe(2.5);
  });

  it('counts legs from the reply or from stats', () => {
    expect(readOutcome({ legs: [1, 2, 3, 4] }).legs).toBe(4);
    expect(readOutcome({ stats: { legs: [1, 2] } }).legs).toBe(2);
  });

  it('reports the stride only when it differs from one', () => {
    expect(readOutcome({ stride: { forwards: 1 } }).stride).toBeNull();
    expect(readOutcome({ stride: { forwards: 1.4 } }).stride).toBe(1.4);
  });

  it('reads the arm errors', () => {
    const out = readOutcome({ hands: { arms: [{ side: 'left', goal_error_mm_fk: { max: 30 }, goal_error_mm_ik: { max: 2 } }, {}] } });
    expect(out.arms).toEqual([{ side: 'left', fk: 30, ik: 2 }, { side: '', fk: 0, ik: 0 }]);
  });

  it('reports the pelvis only when it was limited and turns stretch into percent', () => {
    expect(readOutcome({ pelvis: { limit: false } }).pelvis).toBeNull();
    const out = readOutcome({
      pelvis_drop_mm: 12,
      pelvis: { limit: true, max_offset_mm: 5, stretch_max_applied: 0.025, stretch_frames: 4, released: [{ frames: 2 }, { frames: 3 }] },
    });
    expect(out.pelvis).toMatchObject({ dropMm: 12, offsetMm: 5, stretchFrames: 4, released: 5 });
    expect(out.pelvis?.stretchPercent).toBeCloseTo(2.5);
  });

  it('reads the orientation warp when present', () => {
    expect(readOutcome({ orient_warp: { yaw_degrees: 15, applied_max_degrees: 10, clamped_frames: 3 } }).orient).toEqual({ yaw: 15, applied: 10, clamped: 3 });
    expect(readOutcome({ orient_warp: {} }).orient).toBeNull();
  });
});

describe('readBatch', () => {
  it('returns an empty outcome for nothing', () => {
    expect(readBatch(null)).toEqual({ added: [], failed: 0, selected: null });
  });

  it('lists the added names, skipping entries without a name', () => {
    expect(readBatch({ added: [{ name: 'a', index: 0 }, { index: 1 }, { name: 'b', index: 2 }] }).added).toEqual(['a', 'b']);
  });

  it('counts the failures', () => {
    expect(readBatch({ failed: [{}, {}] }).failed).toBe(2);
    expect(readBatch({ failed: 3 }).failed).toBe(0);
  });

  it('selects the added clip with the selected index', () => {
    const out = readBatch({ added: [{ name: 'a', index: 4 }, { name: 'b', index: 7 }], selected: 4 });
    expect(out.selected).toBe('a');
  });

  it('selects the last added clip when the index is unknown or missing', () => {
    expect(readBatch({ added: [{ name: 'a', index: 4 }, { name: 'b', index: 7 }], selected: 99 }).selected).toBe('b');
    expect(readBatch({ added: [{ name: 'a', index: 4 }, { name: 'b', index: 7 }] }).selected).toBe('b');
  });
});
