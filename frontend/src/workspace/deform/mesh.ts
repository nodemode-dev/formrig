import * as THREE from 'three';
import { MeshChain, morphLimit, placeholder, type MorphState } from './chain';
import { DqBuffer } from './dq';
import { MORPH_ACTIVE, patchFragment, patchVertex } from './glsl';
import { fetchMask, fetchPack, toSkinSpace, type PackData } from './pack';
import { buildRamp } from './ramp';
import { deformStore, HEAT_LIMIT, type DeformMethod, type DeformSettings, type ViewState } from './store';

const MODE: Record<DeformMethod, number> = { lbs: 0, dqs: 1, blended: 1, delta_mush: 2 };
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

export function pivotOrder(idx: THREE.BufferAttribute, wgt: THREE.BufferAttribute, count: number): { idx: Float32Array; wgt: Float32Array } {
  const outIdx = new Float32Array(count * 4);
  const outWgt = new Float32Array(count * 4);
  const list: Array<[number, number]> = [];
  for (let i = 0; i < count; i++) {
    list.length = 0;
    for (let k = 0; k < 4; k++) {
      const w = wgt.getComponent(i, k);
      if (!(w > 0)) continue;
      const j = idx.getComponent(i, k);
      const hit = list.find((e) => e[0] === j);
      if (hit) hit[1] = Math.fround(hit[1] + w);
      else list.push([j, w]);
    }
    list.sort((a, b) => b[1] - a[1] || a[0] - b[0]);
    list.forEach((e, k) => { outIdx[i * 4 + k] = e[0]; outWgt[i * 4 + k] = e[1]; });
  }
  return { idx: outIdx, wgt: outWgt };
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
  mask: Float32Array | null = null;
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
  private readonly maskAttr: THREE.BufferAttribute;
  private maskVersion = 0;
  private readonly hold = placeholder();
  private readonly pivot: { idx: Float32Array; wgt: Float32Array };
  private readonly morphState: MorphState = { count: 0, idx: new Float32Array(MORPH_ACTIVE), w: new Float32Array(MORPH_ACTIVE) };

  constructor(private readonly host: MeshHost, readonly mesh: THREE.SkinnedMesh, readonly index: number) {
    const geo = mesh.geometry;
    this.count = (geo.getAttribute('position') as THREE.BufferAttribute).count;
    this.sig = signature(geo);
    this.dq = new DqBuffer(mesh.skeleton.bones.length);
    const tex = (): { value: THREE.Texture } => ({ value: this.hold });
    this.uniforms = {
      uDeformMode: { value: 0 },
      uHasScale: { value: 0 },
      uDqMask: { value: 0 },
      uHeatOn: { value: 0 },
      uHeatRange: { value: HEAT_LIMIT },
      uHeatMix: { value: 0.9 },
      uRamp: { value: RAMP },
      uDqTex: { value: this.dq.texture },
      uDmPos: tex(),
      uDmR: tex(),
      uHeatTex: tex(),
    };
    this.weld = zeros(geo, 'aWeld', 1, this.count);
    this.delta = zeros(geo, 'aDelta', 3, this.count);
    this.local = zeros(geo, 'aNLocal', 3, this.count);
    this.maskAttr = zeros(geo, 'aDqMask', 1, this.count);
    const si = geo.getAttribute('skinIndex') as THREE.BufferAttribute;
    const sw = geo.getAttribute('skinWeight') as THREE.BufferAttribute;
    this.pivot = pivotOrder(si, sw, this.count);
    geo.setAttribute('aDqIdx', new THREE.BufferAttribute(this.pivot.idx.slice(), 4));
    geo.setAttribute('aDqWgt', new THREE.BufferAttribute(this.pivot.wgt.slice(), 4));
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
    if (method === 'dqs' || method === 'blended') {
      const scaled = this.dq.update(this.mesh.skeleton);
      (u.uHasScale as THREE.IUniform).value = scaled > 0 ? 1 : 0;
      deformStore.report({ scaledBones: scaled });
    } else (u.uHasScale as THREE.IUniform).value = 0;
    (u.uDqMask as THREE.IUniform).value = method === 'blended' ? 1 : 0;
    (u.uDeformMode as THREE.IUniform).value = MODE[method];
    (u.uHeatOn as THREE.IUniform).value = view.heat && this.ranHeat && this.host.floatTargets ? 1 : 0;
  }

  private collectMorphs(bind: THREE.Matrix4): { pos: Float32Array[]; nrm: Float32Array[] | null } | undefined {
    const geo = this.mesh.geometry;
    const list = geo.morphAttributes.position as THREE.BufferAttribute[] | undefined;
    if (!list || list.length === 0) return undefined;
    const keep = Math.min(list.length, morphLimit(this.host.renderer));
    const n = this.count;
    const base = geo.getAttribute('position') as THREE.BufferAttribute;
    const normals = geo.morphAttributes.normal as THREE.BufferAttribute[] | undefined;
    const baseN = geo.getAttribute('normal') as THREE.BufferAttribute | undefined;
    const relative = geo.morphTargetsRelative;
    const matrix = new THREE.Matrix3().setFromMatrix4(bind);
    const v = new THREE.Vector3();
    const convert = (attr: THREE.BufferAttribute, ref: THREE.BufferAttribute | undefined): Float32Array => {
      const out = new Float32Array(n * 3);
      for (let i = 0; i < n; i++) {
        v.fromBufferAttribute(attr, i);
        if (!relative && ref) v.sub(new THREE.Vector3().fromBufferAttribute(ref, i));
        v.applyMatrix3(matrix);
        out[i * 3] = v.x; out[i * 3 + 1] = v.y; out[i * 3 + 2] = v.z;
      }
      return out;
    };
    const pos = list.slice(0, keep).map((a) => convert(a, base));
    const nrm = normals && normals.length >= keep && baseN ? normals.slice(0, keep).map((a) => convert(a, baseN)) : null;
    return { pos, nrm };
  }

  private morphs(): MorphState | undefined {
    const inf = this.mesh.morphTargetInfluences;
    const chain = this.chain;
    if (!inf || !chain || chain.morphCount === 0) return undefined;
    const active: number[] = [];
    for (let k = 0; k < Math.min(inf.length, chain.morphCount); k++) if (Math.abs(inf[k] as number) > 1e-6) active.push(k);
    if (active.length > MORPH_ACTIVE) {
      active.sort((a, b) => Math.abs(inf[b] as number) - Math.abs(inf[a] as number));
      active.length = MORPH_ACTIVE;
    }
    active.sort((a, b) => a - b);
    const s = this.morphState;
    s.count = active.length;
    active.forEach((k, slot) => { s.idx[slot] = k; s.w[slot] = inf[k] as number; });
    return s;
  }

  private build(): MeshChain | null {
    if (this.chain) return this.chain;
    const geo = this.mesh.geometry;
    const n = this.count;
    const pos = geo.getAttribute('position') as THREE.BufferAttribute;
    const nrm = geo.getAttribute('normal') as THREE.BufferAttribute | undefined;
    const p = new Float32Array(n * 3);
    const q = new Float32Array(n * 3);
    const bind = this.mesh.bindMatrix;
    const normalMatrix = new THREE.Matrix3().setFromMatrix4(bind);
    const v = new THREE.Vector3();
    for (let i = 0; i < n; i++) {
      v.fromBufferAttribute(pos, i).applyMatrix4(bind);
      p[i * 3] = v.x; p[i * 3 + 1] = v.y; p[i * 3 + 2] = v.z;
      if (nrm) { v.fromBufferAttribute(nrm, i).applyMatrix3(normalMatrix).normalize(); q[i * 3] = v.x; q[i * 3 + 1] = v.y; q[i * 3 + 2] = v.z; }
    }
    this.chain = new MeshChain(this.host.renderer, { count: n, pos: p, nrm: q, idx: this.pivot.idx, wgt: this.pivot.wgt, morphs: this.collectMorphs(bind) });
    this.chain.setMask(this.mask);
    const [a, b] = this.chain.frameTextures;
    (this.uniforms.uDmPos as THREE.IUniform).value = a;
    (this.uniforms.uDmR as THREE.IUniform).value = b;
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
    const skin = toSkinSpace(pack, this.mesh.bindMatrix);
    chain.setPack(pack, skin);
    const w = this.weld.array as Float32Array;
    for (let i = 0; i < this.count; i++) w[i] = pack.rep[i] as number;
    (this.delta.array as Float32Array).set(skin.delta);
    (this.local.array as Float32Array).set(skin.normal);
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
    const skinMode = !dm && (view.method === 'dqs' || view.method === 'blended') ? 1 : 0;
    const useMask = skinMode === 1 && view.method === 'blended' ? 1 : 0;
    let scaled = 0;
    if (skinMode === 1) scaled = this.dq.update(skeleton);
    const morph = this.morphs();
    const morphKey = morph ? Array.from(morph.idx.subarray(0, morph.count)).join(',') + '/' + Array.from(morph.w.subarray(0, morph.count)).join(',') : '';
    const sig = `${skinMode}|${useMask}|${this.maskVersion}|${scaled > 0 ? 1 : 0}|${dm ? 1 : 0}|${view.heat ? 1 : 0}|${chain.version}|${pack.iterations}|${pack.step}|${morphKey}`;
    const bones = skeleton.boneMatrices as Float32Array;
    if (sig === this.lastSig && bones.length === this.lastBones.length && bones.every((v, i) => v === this.lastBones[i])) return;
    this.lastSig = sig;
    this.lastBones = bones.slice();
    chain.run({
      skinMode: skinMode as 0 | 1,
      hasScale: scaled > 0 ? 1 : 0,
      dm,
      heat: view.heat,
      mask: useMask as 0 | 1,
      boneTexture: skeleton.boneTexture as THREE.Texture,
      dqTexture: this.dq.texture,
      morph,
    });
    this.ranMush = dm;
    this.ranHeat = view.heat;
  }

  probe(method: DeformMethod): { positions: Float32Array; normals: Float32Array } | null {
    const chain = this.build();
    if (!chain || (method === 'delta_mush' && !chain.pack)) return null;
    const skeleton = this.mesh.skeleton;
    if (!skeleton.boneTexture) skeleton.computeBoneTexture();
    skeleton.update();
    const dual = method === 'dqs' || method === 'blended';
    const scaled = dual ? this.dq.update(skeleton) : 0;
    chain.run({
      skinMode: dual ? 1 : 0,
      hasScale: scaled > 0 ? 1 : 0,
      dm: method === 'delta_mush',
      heat: false,
      mask: method === 'blended' ? 1 : 0,
      boneTexture: skeleton.boneTexture as THREE.Texture,
      dqTexture: this.dq.texture,
      morph: this.morphs(),
    });
    this.lastSig = '';
    return method === 'delta_mush' ? chain.readMush() : chain.readSkin();
  }

  setMask(values: Float32Array | null): void {
    const fits = values !== null && values.length === this.count;
    const a = this.maskAttr.array as Float32Array;
    a.fill(0);
    if (fits) a.set(values);
    this.maskAttr.needsUpdate = true;
    this.mask = fits ? values : null;
    this.chain?.setMask(this.mask);
    this.maskVersion++;
    this.lastSig = '';
    this.host.draw();
  }

  async refreshMask(): Promise<boolean> {
    try {
      const r = await fetchMask(this.index);
      this.setMask(r.painted ? r.mask : null);
      return r.painted;
    } catch {
      this.setMask(null);
      return false;
    }
  }

  dispose(): void {
    this.mesh.onBeforeRender = THREE.Object3D.prototype.onBeforeRender;
    this.dq.dispose();
    this.chain?.dispose();
    this.hold.dispose();
  }
}
