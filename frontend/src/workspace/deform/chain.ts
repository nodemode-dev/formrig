import * as THREE from 'three';
import { DATA_WIDTH, MORPH_ACTIVE, OMEGA_WIDTH, PASS_DDM, PASS_HEAT, PASS_MORPH, PASS_RESOLVE, PASS_SKIN, PASS_VERTEX } from './glsl';
import type { PackData, SkinPack } from './pack';

export interface ChainGeometry {
  count: number;
  pos: Float32Array;
  nrm: Float32Array;
  idx: Float32Array;
  wgt: Float32Array;
  morphs?: { pos: Float32Array[]; nrm: Float32Array[] | null };
}

export interface MorphState {
  count: number;
  idx: Float32Array;
  w: Float32Array;
}

export interface RunOptions {
  skinMode: 0 | 1;
  hasScale: 0 | 1;
  dm: boolean;
  heat: boolean;
  mask?: 0 | 1;
  boneTexture: THREE.Texture;
  dqTexture: THREE.Texture;
  morph?: MorphState;
}

const scene = new THREE.Scene();
const quad = new THREE.Mesh(new THREE.PlaneGeometry(2, 2));
quad.frustumCulled = false;
scene.add(quad);
const camera = new THREE.OrthographicCamera(-1, 1, 1, -1, 0, 1);

function dataTexture(data: Float32Array, w: number, h: number): THREE.DataTexture {
  const t = new THREE.DataTexture(data, w, h, THREE.RGBAFormat, THREE.FloatType);
  t.minFilter = THREE.NearestFilter;
  t.magFilter = THREE.NearestFilter;
  t.generateMipmaps = false;
  t.unpackAlignment = 1;
  t.needsUpdate = true;
  return t;
}

export function placeholder(): THREE.DataTexture {
  return dataTexture(new Float32Array(4), 1, 1);
}

function arrayTexture(data: Float32Array, w: number, h: number, depth: number): THREE.DataArrayTexture {
  const t = new THREE.DataArrayTexture(data, w, h, depth);
  t.format = THREE.RGBAFormat;
  t.type = THREE.FloatType;
  t.minFilter = THREE.NearestFilter;
  t.magFilter = THREE.NearestFilter;
  t.generateMipmaps = false;
  t.unpackAlignment = 1;
  t.needsUpdate = true;
  return t;
}

export function morphLimit(renderer: THREE.WebGLRenderer): number {
  const gl = renderer.getContext() as WebGL2RenderingContext;
  return gl.getParameter(gl.MAX_ARRAY_TEXTURE_LAYERS) as number;
}

function rowsFor(texels: number): number {
  return Math.max(1, Math.ceil(texels / DATA_WIDTH));
}

function packed(texels: number, fill: (out: Float32Array) => void): THREE.DataTexture {
  const h = rowsFor(texels);
  const out = new Float32Array(DATA_WIDTH * h * 4);
  fill(out);
  return dataTexture(out, DATA_WIDTH, h);
}

function target(w: number, h: number, count: number): THREE.WebGLRenderTarget {
  return new THREE.WebGLRenderTarget(w, h, {
    count,
    type: THREE.FloatType,
    format: THREE.RGBAFormat,
    minFilter: THREE.NearestFilter,
    magFilter: THREE.NearestFilter,
    depthBuffer: false,
    generateMipmaps: false,
  });
}

function pass(fragment: string, uniforms: Record<string, THREE.IUniform>): THREE.RawShaderMaterial {
  const m = new THREE.RawShaderMaterial({ vertexShader: PASS_VERTEX, fragmentShader: fragment, uniforms, glslVersion: THREE.GLSL3 });
  m.depthTest = false;
  m.depthWrite = false;
  m.blending = THREE.NoBlending;
  return m;
}

const u = <T>(value: T): THREE.IUniform<T> => ({ value });

