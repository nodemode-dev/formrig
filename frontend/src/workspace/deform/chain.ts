import * as THREE from 'three';
import { DATA_WIDTH, PASS_FRAME, PASS_HEAT, PASS_RESOLVE, PASS_SKIN, PASS_SMOOTH, PASS_VERTEX } from './glsl';
import type { PackData } from './pack';

export interface ChainGeometry {
  count: number;
  pos: Float32Array;
  nrm: Float32Array;
  idx: Float32Array;
  wgt: Float32Array;
}

export interface RunOptions {
  skinMode: 0 | 1;
  hasScale: 0 | 1;
  dm: boolean;
  heat: boolean;
  iterations: number;
  step: number;
  boneTexture: THREE.Texture;
  dqTexture: THREE.Texture;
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
  private readonly packTextures: THREE.DataTexture[] = [];
  private nbr: THREE.Texture;
  private list: THREE.Texture;
  private tri: THREE.Texture;
  private delta: THREE.Texture;
  private nlocal: THREE.Texture;
  private rep: THREE.Texture;
  private readonly hold = placeholder();
  private readonly rtA: THREE.WebGLRenderTarget;
  private readonly rtS: THREE.WebGLRenderTarget[];
  private readonly rtC: THREE.WebGLRenderTarget;
  private readonly rtD: THREE.WebGLRenderTarget;
  private rtE: THREE.WebGLRenderTarget | null = null;
  private readonly matA: THREE.RawShaderMaterial;
  private readonly matB: THREE.RawShaderMaterial;
  private readonly matC: THREE.RawShaderMaterial;
  private readonly matD: THREE.RawShaderMaterial;
  private matE: THREE.RawShaderMaterial | null = null;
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
    this.statics.push(this.pos, this.nrm, this.idx, this.wgt);
    this.nbr = this.list = this.tri = this.delta = this.nlocal = this.rep = this.hold;
    this.rtA = target(DATA_WIDTH, this.height, 2);
    this.rtS = [target(DATA_WIDTH, this.height, 1), target(DATA_WIDTH, this.height, 1)];
    this.rtC = target(DATA_WIDTH, this.height, 4);
    this.rtD = target(DATA_WIDTH, this.height, 1);
    const size = { uCount: u(n), uWidth: u(DATA_WIDTH) };
    this.matA = pass(PASS_SKIN, { ...size, tPos: u(this.pos), tNrm: u(this.nrm), tIdx: u(this.idx), tWgt: u(this.wgt), boneTexture: u<THREE.Texture>(this.hold), uDqTex: u<THREE.Texture>(this.hold), uMode: u(0), uHasScale: u(0) });
    this.matB = pass(PASS_SMOOTH, { ...size, tSrc: u<THREE.Texture>(this.hold), tNbr: u<THREE.Texture>(this.hold), tList: u<THREE.Texture>(this.hold), uStep: u(0.5) });
    this.matC = pass(PASS_FRAME, { ...size, tSrc: u<THREE.Texture>(this.hold), tNbr: u<THREE.Texture>(this.hold), tList: u<THREE.Texture>(this.hold), tTri: u<THREE.Texture>(this.hold), tDelta: u<THREE.Texture>(this.hold) });
    this.matD = pass(PASS_HEAT, { ...size, tPose: u<THREE.Texture>(this.hold), tPos: u(this.pos), tNbr: u<THREE.Texture>(this.hold), tList: u<THREE.Texture>(this.hold) });
  }

  get ready(): boolean {
    return this.pack !== null;
  }

  get skinned(): THREE.Texture {
    return this.rtA.textures[0] as THREE.Texture;
  }

  get frameTextures(): [THREE.Texture, THREE.Texture, THREE.Texture] {
    return [this.rtC.textures[0] as THREE.Texture, this.rtC.textures[1] as THREE.Texture, this.rtC.textures[2] as THREE.Texture];
  }

  get heat(): THREE.Texture {
    return this.rtD.texture;
  }

  setPack(pack: PackData, delta: Float32Array = pack.delta): void {
    for (const t of this.packTextures) t.dispose();
    this.packTextures.length = 0;
    const n = this.geo.count;
    const keep = (t: THREE.DataTexture): THREE.DataTexture => { this.packTextures.push(t); return t; };
    this.nbr = keep(packed(n, (o) => {
      for (let i = 0; i < n; i++) {
        const a = pack.nbrOff[i] as number;
        const b = pack.nbrOff[i + 1] as number;
        const c = pack.triOff[i] as number;
        const d = pack.triOff[i + 1] as number;
        o[i * 4] = a; o[i * 4 + 1] = b - a; o[i * 4 + 2] = c; o[i * 4 + 3] = d - c;
      }
    }));
    this.list = keep(packed(Math.ceil(pack.nbr.length / 4), (o) => { for (let i = 0; i < pack.nbr.length; i++) o[i] = pack.nbr[i] as number; }));
    this.tri = keep(packed(pack.tri.length / 3, (o) => {
      for (let i = 0; i < pack.tri.length / 3; i++) {
        o[i * 4] = pack.tri[i * 3] as number; o[i * 4 + 1] = pack.tri[i * 3 + 1] as number; o[i * 4 + 2] = pack.tri[i * 3 + 2] as number;
      }
    }));
    this.delta = keep(packed(n, (o) => { for (let i = 0; i < n; i++) { o[i * 4] = delta[i * 3] as number; o[i * 4 + 1] = delta[i * 3 + 1] as number; o[i * 4 + 2] = delta[i * 3 + 2] as number; } }));
    this.nlocal = keep(packed(n, (o) => { for (let i = 0; i < n; i++) { o[i * 4] = pack.normal[i * 3] as number; o[i * 4 + 1] = pack.normal[i * 3 + 1] as number; o[i * 4 + 2] = pack.normal[i * 3 + 2] as number; } }));
    this.rep = keep(packed(n, (o) => { for (let i = 0; i < n; i++) o[i * 4] = pack.rep[i] as number; }));
    this.pack = pack;
    this.version++;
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
    const a = this.matA.uniforms;
    (a.boneTexture as THREE.IUniform).value = o.boneTexture;
    (a.uDqTex as THREE.IUniform).value = o.dqTexture;
    (a.uMode as THREE.IUniform).value = o.skinMode;
    (a.uHasScale as THREE.IUniform).value = o.hasScale;
    this.draw(this.matA, this.rtA);
    const pack = this.pack;
    if (pack && o.dm) {
      let src: THREE.Texture = this.rtA.textures[0] as THREE.Texture;
      const b = this.matB.uniforms;
      (b.tNbr as THREE.IUniform).value = this.nbr;
      (b.tList as THREE.IUniform).value = this.list;
      (b.uStep as THREE.IUniform).value = o.step;
      for (let i = 0; i < o.iterations; i++) {
        const out = this.rtS[i % 2] as THREE.WebGLRenderTarget;
        (b.tSrc as THREE.IUniform).value = src;
        this.draw(this.matB, out);
        src = out.texture;
      }
      const c = this.matC.uniforms;
      (c.tSrc as THREE.IUniform).value = src;
      (c.tNbr as THREE.IUniform).value = this.nbr;
      (c.tList as THREE.IUniform).value = this.list;
      (c.tTri as THREE.IUniform).value = this.tri;
      (c.tDelta as THREE.IUniform).value = this.delta;
      this.draw(this.matC, this.rtC);
    }
    if (pack && o.heat) {
      const d = this.matD.uniforms;
      (d.tPose as THREE.IUniform).value = o.dm ? this.rtC.textures[3] : this.rtA.textures[0];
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
      this.matE = pass(PASS_RESOLVE, { uCount: u(this.geo.count), uWidth: u(DATA_WIDTH), tRep: u<THREE.Texture>(this.hold), tSp: u<THREE.Texture>(this.hold), tT: u<THREE.Texture>(this.hold), tN: u<THREE.Texture>(this.hold), tDelta: u<THREE.Texture>(this.hold), tNLocal: u<THREE.Texture>(this.hold) });
    }
    const e = (this.matE as THREE.RawShaderMaterial).uniforms;
    (e.tRep as THREE.IUniform).value = this.rep;
    (e.tSp as THREE.IUniform).value = this.rtC.textures[0];
    (e.tT as THREE.IUniform).value = this.rtC.textures[1];
    (e.tN as THREE.IUniform).value = this.rtC.textures[2];
    (e.tDelta as THREE.IUniform).value = this.delta;
    (e.tNLocal as THREE.IUniform).value = this.nlocal;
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
    for (const t of [...this.statics, ...this.packTextures, this.hold]) t.dispose();
    for (const rt of [this.rtA, ...this.rtS, this.rtC, this.rtD, ...(this.rtE ? [this.rtE] : [])]) rt.dispose();
    for (const m of [this.matA, this.matB, this.matC, this.matD, ...(this.matE ? [this.matE] : [])]) m.dispose();
  }
}
