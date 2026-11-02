import * as THREE from 'three';
import { poseModel } from '../controls/pose-apply';
import type { JointInfo } from '../types';

export interface PoseJoint { index: number; local: number[] }
export interface PoseMorph { mesh: number; weights: number[] }
export interface PoseResult { joints?: PoseJoint[]; morphs?: PoseMorph[]; seconds?: number }
export interface MorphMeshInfo { name: string; morphs: number }

const tmp = new THREE.Matrix4();

export class PoseTargets {
  readonly bones: Array<THREE.Object3D | null> = [];
  readonly meshes = new Map<number, THREE.Mesh>();

  constructor(root: THREE.Object3D, joints: JointInfo[], infos: MorphMeshInfo[]) {
    const byName = new Map<string, THREE.Object3D>();
    const candidates: THREE.Mesh[] = [];
    root.traverse((o) => {
      const have = byName.get(o.name);
      if (!have || (!(have as THREE.Bone).isBone && (o as THREE.Bone).isBone)) byName.set(o.name, o);
      const m = o as THREE.Mesh;
      if (m.isMesh && m.morphTargetInfluences && m.morphTargetInfluences.length > 0) candidates.push(m);
    });
    for (const j of joints) this.bones.push(byName.get(THREE.PropertyBinding.sanitizeNodeName(j.name)) ?? null);
    const shared = poseModel.meshes;
    if (shared.length === infos.length && shared.length > 0 && shared.every((m) => root.getObjectById(m.id))) {
      shared.forEach((m, i) => { if ((m.morphTargetInfluences?.length ?? 0) > 0) this.meshes.set(i, m); });
      return;
    }
    const used = new Set<THREE.Mesh>();
    infos.forEach((info, i) => {
      if (info.morphs <= 0) return;
      const fits = candidates.filter((c) => !used.has(c) && (c.morphTargetInfluences?.length ?? 0) === info.morphs);
      const clean = THREE.PropertyBinding.sanitizeNodeName(info.name);
      const pick = fits.find((c) => c.name === clean) ?? fits.find((c) => c.name.startsWith(clean)) ?? fits[0];
      if (pick) { used.add(pick); this.meshes.set(i, pick); }
    });
  }

  morphNames(mesh: number): string[] {
    const m = this.meshes.get(mesh);
    const dict = m?.morphTargetDictionary;
    const n = m?.morphTargetInfluences?.length ?? 0;
    const out: string[] = Array.from({ length: n }, (_, i) => `morph ${i}`);
    if (dict) for (const [name, idx] of Object.entries(dict)) if (idx < n) out[idx] = name;
    return out;
  }

  morphIndex(mesh: number, morph: number | string): number {
    if (typeof morph === 'number') return morph;
    const m = this.meshes.get(mesh);
    const idx = m?.morphTargetDictionary?.[morph];
    return typeof idx === 'number' ? idx : this.morphNames(mesh).indexOf(morph);
  }

  setWeight(mesh: number, index: number, value: number): boolean {
    const infl = this.meshes.get(mesh)?.morphTargetInfluences;
    if (!infl || index < 0 || index >= infl.length) return false;
    infl[index] = value;
    return true;
  }
}

export function applyPose(targets: PoseTargets, result: PoseResult, skip?: ReadonlySet<number>): void {
  for (const j of result.joints ?? []) {
    if (skip?.has(j.index) || j.local.length < 16) continue;
    const bone = targets.bones[j.index];
    if (!bone) continue;
    tmp.fromArray(j.local);
    tmp.decompose(bone.position, bone.quaternion, bone.scale);
  }
  for (const m of result.morphs ?? []) {
    const infl = targets.meshes.get(m.mesh)?.morphTargetInfluences;
    if (!infl) continue;
    const n = Math.min(infl.length, m.weights.length);
    for (let i = 0; i < n; i++) infl[i] = m.weights[i] ?? 0;
  }
}