export class MeshChain {
  readonly height: number;
  private readonly statics: THREE.DataTexture[] = [];
  private readonly pos: THREE.DataTexture;
  private readonly nrm: THREE.DataTexture;
  private readonly idx: THREE.DataTexture;
  private readonly wgt: THREE.DataTexture;
  private readonly maskTex: THREE.DataTexture;
  private readonly packTextures: THREE.DataTexture[] = [];
  private nbr: THREE.Texture;
  private list: THREE.Texture;
  private delta: THREE.Texture;
  private nlocal: THREE.Texture;
  private smooth: THREE.Texture;
  private omega: THREE.Texture;
  private rep: THREE.Texture;
  private keep = 0;
  private readonly hold = placeholder();
  private readonly rtA: THREE.WebGLRenderTarget;
  private readonly rtM: THREE.WebGLRenderTarget;
  private readonly rtD: THREE.WebGLRenderTarget;
  private rtE: THREE.WebGLRenderTarget | null = null;
  private readonly matA: THREE.RawShaderMaterial;
  private readonly matM: THREE.RawShaderMaterial;
  private readonly matD: THREE.RawShaderMaterial;
  private matE: THREE.RawShaderMaterial | null = null;
  private rtP: THREE.WebGLRenderTarget | null = null;
  private matP: THREE.RawShaderMaterial | null = null;
  private morphTex: THREE.DataArrayTexture | null = null;
  private morphNTex: THREE.DataArrayTexture | null = null;
  private readonly holdArray = arrayTexture(new Float32Array(4), 1, 1, 1);
  private offset: THREE.Texture | null = null;
  readonly morphCount: number;
  pack: PackData | null = null;
  version = 0;

  constructor(private readonly renderer: THREE.WebGLRenderer, private readonly geo: ChainGeometry) {
    const n = geo.count;
    this.height = rowsFor(n);
    const texel = (src: Float32Array, stride: number, w: number): THREE.DataTexture => packed(n, (out) => {
      for (let i = 0; i < n; i++) for (let k = 0; k < stride; k++) out[i * 4 + k] = src[i * stride + k] ?? 0;
      if (w) for (let i = 0; i < n; i++) out[i * 4 + 3] = w;
    });
    this.pos = texel(geo.pos, 3, 0);
    this.nrm = texel(geo.nrm, 3, 0);
    this.idx = texel(geo.idx, 4, 0);
    this.wgt = texel(geo.wgt, 4, 0);
    this.maskTex = texel(new Float32Array(n), 1, 0);
    this.statics.push(this.pos, this.nrm, this.idx, this.wgt, this.maskTex);
    this.morphCount = geo.morphs?.pos.length ?? 0;
    if (geo.morphs && this.morphCount > 0) {
      const layer = DATA_WIDTH * this.height * 4;
      const fill = (src: Float32Array[]): Float32Array => {
        const out = new Float32Array(layer * src.length);
        src.forEach((d, k) => {
          for (let i = 0; i < n; i++) {
            out[k * layer + i * 4] = d[i * 3] as number;
            out[k * layer + i * 4 + 1] = d[i * 3 + 1] as number;
            out[k * layer + i * 4 + 2] = d[i * 3 + 2] as number;
          }
        });
        return out;
      };
      this.morphTex = arrayTexture(fill(geo.morphs.pos), DATA_WIDTH, this.height, this.morphCount);
      if (geo.morphs.nrm) this.morphNTex = arrayTexture(fill(geo.morphs.nrm), DATA_WIDTH, this.height, this.morphCount);
      this.rtP = target(DATA_WIDTH, this.height, 3);
      this.matP = pass(PASS_MORPH, {
        uCount: u(n), uWidth: u(DATA_WIDTH), tPos: u(this.pos), tNrm: u(this.nrm),
        tMorph: u<THREE.Texture>(this.morphTex), tMorphN: u<THREE.Texture>(this.morphNTex ?? this.holdArray),
        uActive: u(0), uHasN: u(this.morphNTex ? 1 : 0), uMorphIdx: u(new Float32Array(MORPH_ACTIVE)), uMorphW: u(new Float32Array(MORPH_ACTIVE)),
      });
    }
    this.nbr = this.list = this.delta = this.nlocal = this.smooth = this.omega = this.rep = this.hold;
    this.rtA = target(DATA_WIDTH, this.height, 2);
    this.rtM = target(DATA_WIDTH, this.height, 3);
    this.rtD = target(DATA_WIDTH, this.height, 1);
    const size = { uCount: u(n), uWidth: u(DATA_WIDTH) };
    this.matA = pass(PASS_SKIN, { ...size, tPos: u(this.pos), tNrm: u(this.nrm), tIdx: u(this.idx), tWgt: u(this.wgt), boneTexture: u<THREE.Texture>(this.hold), uDqTex: u<THREE.Texture>(this.hold), uMode: u(0), uHasScale: u(0), uUseMask: u(0), tMask: u(this.maskTex) });
    this.matM = pass(PASS_DDM, { ...size, tOmega: u<THREE.Texture>(this.hold), tSm: u<THREE.Texture>(this.hold), tDelta: u<THREE.Texture>(this.hold), boneTexture: u<THREE.Texture>(this.hold), uKeep: u(1), tOff: u<THREE.Texture>(this.hold), uHasOff: u(0) });
    this.matD = pass(PASS_HEAT, { ...size, tPose: u<THREE.Texture>(this.hold), tPos: u(this.pos), tNbr: u<THREE.Texture>(this.hold), tList: u<THREE.Texture>(this.hold) });
  }

