import * as THREE from 'three';
import { MeshChain, placeholder } from './chain';
import { DqBuffer } from './dq';
import { patchFragment, patchVertex } from './glsl';
import { fetchPack, type PackData } from './pack';
import { buildRamp } from './ramp';
import { deformStore, HEAT_LIMIT, type DeformMethod, type DeformSettings, type ViewState } from './store';

const MODE: Record<DeformMethod, number> = { lbs: 0, dqs: 1, delta_mush: 2 };
const CACHE_LIMIT = 6;
const packCache = new Map<string, PackData>();
const RAMP = buildRamp();

export interface MeshHost {
  renderer: THREE.WebGLRenderer;
  floatTargets: boolean;
  stateFor(camera: THREE.Camera): ViewState;
  draw(): void;
}

function signature(geo: THREE.BufferGeometry): string {
  const pos = geo.getAttribute('position') as THREE.BufferAttribute;
  let sum = 0;
  for (let i = 0; i < pos.count; i++) sum += pos.getX(i) * 1.0001 + pos.getY(i) * 1.0003 + pos.getZ(i) * 1.0007;
  return `${pos.count}|${geo.index ? geo.index.count : 0}|${sum.toFixed(5)}`;
}

function zeros(geo: THREE.BufferGeometry, name: string, size: number, count: number): THREE.BufferAttribute {
  const attr = new THREE.BufferAttribute(new Float32Array(count * size), size);
  attr.setUsage(THREE.DynamicDrawUsage);
  geo.setAttribute(name, attr);
  return attr;
}

export class MeshDeform {
  readonly uniforms: Record<string, THREE.IUniform>;
  readonly dq: DqBuffer;
  chain: MeshChain | null = null;
  packKey = '';
  private pending = '';
  private failed = false;
  private ranMush = false;
  private ranHeat = false;
  private lastSig = '';
  private lastBones = new Float32Array(0);
  private readonly count: number;
  private readonly sig: string;
  private readonly weld: THREE.BufferAttribute;
  private readonly delta: THREE.BufferAttribute;
  private readonly local: THREE.BufferAttribute;
  private readonly hold = placeholder();

  constructor(private readonly host: MeshHost, readonly mesh: THREE.SkinnedMesh, readonly index: number) {
    const geo = mesh.geometry;
    this.count = (geo.getAttribute('position') as THREE.BufferAttribute).count;
    this.sig = signature(geo);
    this.dq = new DqBuffer(mesh.skeleton.bones.length);
    const tex = (): { value: THREE.Texture } => ({ value: this.hold });
    this.uniforms = {
      uDeformMode: { value: 0 },
      uHasScale: { value: 0 },
      uHeatOn: { value: 0 },
      uHeatRange: { value: HEAT_LIMIT },
      uHeatMix: { value: 0.9 },
      uRamp: { value: RAMP },
      uDqTex: { value: this.dq.texture },
      uDmPos: tex(),
      uDmT: tex(),
      uDmN: tex(),
      uHeatTex: tex(),
    };
    this.weld = zeros(geo, 'aWeld', 1, this.count);
    this.delta = zeros(geo, 'aDelta', 3, this.count);
    this.local = zeros(geo, 'aNLocal', 3, this.count);
    const material = (mesh.material as THREE.Material).clone();
    material.onBeforeCompile = (shader) => {
      Object.assign(shader.uniforms, this.uniforms);
      shader.vertexShader = patchVertex(shader.vertexShader);
      shader.fragmentShader = patchFragment(shader.fragmentShader);
    };
    material.customProgramCacheKey = () => 'formrig-deform-v1';
    mesh.material = material;
    mesh.onBeforeRender = (_renderer, _scene, camera) => this.before(camera);
  }

