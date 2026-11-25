import * as THREE from 'three';
import { describe, expect, it } from 'vitest';
import { buildRamp, RAMP_STEPS } from '@src/workspace/deform/ramp';

function linear(r: number, g: number, b: number): [number, number, number] {
  const c = new THREE.Color().setRGB(r / 255, g / 255, b / 255, THREE.SRGBColorSpace);
  return [c.r, c.g, c.b];
}

describe('buildRamp', () => {
  const ramp = buildRamp();

  it('has one colour per step', () => {
    expect(ramp.length).toBe(RAMP_STEPS);
  });

  it('starts at the cool end colour and ends at the warm end colour', () => {
    const cool = linear(59, 76, 192);
    const warm = linear(180, 4, 38);
    cool.forEach((v, i) => expect(ramp[0]!.toArray()[i]).toBeCloseTo(v, 6));
    warm.forEach((v, i) => expect(ramp[RAMP_STEPS - 1]!.toArray()[i]).toBeCloseTo(v, 6));
  });

  it('has the neutral grey in the middle', () => {
    const mid = linear(221, 221, 221);
    const centre = ramp[(RAMP_STEPS - 1) / 2]!;
    mid.forEach((v, i) => expect(centre.toArray()[i]).toBeCloseTo(v, 6));
  });

  it('keeps every channel inside zero to one', () => {
    for (const c of ramp) {
      for (const v of c.toArray()) {
        expect(v).toBeGreaterThanOrEqual(0);
        expect(v).toBeLessThanOrEqual(1);
        expect(Number.isFinite(v)).toBe(true);
      }
    }
  });

  it('moves from blue dominant to red dominant', () => {
    const first = ramp[0]!;
    const last = ramp[RAMP_STEPS - 1]!;
    expect(first.z).toBeGreaterThan(first.x);
    expect(last.x).toBeGreaterThan(last.z);
  });

  it('brightens in green up to the middle and darkens after it', () => {
    const mid = (RAMP_STEPS - 1) / 2;
    for (let i = 1; i <= mid; i++) expect(ramp[i]!.y).toBeGreaterThanOrEqual(ramp[i - 1]!.y - 1e-6);
    for (let i = mid + 1; i < RAMP_STEPS; i++) expect(ramp[i]!.y).toBeLessThanOrEqual(ramp[i - 1]!.y + 1e-6);
  });

  it('has no repeated neighbours', () => {
    for (let i = 1; i < RAMP_STEPS; i++) {
      expect(ramp[i]!.distanceTo(ramp[i - 1]!)).toBeGreaterThan(1e-4);
    }
  });

  it('gives the same ramp on every call', () => {
    const again = buildRamp();
    again.forEach((c, i) => expect(c.equals(ramp[i]!)).toBe(true));
  });

  it('has no sudden jump between neighbours', () => {
    for (let i = 1; i < RAMP_STEPS; i++) {
      expect(ramp[i]!.distanceTo(ramp[i - 1]!)).toBeLessThan(0.2);
    }
  });
});