  get ready(): boolean {
    return this.pack !== null;
  }

  get skinned(): THREE.Texture {
    return this.rtA.textures[0] as THREE.Texture;
  }

  get frameTextures(): [THREE.Texture, THREE.Texture] {
    return [this.rtM.textures[0] as THREE.Texture, this.rtM.textures[1] as THREE.Texture];
  }

  get heat(): THREE.Texture {
    return this.rtD.texture;
  }

  setPack(pack: PackData, skin: SkinPack): void {
    for (const t of this.packTextures) t.dispose();
    this.packTextures.length = 0;
    const n = this.geo.count;
    const keep = (t: THREE.DataTexture): THREE.DataTexture => { this.packTextures.push(t); return t; };
    const vec3 = (src: Float32Array): THREE.DataTexture => keep(packed(n, (o) => { for (let i = 0; i < n; i++) { o[i * 4] = src[i * 3] as number; o[i * 4 + 1] = src[i * 3 + 1] as number; o[i * 4 + 2] = src[i * 3 + 2] as number; } }));
    this.nbr = keep(packed(n, (o) => {
      for (let i = 0; i < n; i++) {
        const a = pack.nbrOff[i] as number;
        o[i * 4] = a; o[i * 4 + 1] = (pack.nbrOff[i + 1] as number) - a;
      }
    }));
    this.list = keep(packed(Math.ceil(pack.nbr.length / 4), (o) => { for (let i = 0; i < pack.nbr.length; i++) o[i] = pack.nbr[i] as number; }));
    this.delta = vec3(skin.delta);
    this.nlocal = vec3(skin.normal);
    this.smooth = vec3(skin.smoothed);
    const omega = new THREE.DataTexture(skin.omega, OMEGA_WIDTH, skin.omegaHeight, THREE.RGBAFormat, THREE.FloatType);
    omega.minFilter = THREE.NearestFilter;
    omega.magFilter = THREE.NearestFilter;
    omega.generateMipmaps = false;
    omega.unpackAlignment = 1;
    omega.needsUpdate = true;
    this.omega = keep(omega);
    this.rep = keep(packed(n, (o) => { for (let i = 0; i < n; i++) o[i * 4] = pack.rep[i] as number; }));
    this.keep = pack.keep;
    this.pack = pack;
    this.version++;
  }

  setMask(values: Float32Array | null): void {
    const out = this.maskTex.image.data as Float32Array;
    out.fill(0);
    if (values) for (let i = 0; i < this.geo.count; i++) out[i * 4] = values[i] ?? 0;
    this.maskTex.needsUpdate = true;
  }

  private draw(mat: THREE.Material, rt: THREE.WebGLRenderTarget): void {
    quad.material = mat;
    this.renderer.setRenderTarget(rt);
    this.renderer.render(scene, camera);
  }

  run(o: RunOptions): void {
    const r = this.renderer;
    const prevTarget = r.getRenderTarget();
    const prevClear = r.autoClear;
    r.autoClear = false;
    const pack = this.pack;
    const mush = pack !== null && o.dm;
    let restPos: THREE.Texture = this.pos;
    let restNrm: THREE.Texture = this.nrm;
    this.offset = null;
    if (this.matP && this.rtP && o.morph && o.morph.count > 0) {
      const p = this.matP.uniforms;
      (p.uActive as THREE.IUniform).value = o.morph.count;
      ((p.uMorphIdx as THREE.IUniform).value as Float32Array).set(o.morph.idx);
      ((p.uMorphW as THREE.IUniform).value as Float32Array).set(o.morph.w);
      this.draw(this.matP, this.rtP);
      restPos = this.rtP.textures[0] as THREE.Texture;
      restNrm = this.rtP.textures[1] as THREE.Texture;
      this.offset = this.rtP.textures[2] as THREE.Texture;
    }
    if (mush) {
      const m = this.matM.uniforms;
      (m.tOmega as THREE.IUniform).value = this.omega;
      (m.tSm as THREE.IUniform).value = this.smooth;
      (m.tDelta as THREE.IUniform).value = this.delta;
      (m.tOff as THREE.IUniform).value = this.offset ?? this.hold;
      (m.uHasOff as THREE.IUniform).value = this.offset ? 1 : 0;
      (m.boneTexture as THREE.IUniform).value = o.boneTexture;
      (m.uKeep as THREE.IUniform).value = this.keep;
      this.draw(this.matM, this.rtM);
    } else {
      const a = this.matA.uniforms;
      (a.tPos as THREE.IUniform).value = restPos;
      (a.tNrm as THREE.IUniform).value = restNrm;
      (a.boneTexture as THREE.IUniform).value = o.boneTexture;
      (a.uDqTex as THREE.IUniform).value = o.dqTexture;
      (a.uMode as THREE.IUniform).value = o.skinMode;
      (a.uHasScale as THREE.IUniform).value = o.hasScale;
      (a.uUseMask as THREE.IUniform).value = o.mask ?? 0;
      this.draw(this.matA, this.rtA);
    }
    if (pack && o.heat) {
      const d = this.matD.uniforms;
      (d.tPos as THREE.IUniform).value = restPos;
      (d.tPose as THREE.IUniform).value = mush ? this.rtM.textures[2] : this.rtA.textures[0];
      (d.tNbr as THREE.IUniform).value = this.nbr;
      (d.tList as THREE.IUniform).value = this.list;
      this.draw(this.matD, this.rtD);
    }
    r.setRenderTarget(prevTarget);
    r.autoClear = prevClear;
  }