  private before(camera: THREE.Camera): void {
    const view = this.host.stateFor(camera);
    const u = this.uniforms;
    const mush = view.method === 'delta_mush' && this.host.floatTargets && this.ranMush;
    const method: DeformMethod = view.method === 'delta_mush' ? (mush ? 'delta_mush' : 'lbs') : view.method;
    if (method === 'dqs') {
      const scaled = this.dq.update(this.mesh.skeleton);
      (u.uHasScale as THREE.IUniform).value = scaled > 0 ? 1 : 0;
      deformStore.report({ scaledBones: scaled });
    } else (u.uHasScale as THREE.IUniform).value = 0;
    (u.uDeformMode as THREE.IUniform).value = MODE[method];
    (u.uHeatOn as THREE.IUniform).value = view.heat && this.ranHeat && this.host.floatTargets ? 1 : 0;
  }

  private build(): MeshChain | null {
    if (this.chain) return this.chain;
    const geo = this.mesh.geometry;
    const n = this.count;
    const pos = geo.getAttribute('position') as THREE.BufferAttribute;
    const nrm = geo.getAttribute('normal') as THREE.BufferAttribute | undefined;
    const idx = geo.getAttribute('skinIndex') as THREE.BufferAttribute | undefined;
    const wgt = geo.getAttribute('skinWeight') as THREE.BufferAttribute | undefined;
    if (!idx || !wgt) return null;
    const p = new Float32Array(n * 3);
    const q = new Float32Array(n * 3);
    const si = new Float32Array(n * 4);
    const sw = new Float32Array(n * 4);
    const bind = this.mesh.bindMatrix;
    const normalMatrix = new THREE.Matrix3().setFromMatrix4(bind);
    const v = new THREE.Vector3();
    for (let i = 0; i < n; i++) {
      v.fromBufferAttribute(pos, i).applyMatrix4(bind);
      p[i * 3] = v.x; p[i * 3 + 1] = v.y; p[i * 3 + 2] = v.z;
      if (nrm) { v.fromBufferAttribute(nrm, i).applyMatrix3(normalMatrix).normalize(); q[i * 3] = v.x; q[i * 3 + 1] = v.y; q[i * 3 + 2] = v.z; }
      si[i * 4] = idx.getX(i); si[i * 4 + 1] = idx.getY(i); si[i * 4 + 2] = idx.getZ(i); si[i * 4 + 3] = idx.getW(i);
      sw[i * 4] = wgt.getX(i); sw[i * 4 + 1] = wgt.getY(i); sw[i * 4 + 2] = wgt.getZ(i); sw[i * 4 + 3] = wgt.getW(i);
    }
    this.chain = new MeshChain(this.host.renderer, { count: n, pos: p, nrm: q, idx: si, wgt: sw });
    const [a, b, c] = this.chain.frameTextures;
    (this.uniforms.uDmPos as THREE.IUniform).value = a;
    (this.uniforms.uDmT as THREE.IUniform).value = b;
    (this.uniforms.uDmN as THREE.IUniform).value = c;
    (this.uniforms.uHeatTex as THREE.IUniform).value = this.chain.heat;
    return this.chain;
  }

  private key(s: DeformSettings): string {
    return `${this.index}|${s.iterations}|${s.step}|${this.sig}`;
  }

  async prepare(s: DeformSettings): Promise<void> {
    const want = this.key(s);
    if (!this.build() || this.failed) return;
    if (this.packKey === want || this.pending) return this.settle();
    const hit = packCache.get(want);
    if (hit) { this.apply(hit, want); return; }
    this.pending = want;
    let notice = false;
    deformStore.report({ notice: 'preparing' });
    try {
      const pack = await fetchPack(this.index, s.iterations, s.step);
      if (pack.vertices !== this.count) {
        this.failed = true;
        notice = true;
        deformStore.report({ notice: 'mismatch' });
      } else {
        packCache.set(want, pack);
        if (packCache.size > CACHE_LIMIT) packCache.delete(packCache.keys().next().value as string);
        this.apply(pack, want);
      }
    } catch {
      this.failed = true;
      notice = true;
      deformStore.report({ notice: 'failed' });
    }
    this.pending = '';
    if (!notice) deformStore.report({ notice: 'none' });
    this.host.draw();
  }

