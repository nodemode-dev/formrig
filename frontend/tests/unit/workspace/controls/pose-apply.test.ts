import * as THREE from 'three';
import { beforeEach, describe, expect, it } from 'vitest';
import { PoseTargets, applyPose, bindPoseModel, collectPoseMeshes, poseModel } from '@src/workspace/controls/pose-apply';
import type { PoseResult } from '@src/workspace/controls/types';
import type { JointInfo } from '@src/workspace/types';

function world(x: number, y: number, z: number): number[] {
  return new THREE.Matrix4().makeTranslation(x, y, z).toArray();
}

function joint(index: number, name: string, at: [number, number, number] = [0, 0, 0]): JointInfo {
  return { index, name, parent: index === 0 ? null : 0, local: new THREE.Matrix4().toArray(), world: world(...at) };
}

function rig(names: string[]): { root: THREE.Object3D; bones: THREE.Bone[] } {
  const root = new THREE.Object3D();
  const bones = names.map((n) => {
    const b = new THREE.Bone();
    b.name = n;
    root.add(b);
    return b;
  });
  return { root, bones };
}

function empty(): PoseResult {
  return { joints: [], morphs: [], controls: [] };
}

beforeEach(() => {
  poseModel.targets = null;
  poseModel.meshes = [];
});

describe('PoseTargets', () => {
  it('finds bones by joint name and leaves unknown joints empty', () => {
    const { root, bones } = rig(['hips', 'spine']);
    const t = new PoseTargets(root, [joint(0, 'hips'), joint(1, 'spine'), joint(2, 'tail')], []);
    expect(t.bones[0]).toBe(bones[0]);
    expect(t.bones[1]).toBe(bones[1]);
    expect(t.bones[2]).toBeNull();
    expect(t.rest[2]).toBeNull();
  });

  it('matches joint names that the loader sanitised', () => {
    const { root, bones } = rig(['Left_Arm']);
    const t = new PoseTargets(root, [joint(0, 'Left Arm')], []);
    expect(t.bones[0]).toBe(bones[0]);
  });

  it('prefers a real bone over another object with the same name', () => {
    const root = new THREE.Object3D();
    const plain = new THREE.Object3D();
    plain.name = 'hips';
    const bone = new THREE.Bone();
    bone.name = 'hips';
    root.add(plain, bone);
    expect(new PoseTargets(root, [joint(0, 'hips')], []).bones[0]).toBe(bone);

    const flipped = new THREE.Object3D();
    flipped.add(bone.clone(), plain.clone());
    const found = new PoseTargets(flipped, [joint(0, 'hips')], []).bones[0] as THREE.Object3D;
    expect((found as THREE.Bone).isBone).toBe(true);
  });

  it('starts the live positions at the joint world translations', () => {
    const { root } = rig(['a', 'b']);
    const t = new PoseTargets(root, [joint(0, 'a', [1, 2, 3]), joint(1, 'b', [-4, 5, 6])], []);
    expect(Array.from(t.live)).toEqual([1, 2, 3, -4, 5, 6]);
  });

  it('puts the bones back to their rest transforms on restore', () => {
    const { root, bones } = rig(['a']);
    const bone = bones[0] as THREE.Bone;
    bone.position.set(1, 2, 3);
    bone.quaternion.setFromAxisAngle(new THREE.Vector3(0, 1, 0), 0.5);
    bone.scale.set(1, 1, 1);
    const t = new PoseTargets(root, [joint(0, 'a')], []);
    bone.position.set(9, 9, 9);
    bone.quaternion.identity();
    bone.scale.set(4, 4, 4);
    t.restore();
    expect(bone.position.toArray()).toEqual([1, 2, 3]);
    expect(bone.quaternion.angleTo(new THREE.Quaternion().setFromAxisAngle(new THREE.Vector3(0, 1, 0), 0.5))).toBeCloseTo(0, 6);
    expect(bone.scale.toArray()).toEqual([1, 1, 1]);
  });

  it('restores without touching joints that have no bone', () => {
    const { root } = rig(['a']);
    const t = new PoseTargets(root, [joint(0, 'a'), joint(1, 'ghost')], []);
    expect(() => t.restore()).not.toThrow();
  });
});

