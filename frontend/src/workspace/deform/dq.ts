import * as THREE from 'three';
import { DQ_PER_ROW, DQ_WIDTH } from './glsl';

const RIGID_TOLERANCE = 1e-3;

const m = new THREE.Matrix4();
const basis = new THREE.Matrix4();
const q = new THREE.Quaternion();
const dual = new THREE.Quaternion();
const a = new THREE.Vector3();
const b = new THREE.Vector3();
const c = new THREE.Vector3();

export class DqBuffer {
  readonly texture: THREE.DataTexture;
  private readonly data: Float32Array;
  scaled = 0;

  constructor(readonly bones: number) {
    const rows = Math.max(1, Math.ceil(bones / DQ_PER_ROW));
    this.data = new Float32Array(DQ_WIDTH * rows * 4);
    for (let i = 0; i < DQ_WIDTH * rows; i += 3) this.data[i * 4 + 3] = 1;
    this.texture = new THREE.DataTexture(this.data, DQ_WIDTH, rows, THREE.RGBAFormat, THREE.FloatType);
    this.texture.minFilter = THREE.NearestFilter;
    this.texture.magFilter = THREE.NearestFilter;
    this.texture.generateMipmaps = false;
    this.texture.needsUpdate = true;
  }

  update(skeleton: THREE.Skeleton): number {
    const n = Math.min(this.bones, skeleton.bones.length);
    const src = skeleton.boneMatrices;
    if (!src) return 0;
    let scaled = 0;
    for (let i = 0; i < n; i++) {
      m.fromArray(src, i * 16);
      const e = m.elements;
      a.set(e[0] as number, e[1] as number, e[2] as number);
      b.set(e[4] as number, e[5] as number, e[6] as number);
      c.set(e[8] as number, e[9] as number, e[10] as number);
      const la = a.length();
      const lb = b.length();
      const lc = c.length();
      let flag = 0;
      if (la < 1e-12 || lb < 1e-12 || lc < 1e-12) flag = 1;
      else {
        a.divideScalar(la);
        b.divideScalar(lb);
        c.divideScalar(lc);
        if (Math.abs(la - 1) > RIGID_TOLERANCE || Math.abs(lb - 1) > RIGID_TOLERANCE || Math.abs(lc - 1) > RIGID_TOLERANCE) flag = 1;
        else if (Math.abs(a.dot(b)) > RIGID_TOLERANCE || Math.abs(a.dot(c)) > RIGID_TOLERANCE || Math.abs(b.dot(c)) > RIGID_TOLERANCE) flag = 1;
        basis.makeBasis(a, b, c);
        q.setFromRotationMatrix(basis).normalize();
      }
      if (la < 1e-12 || lb < 1e-12 || lc < 1e-12) q.identity();
      scaled += flag;
      dual.set(e[12] as number, e[13] as number, e[14] as number, 0).multiply(q);
      const o = ((i / DQ_PER_ROW | 0) * DQ_WIDTH + (i % DQ_PER_ROW) * 3) * 4;
      const d = this.data;
      d[o] = q.x; d[o + 1] = q.y; d[o + 2] = q.z; d[o + 3] = q.w;
      d[o + 4] = dual.x * 0.5; d[o + 5] = dual.y * 0.5; d[o + 6] = dual.z * 0.5; d[o + 7] = dual.w * 0.5;
      d[o + 8] = flag; d[o + 9] = 0; d[o + 10] = 0; d[o + 11] = 0;
    }
    this.texture.needsUpdate = true;
    this.scaled = scaled;
    return scaled;
  }

  dispose(): void {
    this.texture.dispose();
  }
}