  private settle(): Promise<void> {
    return new Promise((resolve) => {
      const tick = (): void => { if (this.pending) setTimeout(tick, 16); else resolve(); };
      tick();
    });
  }

  private apply(pack: PackData, key: string): void {
    const chain = this.chain;
    if (!chain) return;
    const scale = new THREE.Vector3().setFromMatrixScale(this.mesh.bindMatrix).x;
    const scaled = scale === 1 ? pack.delta : pack.delta.map((d) => d * scale);
    chain.setPack(pack, scaled);
    const w = this.weld.array as Float32Array;
    for (let i = 0; i < this.count; i++) w[i] = pack.rep[i] as number;
    (this.delta.array as Float32Array).set(scaled);
    (this.local.array as Float32Array).set(pack.normal);
    this.weld.needsUpdate = true;
    this.delta.needsUpdate = true;
    this.local.needsUpdate = true;
    this.packKey = key;
    this.lastSig = '';
  }

  run(view: ViewState, s: DeformSettings): void {
    const dm = view.method === 'delta_mush';
    if (!dm && !view.heat) return;
    const chain = this.build();
    if (!chain || this.failed) return;
    if ((!chain.ready || (dm && this.packKey !== this.key(s))) && !this.pending) void this.prepare(s);
    const pack = chain.pack;
    if (!pack) return;
    const skeleton = this.mesh.skeleton;
    if (!skeleton.boneTexture) skeleton.computeBoneTexture();
    skeleton.update();
    const skinMode = !dm && view.method === 'dqs' ? 1 : 0;
    let scaled = 0;
    if (skinMode === 1) scaled = this.dq.update(skeleton);
    const sig = `${skinMode}|${scaled > 0 ? 1 : 0}|${dm ? 1 : 0}|${view.heat ? 1 : 0}|${chain.version}|${pack.iterations}|${pack.step}`;
    const bones = skeleton.boneMatrices as Float32Array;
    if (sig === this.lastSig && bones.length === this.lastBones.length && bones.every((v, i) => v === this.lastBones[i])) return;
    this.lastSig = sig;
    this.lastBones = bones.slice();
    chain.run({
      skinMode: skinMode as 0 | 1,
      hasScale: scaled > 0 ? 1 : 0,
      dm,
      heat: view.heat,
      iterations: pack.iterations,
      step: pack.step,
      boneTexture: skeleton.boneTexture as THREE.Texture,
      dqTexture: this.dq.texture,
    });
    this.ranMush = dm;
    this.ranHeat = view.heat;
  }

  probe(method: DeformMethod, s: DeformSettings): { positions: Float32Array; normals: Float32Array } | null {
    const chain = this.build();
    if (!chain || (method === 'delta_mush' && !chain.pack)) return null;
    const skeleton = this.mesh.skeleton;
    if (!skeleton.boneTexture) skeleton.computeBoneTexture();
    skeleton.update();
    const scaled = method === 'dqs' ? this.dq.update(skeleton) : 0;
    chain.run({
      skinMode: method === 'dqs' ? 1 : 0,
      hasScale: scaled > 0 ? 1 : 0,
      dm: method === 'delta_mush',
      heat: false,
      iterations: chain.pack?.iterations ?? s.iterations,
      step: chain.pack?.step ?? s.step,
      boneTexture: skeleton.boneTexture as THREE.Texture,
      dqTexture: this.dq.texture,
    });
    this.lastSig = '';
    return method === 'delta_mush' ? chain.readMush() : chain.readSkin();
  }

  dispose(): void {
    this.mesh.onBeforeRender = THREE.Object3D.prototype.onBeforeRender;
    this.dq.dispose();
    this.chain?.dispose();
    this.hold.dispose();
  }
}
