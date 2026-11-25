import { describe, expect, it } from 'vitest';
import { ARKIT_COUNT, GROUP_LABEL, GROUP_ORDER, groupOf, rankOf } from '@src/workspace/face/shapes/groups';

describe('groupOf', () => {
  it('puts the standard face shapes into their regions', () => {
    expect(groupOf('eyeBlinkLeft')).toBe('eyes');
    expect(groupOf('eyeWideRight')).toBe('eyes');
    expect(groupOf('jawOpen')).toBe('jaw');
    expect(groupOf('mouthSmileLeft')).toBe('mouth');
    expect(groupOf('mouthClose')).toBe('mouth');
    expect(groupOf('browInnerUp')).toBe('brow');
    expect(groupOf('browDownRight')).toBe('brow');
    expect(groupOf('cheekPuff')).toBe('cheek');
    expect(groupOf('noseSneerLeft')).toBe('nose');
    expect(groupOf('tongueOut')).toBe('tongue');
  });

  it('files names starting with corr_ as corrective', () => {
    expect(groupOf('corr_elbow')).toBe('corrective');
    expect(groupOf('corr_')).toBe('corrective');
  });

  it('files anything else as custom', () => {
    expect(groupOf('smirk')).toBe('custom');
    expect(groupOf('')).toBe('custom');
    expect(groupOf('Corr_elbow')).toBe('custom');
    expect(groupOf('mycorr_x')).toBe('custom');
  });

  it('is case sensitive for the standard names', () => {
    expect(groupOf('jawopen')).toBe('custom');
    expect(groupOf('JawOpen')).toBe('custom');
  });

  it('never returns a group missing from the display order', () => {
    for (const name of ['eyeBlinkLeft', 'jawOpen', 'x', 'corr_a', 'tongueOut']) {
      expect(GROUP_ORDER).toContain(groupOf(name));
    }
  });
});

describe('rankOf', () => {
  it('ranks the left side before the right side of a pair', () => {
    expect(rankOf('eyeBlinkLeft')).toBeLessThan(rankOf('eyeBlinkRight'));
    expect(rankOf('browDownLeft')).toBeLessThan(rankOf('browDownRight'));
  });

  it('orders shapes inside a group the way the group lists them', () => {
    expect(rankOf('jawForward')).toBeLessThan(rankOf('jawLeft'));
    expect(rankOf('jawLeft')).toBeLessThan(rankOf('jawRight'));
    expect(rankOf('jawRight')).toBeLessThan(rankOf('jawOpen'));
    expect(rankOf('eyeBlinkRight')).toBeLessThan(rankOf('eyeLookDownLeft'));
  });

  it('starts every group at zero', () => {
    expect(rankOf('eyeBlinkLeft')).toBe(0);
    expect(rankOf('jawForward')).toBe(0);
    expect(rankOf('tongueOut')).toBe(0);
  });

  it('sorts unknown names after every standard name', () => {
    expect(rankOf('smirk')).toBe(Number.MAX_SAFE_INTEGER);
    expect(rankOf('corr_x')).toBe(Number.MAX_SAFE_INTEGER);
    expect(rankOf('mouthPressRight')).toBeLessThan(rankOf('smirk'));
  });

  it('gives each standard name a distinct rank inside its group', () => {
    const names = ['mouthClose', 'mouthFunnel', 'mouthPucker', 'mouthLeft', 'mouthRight', 'mouthSmileLeft', 'mouthSmileRight'];
    const ranks = names.map(rankOf);
    expect(new Set(ranks).size).toBe(names.length);
    expect([...ranks].sort((a, b) => a - b)).toEqual(ranks);
  });
});

describe('group tables', () => {
  it('counts fifty two standard face shapes', () => {
    expect(ARKIT_COUNT).toBe(52);
  });

  it('lists every group once and labels each one', () => {
    expect(new Set(GROUP_ORDER).size).toBe(GROUP_ORDER.length);
    for (const id of GROUP_ORDER) expect(GROUP_LABEL[id]).toBeTruthy();
    expect(Object.keys(GROUP_LABEL).sort()).toEqual([...GROUP_ORDER].sort());
  });

  it('puts custom and corrective last', () => {
    expect(GROUP_ORDER.slice(-2)).toEqual(['custom', 'corrective']);
  });
});
