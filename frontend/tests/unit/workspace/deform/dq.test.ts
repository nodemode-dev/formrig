import * as THREE from 'three';
import { describe, expect, it, vi } from 'vitest';
import { DqBuffer } from '@src/workspace/deform/dq';
import { DQ_PER_ROW, DQ_WIDTH } from '@src/workspace/deform/glsl';

function skeletonOf(matrices: THREE.Matrix4[]): THREE.Skeleton {
  const bones = matrices.map(() => new THREE.Bone());
  const skeleton = new THREE.Skeleton(bones);
  matrices.forEach((m, i) => m.toArray(skeleton.boneMatrices, i * 16));
  return skeleton;
}

function compose(t: [number, number, number], axis: [number, number, number], angle: number, s: [number, number, number] = [1, 1, 1]): THREE.Matrix4 {
  const q = new THREE.Quaternion().setFromAxisAngle(new THREE.Vector3(...axis).normalize(), angle);
  return new THREE.Matrix4().compose(new THREE.Vector3(...t), q, new THREE.Vector3(...s));
}

function texel(buf: DqBuffer, bone: number): { real: number[]; dual: number[]; flag: number } {
  const data = buf.texture.image.data as Float32Array;
  const o = (((bone / DQ_PER_ROW) | 0) * DQ_WIDTH + (bone % DQ_PER_ROW) * 3) * 4;
  return { real: Array.from(data.slice(o, o + 4)), dual: Array.from(data.slice(o + 4, o + 8)), flag: data[o + 8] as number };
}

function translationOf(real: number[], dual: number[]): THREE.Vector3 {
  const r = new THREE.Quaternion(real[0], real[1], real[2], real[3]);
  const d = new THREE.Quaternion(dual[0], dual[1], dual[2], dual[3]);
  const t = d.clone().multiply(r.clone().conjugate());
  return new THREE.Vector3(t.x * 2, t.y * 2, t.z * 2);
}

describe('DqBuffer layout', () => {
  it('sizes the texture by bones per row', () => {
    expect(new DqBuffer(1).texture.image.height).toBe(1);
    expect(new DqBuffer(DQ_PER_ROW).texture.image.height).toBe(1);
    expect(new DqBuffer(DQ_PER_ROW + 1).texture.image.height).toBe(2);
    expect(new DqBuffer(DQ_PER_ROW * 3).texture.image.height).toBe(3);
    expect(new DqBuffer(1).texture.image.width).toBe(DQ_WIDTH);
  });

  it('keeps at least one row for zero bones', () => {
    expect(new DqBuffer(0).texture.image.height).toBe(1);
  });

  it('starts every bone as an identity rotation with no translation', () => {
    const buf = new DqBuffer(300);
    for (const i of [0, 1, 255, 256, 299]) {
      const t = texel(buf, i);
      expect(t.real).toEqual([0, 0, 0, 1]);
      expect(t.dual).toEqual([0, 0, 0, 0]);
      expect(t.flag).toBe(0);
    }
  });

  it('reports the bone count', () => {
    expect(new DqBuffer(7).bones).toBe(7);
  });
});