  private read(rt: THREE.WebGLRenderTarget, index: number): Float32Array {
    const out = new Float32Array(DATA_WIDTH * this.height * 4);
    this.renderer.readRenderTargetPixels(rt, 0, 0, DATA_WIDTH, this.height, out, undefined, index);
    const flat = new Float32Array(this.geo.count * 3);
    for (let i = 0; i < this.geo.count; i++) { flat[i * 3] = out[i * 4] as number; flat[i * 3 + 1] = out[i * 4 + 1] as number; flat[i * 3 + 2] = out[i * 4 + 2] as number; }
    return flat;
  }

  readSkin(): { positions: Float32Array; normals: Float32Array } {
    return { positions: this.read(this.rtA, 0), normals: this.read(this.rtA, 1) };
  }

  readMush(): { positions: Float32Array; normals: Float32Array } | null {
    if (!this.pack) return null;
    if (!this.rtE) {
      this.rtE = target(DATA_WIDTH, this.height, 2);
      this.matE = pass(PASS_RESOLVE, { uCount: u(this.geo.count), uWidth: u(DATA_WIDTH), tRep: u<THREE.Texture>(this.hold), tQ: u<THREE.Texture>(this.hold), tR: u<THREE.Texture>(this.hold), tDelta: u<THREE.Texture>(this.hold), tNLocal: u<THREE.Texture>(this.hold), tOff: u<THREE.Texture>(this.hold), uHasOff: u(0) });
    }
    const e = (this.matE as THREE.RawShaderMaterial).uniforms;
    (e.tRep as THREE.IUniform).value = this.rep;
    (e.tQ as THREE.IUniform).value = this.rtM.textures[0];
    (e.tR as THREE.IUniform).value = this.rtM.textures[1];
    (e.tDelta as THREE.IUniform).value = this.delta;
    (e.tNLocal as THREE.IUniform).value = this.nlocal;
    (e.tOff as THREE.IUniform).value = this.offset ?? this.hold;
    (e.uHasOff as THREE.IUniform).value = this.offset ? 1 : 0;
    const prev = this.renderer.getRenderTarget();
    const clear = this.renderer.autoClear;
    this.renderer.autoClear = false;
    this.draw(this.matE as THREE.Material, this.rtE);
    this.renderer.setRenderTarget(prev);
    this.renderer.autoClear = clear;
    return { positions: this.read(this.rtE, 0), normals: this.read(this.rtE, 1) };
  }

  readHeat(): Float32Array {
    const out = new Float32Array(DATA_WIDTH * this.height * 4);
    this.renderer.readRenderTargetPixels(this.rtD, 0, 0, DATA_WIDTH, this.height, out, undefined, 0);
    const flat = new Float32Array(this.geo.count);
    for (let i = 0; i < this.geo.count; i++) flat[i] = out[i * 4] as number;
    return flat;
  }

  dispose(): void {
    for (const t of [...this.statics, ...this.packTextures, this.hold, this.holdArray, ...(this.morphTex ? [this.morphTex] : []), ...(this.morphNTex ? [this.morphNTex] : [])]) t.dispose();
    for (const rt of [this.rtA, this.rtM, this.rtD, ...(this.rtE ? [this.rtE] : []), ...(this.rtP ? [this.rtP] : [])]) rt.dispose();
    for (const m of [this.matA, this.matM, this.matD, ...(this.matE ? [this.matE] : []), ...(this.matP ? [this.matP] : [])]) m.dispose();
  }
}
