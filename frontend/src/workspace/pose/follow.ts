import * as THREE from 'three';
import { jointPosition, type JointInfo } from '../types';

export class BoneFollow {
  private readonly bones: Array<THREE.Object3D | null> = [];
  private readonly pos: Float32Array;

  constructor(private readonly root: THREE.Object3D, private readonly joints: JointInfo[]) {
    const byName = new Map<string, THREE.Object3D>();
    root.traverse((o) => {
      const have = byName.get(o.name);
      if (!have || (!(have as THREE.Bone).isBone && (o as THREE.Bone).isBone)) byName.set(o.name, o);
    });
    for (const j of joints) this.bones.push(byName.get(THREE.PropertyBinding.sanitizeNodeName(j.name)) ?? null);
    this.pos = new Float32Array(joints.length * 3);
  }

  get resolved(): number {
    return this.bones.reduce((n, b) => n + (b ? 1 : 0), 0);
  }

  update(): Float32Array {
    this.root.updateMatrixWorld(true);
    for (let i = 0; i < this.bones.length; i++) {
      const b = this.bones[i];
      if (b) {
        const e = b.matrixWorld.elements;
        this.pos[i * 3] = e[12] ?? 0;
        this.pos[i * 3 + 1] = e[13] ?? 0;
        this.pos[i * 3 + 2] = e[14] ?? 0;
      } else {
        const j = this.joints[i];
        const p = j ? jointPosition(j) : [0, 0, 0];
        this.pos[i * 3] = p[0] ?? 0;
        this.pos[i * 3 + 1] = p[1] ?? 0;
        this.pos[i * 3 + 2] = p[2] ?? 0;
      }
    }
    return this.pos;
  }
}