describe('DqBuffer update', () => {
  it('writes identity for identity matrices and reports no scaled bones', () => {
    const buf = new DqBuffer(2);
    const n = buf.update(skeletonOf([new THREE.Matrix4(), new THREE.Matrix4()]));
    expect(n).toBe(0);
    expect(buf.scaled).toBe(0);
    for (const i of [0, 1]) {
      const t = texel(buf, i);
      expect(t.real).toEqual([0, 0, 0, 1]);
      expect(t.dual).toEqual([0, 0, 0, 0]);
      expect(t.flag).toBe(0);
    }
  });

  it('stores half the translation in the dual part for a pure translation', () => {
    const buf = new DqBuffer(1);
    buf.update(skeletonOf([new THREE.Matrix4().makeTranslation(2, -4, 6)]));
    const t = texel(buf, 0);
    expect(t.real).toEqual([0, 0, 0, 1]);
    expect(t.dual[0]).toBeCloseTo(1, 6);
    expect(t.dual[1]).toBeCloseTo(-2, 6);
    expect(t.dual[2]).toBeCloseTo(3, 6);
    expect(t.dual[3]).toBeCloseTo(0, 6);
  });

  it('stores the rotation as a unit quaternion', () => {
    const buf = new DqBuffer(1);
    buf.update(skeletonOf([compose([0, 0, 0], [0, 0, 1], Math.PI / 2)]));
    const { real } = texel(buf, 0);
    expect(real[0]).toBeCloseTo(0, 5);
    expect(real[1]).toBeCloseTo(0, 5);
    expect(real[2]).toBeCloseTo(Math.SQRT1_2, 5);
    expect(real[3]).toBeCloseTo(Math.SQRT1_2, 5);
  });

  it('keeps the translation recoverable from the dual part for rotated bones', () => {
    const buf = new DqBuffer(3);
    const placements: Array<[[number, number, number], [number, number, number], number]> = [
      [[1, 2, 3], [1, 0, 0], 0.7],
      [[-5, 0.5, 9], [0, 1, 1], -2.1],
      [[0, 0, -3], [1, 1, 1], 3.0],
    ];
    buf.update(skeletonOf(placements.map(([t, a, ang]) => compose(t, a, ang))));
    placements.forEach(([t], i) => {
      const { real, dual } = texel(buf, i);
      const rec = translationOf(real, dual);
      expect(rec.x).toBeCloseTo(t[0], 4);
      expect(rec.y).toBeCloseTo(t[1], 4);
      expect(rec.z).toBeCloseTo(t[2], 4);
    });
  });

  it('keeps the real part a unit quaternion', () => {
    const buf = new DqBuffer(2);
    buf.update(skeletonOf([compose([0, 0, 0], [1, 2, 3], 1.3), compose([4, 5, 6], [-1, 0, 2], -0.4)]));
    for (const i of [0, 1]) {
      const r = texel(buf, i).real;
      expect(Math.hypot(...r)).toBeCloseTo(1, 5);
    }
  });

  it('flags a bone with scale and counts it', () => {
    const buf = new DqBuffer(3);
    const n = buf.update(skeletonOf([new THREE.Matrix4(), compose([0, 0, 0], [0, 1, 0], 0.5, [2, 2, 2]), compose([1, 0, 0], [0, 1, 0], 0.5)]));
    expect(n).toBe(1);
    expect(buf.scaled).toBe(1);
    expect(texel(buf, 0).flag).toBe(0);
    expect(texel(buf, 1).flag).toBe(1);
    expect(texel(buf, 2).flag).toBe(0);
  });

  it('still stores the rotation of a uniformly scaled bone', () => {
    const buf = new DqBuffer(1);
    buf.update(skeletonOf([compose([0, 0, 0], [0, 0, 1], Math.PI / 2, [3, 3, 3])]));
    const { real, flag } = texel(buf, 0);
    expect(flag).toBe(1);
    expect(real[2]).toBeCloseTo(Math.SQRT1_2, 5);
    expect(real[3]).toBeCloseTo(Math.SQRT1_2, 5);
  });

  it('flags a non uniform scale', () => {
    const buf = new DqBuffer(1);
    expect(buf.update(skeletonOf([compose([0, 0, 0], [0, 1, 0], 0.2, [1, 2, 1])]))).toBe(1);
  });

  it('ignores a scale inside the rigid tolerance', () => {
    const buf = new DqBuffer(1);
    expect(buf.update(skeletonOf([compose([0, 0, 0], [0, 1, 0], 0.2, [1.0004, 1, 1])]))).toBe(0);
    expect(buf.update(skeletonOf([compose([0, 0, 0], [0, 1, 0], 0.2, [1.01, 1, 1])]))).toBe(1);
  });

  it('flags a sheared basis of unit length axes', () => {
    const m = new THREE.Matrix4().set(1, 0.1, 0, 0, 0, Math.sqrt(0.99), 0, 0, 0, 0, 1, 0, 0, 0, 0, 1);
    const buf = new DqBuffer(1);
    expect(buf.update(skeletonOf([m]))).toBe(1);
    expect(texel(buf, 0).flag).toBe(1);
  });

  it('flags a collapsed bone and writes an identity rotation', () => {
    const buf = new DqBuffer(2);
    const n = buf.update(skeletonOf([compose([0, 0, 0], [0, 0, 1], 1), new THREE.Matrix4().makeScale(0, 0, 0).setPosition(1, 2, 3)]));
    expect(n).toBe(1);
    const t = texel(buf, 1);
    expect(t.flag).toBe(1);
    expect(t.real).toEqual([0, 0, 0, 1]);
    expect(t.dual[0]).toBeCloseTo(0.5, 6);
    expect(t.dual[1]).toBeCloseTo(1, 6);
    expect(t.dual[2]).toBeCloseTo(1.5, 6);
  });

  it('writes an identity rotation when only the second or third axis collapses', () => {
    for (const s of [[1, 0, 1], [1, 1, 0]] as [number, number, number][]) {
      const buf = new DqBuffer(2);
      const n = buf.update(skeletonOf([compose([0, 0, 0], [0, 0, 1], 1), new THREE.Matrix4().makeScale(...s).setPosition(1, 2, 3)]));
      expect(n).toBe(1);
      const t = texel(buf, 1);
      expect(t.flag).toBe(1);
      expect(t.real).toEqual([0, 0, 0, 1]);
      expect(t.dual[0]).toBeCloseTo(0.5, 6);
      expect(t.dual[1]).toBeCloseTo(1, 6);
      expect(t.dual[2]).toBeCloseTo(1.5, 6);
    }
  });

  it('places bones past the first row on the next row', () => {
    const count = DQ_PER_ROW + 3;
    const buf = new DqBuffer(count);
    const mats = Array.from({ length: count }, (_, i) => compose([i, 0, 0], [0, 0, 1], 0.001 * (i + 1)));
    buf.update(skeletonOf(mats));
    for (const i of [0, 1, DQ_PER_ROW - 1, DQ_PER_ROW, DQ_PER_ROW + 2]) {
      const { real, dual } = texel(buf, i);
      const expected = 0.001 * (i + 1);
      expect(real[2]).toBeCloseTo(Math.sin(expected / 2), 5);
      expect(translationOf(real, dual).x).toBeCloseTo(i, 3);
    }
  });

  it('only fills as many bones as the skeleton has', () => {
    const buf = new DqBuffer(4);
    buf.update(skeletonOf([compose([1, 0, 0], [0, 0, 1], 1)]));
    expect(texel(buf, 0).real[3]).not.toBe(1);
    expect(texel(buf, 1).real).toEqual([0, 0, 0, 1]);
    expect(texel(buf, 3).dual).toEqual([0, 0, 0, 0]);
  });

  it('only reads as many bones as the buffer holds', () => {
    const buf = new DqBuffer(1);
    const n = buf.update(skeletonOf([new THREE.Matrix4(), compose([0, 0, 0], [0, 0, 1], 0.5, [2, 2, 2])]));
    expect(n).toBe(0);
  });

  it('returns zero when the skeleton has no bone matrices', () => {
    const buf = new DqBuffer(1);
    const skeleton = skeletonOf([new THREE.Matrix4()]);
    (skeleton as unknown as { boneMatrices: Float32Array | null }).boneMatrices = null;
    expect(buf.update(skeleton)).toBe(0);
  });

  it('replaces the scaled count on every update', () => {
    const buf = new DqBuffer(1);
    buf.update(skeletonOf([compose([0, 0, 0], [0, 1, 0], 0.2, [2, 2, 2])]));
    expect(buf.scaled).toBe(1);
    buf.update(skeletonOf([new THREE.Matrix4()]));
    expect(buf.scaled).toBe(0);
    expect(texel(buf, 0).flag).toBe(0);
  });

  it('marks the texture for upload after an update', () => {
    const buf = new DqBuffer(1);
    const before = buf.texture.version;
    buf.update(skeletonOf([new THREE.Matrix4()]));
    expect(buf.texture.version).toBeGreaterThan(before);
  });

  it('releases the texture on dispose', () => {
    const buf = new DqBuffer(1);
    const spy = vi.spyOn(buf.texture, 'dispose');
    buf.dispose();
    expect(spy).toHaveBeenCalledTimes(1);
  });
});