describe('applyPose', () => {
  it('returns null without targets', () => {
    expect(applyPose(empty(), null)).toBeNull();
    expect(applyPose(empty())).toBeNull();
  });

  it('applies local matrices to the bones', () => {
    const { root, bones } = rig(['a', 'b']);
    const t = new PoseTargets(root, [joint(0, 'a'), joint(1, 'b')], []);
    const local = new THREE.Matrix4().compose(new THREE.Vector3(1, 2, 3), new THREE.Quaternion().setFromAxisAngle(new THREE.Vector3(0, 0, 1), Math.PI / 2), new THREE.Vector3(2, 2, 2)).toArray();
    applyPose({ ...empty(), joints: [{ index: 1, local, world: world(7, 8, 9) }] }, t);
    const b = bones[1] as THREE.Bone;
    expect(b.position.toArray()).toEqual([1, 2, 3]);
    expect(b.scale.x).toBeCloseTo(2, 6);
    expect(b.quaternion.z).toBeCloseTo(Math.SQRT1_2, 6);
    expect((bones[0] as THREE.Bone).position.toArray()).toEqual([0, 0, 0]);
  });

  it('writes the world translation into the live positions and returns them', () => {
    const { root } = rig(['a', 'b']);
    const t = new PoseTargets(root, [joint(0, 'a'), joint(1, 'b')], []);
    const out = applyPose({ ...empty(), joints: [{ index: 1, local: new THREE.Matrix4().toArray(), world: world(7, 8, 9) }] }, t);
    expect(out).toBe(t.live);
    expect(Array.from(t.live)).toEqual([0, 0, 0, 7, 8, 9]);
  });

  it('skips a joint with a short local matrix', () => {
    const { root, bones } = rig(['a']);
    const t = new PoseTargets(root, [joint(0, 'a')], []);
    applyPose({ ...empty(), joints: [{ index: 0, local: [1, 0, 0], world: world(5, 5, 5) }] }, t);
    expect((bones[0] as THREE.Bone).position.toArray()).toEqual([0, 0, 0]);
    expect(Array.from(t.live)).toEqual([0, 0, 0]);
  });

  it('skips joints that have no bone or lie outside the rig', () => {
    const { root } = rig(['a']);
    const t = new PoseTargets(root, [joint(0, 'a'), joint(1, 'ghost')], []);
    const m = new THREE.Matrix4().toArray();
    expect(() => applyPose({ ...empty(), joints: [{ index: 1, local: m, world: world(1, 1, 1) }, { index: 9, local: m, world: world(2, 2, 2) }] }, t)).not.toThrow();
    expect(Array.from(t.live)).toEqual([0, 0, 0, 0, 0, 0]);
  });

  it('keeps the live position when the world matrix is short', () => {
    const { root } = rig(['a']);
    const t = new PoseTargets(root, [joint(0, 'a', [1, 2, 3])], []);
    applyPose({ ...empty(), joints: [{ index: 0, local: new THREE.Matrix4().toArray(), world: [1, 2] }] }, t);
    expect(Array.from(t.live)).toEqual([1, 2, 3]);
  });

  it('sets morph influences on the matching mesh', () => {
    const { root } = rig(['a']);
    const m0 = new THREE.Mesh();
    const m1 = new THREE.Mesh();
    m1.morphTargetInfluences = [0, 0, 0];
    const t = new PoseTargets(root, [joint(0, 'a')], [m0, m1]);
    applyPose({ ...empty(), morphs: [{ mesh: 1, weights: [0.25, 0.5, 1] }] }, t);
    expect(m1.morphTargetInfluences).toEqual([0.25, 0.5, 1]);
  });

  it('copies only as many weights as both sides have', () => {
    const { root } = rig(['a']);
    const mesh = new THREE.Mesh();
    mesh.morphTargetInfluences = [0.9, 0.9, 0.9];
    const t = new PoseTargets(root, [joint(0, 'a')], [mesh]);
    applyPose({ ...empty(), morphs: [{ mesh: 0, weights: [0.1] }] }, t);
    expect(mesh.morphTargetInfluences).toEqual([0.1, 0.9, 0.9]);
    applyPose({ ...empty(), morphs: [{ mesh: 0, weights: [0, 0, 0, 0, 0] }] }, t);
    expect(mesh.morphTargetInfluences).toEqual([0, 0, 0]);
  });

  it('ignores morphs for missing meshes or meshes without targets', () => {
    const { root } = rig(['a']);
    const plain = new THREE.Mesh();
    const t = new PoseTargets(root, [joint(0, 'a')], [plain]);
    expect(() => applyPose({ ...empty(), morphs: [{ mesh: 0, weights: [1] }, { mesh: 4, weights: [1] }, { mesh: -1, weights: [1] }] }, t)).not.toThrow();
    expect(plain.morphTargetInfluences).toBeUndefined();
  });

  it('uses the bound model when no targets are passed', () => {
    const { root, bones } = rig(['a']);
    bindPoseModel(root, [joint(0, 'a')]);
    applyPose({ ...empty(), joints: [{ index: 0, local: new THREE.Matrix4().makeTranslation(4, 0, 0).toArray(), world: world(4, 0, 0) }] });
    expect((bones[0] as THREE.Bone).position.x).toBe(4);
  });
});

