import * as THREE from 'three';
import type { GLTFParser } from 'three/addons/loaders/GLTFLoader.js';
import { jointPosition, type JointInfo } from '../types';
import type { PoseResult } from './types';

const NO_ASSOC = Number.MAX_SAFE_INTEGER;

export class PoseTargets {
  readonly bones: Array<THREE.Object3D | null> = [];
  readonly rest: Array<{ p: THREE.Vector3; q: THREE.Quaternion; s: THREE.Vector3 } | null> = [];
  readonly live: Float32Array;

  constructor(readonly root: THREE.Object3D, joints: JointInfo[], readonly meshes: THREE.Mesh[]) {
    const byName = new Map<string, THREE.Object3D>();
    root.traverse((o) => {
      const have = byName.get(o.name);
      if (!have || (!(have as THREE.Bone).isBone && (o as THREE.Bone).isBone)) byName.set(o.name, o);
    });
    for (const j of joints) {
      const b = byName.get(THREE.PropertyBinding.sanitizeNodeName(j.name)) ?? null;
      this.bones.push(b);
      this.rest.push(b ? { p: b.position.clone(), q: b.quaternion.clone(), s: b.scale.clone() } : null);
    }
    this.live = new Float32Array(joints.length * 3);
    joints.forEach((j, i) => this.live.set(jointPosition(j), i * 3));
  }

  restore(): void {
    this.bones.forEach((b, i) => {
      const r = this.rest[i];
      if (!b || !r) return;
      b.position.copy(r.p);
      b.quaternion.copy(r.q);
      b.scale.copy(r.s);
    });
    this.root.updateMatrixWorld(true);
  }
}

export const poseModel: { targets: PoseTargets | null; meshes: THREE.Mesh[] } = { targets: null, meshes: [] };

export function collectPoseMeshes(root: THREE.Object3D, parser: GLTFParser): void {
  const json = (parser as unknown as { json?: { meshes?: Array<{ primitives?: Array<{ attributes?: { POSITION?: number } }> }> } }).json;
  const list: Array<{ mesh: THREE.Mesh; group: number }> = [];
  root.traverse((o) => {
    if (!(o instanceof THREE.Mesh)) return;
    const ref = parser.associations.get(o) as { meshes?: number; primitives?: number } | undefined;
    const accessor = json?.meshes?.[ref?.meshes ?? -1]?.primitives?.[ref?.primitives ?? 0]?.attributes?.POSITION;
    list.push({ mesh: o, group: accessor ?? NO_ASSOC });
  });
  list.sort((a, b) => a.group - b.group);
  poseModel.meshes = list.map((x) => x.mesh);
}

export function bindPoseModel(root: THREE.Object3D | null, joints: JointInfo[]): PoseTargets | null {
  poseModel.targets = root && joints.length ? new PoseTargets(root, joints, poseModel.meshes) : null;
  return poseModel.targets;
}

const scratch = new THREE.Matrix4();

export function applyPose(result: PoseResult, targets: PoseTargets | null = poseModel.targets): Float32Array | null {
  if (!targets) return null;
  const bones = targets.bones;
  for (const j of result.joints) {
    const b = bones[j.index];
    if (!b || j.local.length < 16) continue;
    scratch.fromArray(j.local);
    scratch.decompose(b.position, b.quaternion, b.scale);
    const w = j.world;
    const at = j.index * 3;
    if (w.length >= 16 && at + 2 < targets.live.length) {
      targets.live[at] = w[12] ?? 0;
      targets.live[at + 1] = w[13] ?? 0;
      targets.live[at + 2] = w[14] ?? 0;
    }
  }
  for (const m of result.morphs) {
    const mesh = targets.meshes[m.mesh];
    const inf = mesh?.morphTargetInfluences;
    if (!inf) continue;
    const n = Math.min(inf.length, m.weights.length);
    for (let i = 0; i < n; i++) inf[i] = m.weights[i] ?? 0;
  }
  return targets.live;
}