describe('bindPoseModel', () => {
  it('creates and stores targets', () => {
    const { root } = rig(['a']);
    const t = bindPoseModel(root, [joint(0, 'a')]);
    expect(t).toBeInstanceOf(PoseTargets);
    expect(poseModel.targets).toBe(t);
  });

  it('passes along the collected meshes', () => {
    const { root } = rig(['a']);
    const mesh = new THREE.Mesh();
    poseModel.meshes = [mesh];
    expect(bindPoseModel(root, [joint(0, 'a')])?.meshes).toEqual([mesh]);
  });

  it('clears the targets for no model or no joints', () => {
    const { root } = rig(['a']);
    bindPoseModel(root, [joint(0, 'a')]);
    expect(bindPoseModel(null, [joint(0, 'a')])).toBeNull();
    expect(poseModel.targets).toBeNull();
    bindPoseModel(root, [joint(0, 'a')]);
    expect(bindPoseModel(root, [])).toBeNull();
    expect(poseModel.targets).toBeNull();
  });
});

describe('collectPoseMeshes', () => {
  function parserFor(positions: Array<number | undefined>, meshes: THREE.Mesh[]): Parameters<typeof collectPoseMeshes>[1] {
    const associations = new Map<unknown, unknown>();
    meshes.forEach((m, i) => {
      if (positions[i] !== undefined) associations.set(m, { meshes: i, primitives: 0 });
    });
    const json = { meshes: positions.map((p) => ({ primitives: [{ attributes: p === undefined ? {} : { POSITION: p } }] })) };
    return { json, associations } as unknown as Parameters<typeof collectPoseMeshes>[1];
  }

  it('orders meshes by their position accessor index', () => {
    const root = new THREE.Object3D();
    const meshes = [new THREE.Mesh(), new THREE.Mesh(), new THREE.Mesh()];
    root.add(...meshes);
    collectPoseMeshes(root, parserFor([30, 10, 20], meshes));
    expect(poseModel.meshes).toEqual([meshes[1], meshes[2], meshes[0]]);
  });

  it('puts meshes without an association last in scene order', () => {
    const root = new THREE.Object3D();
    const a = new THREE.Mesh();
    const b = new THREE.Mesh();
    const c = new THREE.Mesh();
    root.add(a, b, c);
    collectPoseMeshes(root, parserFor([5], [b]));
    expect(poseModel.meshes).toEqual([b, a, c]);
  });

  it('ignores objects that are not meshes', () => {
    const root = new THREE.Object3D();
    const mesh = new THREE.Mesh();
    root.add(new THREE.Object3D(), mesh, new THREE.Bone());
    collectPoseMeshes(root, parserFor([1], [mesh]));
    expect(poseModel.meshes).toEqual([mesh]);
  });

  it('copes with a parser that has no json', () => {
    const root = new THREE.Object3D();
    const a = new THREE.Mesh();
    const b = new THREE.Mesh();
    root.add(a, b);
    collectPoseMeshes(root, { associations: new Map() } as unknown as Parameters<typeof collectPoseMeshes>[1]);
    expect(poseModel.meshes).toEqual([a, b]);
  });

  it('replaces the previous list', () => {
    poseModel.meshes = [new THREE.Mesh()];
    collectPoseMeshes(new THREE.Object3D(), { associations: new Map() } as unknown as Parameters<typeof collectPoseMeshes>[1]);
    expect(poseModel.meshes).toEqual([]);
  });
});
