import * as THREE from 'three';
import type { GLTFParser } from 'three/addons/loaders/GLTFLoader.js';
import { MeshChain, placeholder } from './chain';
import { MeshDeform, type MeshHost } from './mesh';
import { toSkinSpace, type PackData } from './pack';
import { deformStore, type DeformMethod, type ViewState } from './store';

export { deformStore } from './store';
export type { DeformMethod, DeformNotice, ViewState } from './store';

const NO_ASSOC = Number.MAX_SAFE_INTEGER;

function orderMeshes(root: THREE.Object3D, parser: GLTFParser): THREE.Mesh[] {
  const json = (parser as unknown as { json?: { meshes?: Array<{ primitives?: Array<{ attributes?: { POSITION?: number } }> }> } }).json;
  const list: Array<{ mesh: THREE.Mesh; group: number }> = [];
  root.traverse((o) => {
    if (!(o instanceof THREE.Mesh)) return;
    const ref = parser.associations.get(o) as { meshes?: number; primitives?: number } | undefined;
    const accessor = json?.meshes?.[ref?.meshes ?? -1]?.primitives?.[ref?.primitives ?? 0]?.attributes?.POSITION;
    list.push({ mesh: o, group: accessor ?? NO_ASSOC });
  });
  list.sort((a, b) => a.group - b.group);
  return list.map((x) => x.mesh);
}

export class DeformPreview implements MeshHost {
  readonly floatTargets: boolean;
  private meshes: MeshDeform[] = [];
  private readonly views = new Map<THREE.Camera, ViewState>();
  private anchor: MeshChain | null = null;
  private generation = 0;

  constructor(readonly renderer: THREE.WebGLRenderer, private readonly request: () => void) {
    this.floatTargets = renderer.extensions.has('EXT_color_buffer_float');
    deformStore.report({ floatTargets: this.floatTargets, notice: this.floatTargets ? 'none' : 'no_float' });
    if (this.floatTargets) this.warm();
    deformStore.onChange(() => this.request());
    deformStore.onSettings(() => this.request());
    if (import.meta.env.DEV) this.expose();
  }

  stateFor(camera: THREE.Camera): ViewState {
    return this.views.get(camera) ?? deformStore.view;
  }

  setView(camera: THREE.Camera, state: ViewState | null): void {
    if (state) this.views.set(camera, state);
    else this.views.delete(camera);
    this.request();
  }

  draw(): void {
    this.request();
  }

  private warm(): void {
    try {
      const geo = {
        count: 3,
        pos: new Float32Array([0, 0, 0, 1, 0, 0, 0, 1, 0]),
        nrm: new Float32Array([0, 0, 1, 0, 0, 1, 0, 0, 1]),
        idx: new Float32Array(12),
        wgt: new Float32Array([1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0]),
        morphs: { pos: [new Float32Array(9)], nrm: null },
      };
      const morph = { count: 1, idx: new Float32Array(32), w: new Float32Array(32) };
      const chain = new MeshChain(this.renderer, geo);
      const bones = new THREE.DataTexture(new Float32Array(64).map((_, i) => (i % 5 === 0 ? 1 : 0)), 4, 4, THREE.RGBAFormat, THREE.FloatType);
      bones.needsUpdate = true;
      const fake: PackData = {
        mesh: 0, vertices: 3, welds: 3, iterations: 1, step: 0.5,
        rep: new Uint32Array([0, 1, 2]),
        nbrOff: new Uint32Array([0, 2, 4, 6]),
        nbr: new Uint32Array([1, 2, 0, 2, 0, 1]),
        smoothed: new Float32Array(9), delta: new Float32Array(9), normal: new Float32Array(9),
        keep: 1, omega: new Float32Array(33),
      };
      chain.setPack(fake, toSkinSpace(fake, new THREE.Matrix4()));
      const dq = placeholder();
      for (const skinMode of [0, 1] as const) {
        for (const dm of [false, true]) chain.run({ skinMode, hasScale: 0, dm, heat: true, boneTexture: bones, dqTexture: dq, morph });
      }
      bones.dispose();
      dq.dispose();
      this.anchor = chain;
    } catch {
      deformStore.report({ floatTargets: false, notice: 'no_float' });
    }
  }

  attach(root: THREE.Object3D, parser: GLTFParser): void {
    orderMeshes(root, parser).forEach((mesh, index) => {
      if (mesh instanceof THREE.SkinnedMesh && !Array.isArray(mesh.material)) this.meshes.push(new MeshDeform(this, mesh, index));
    });
    this.generation++;
  }

  async refreshMasks(): Promise<void> {
    const gen = this.generation;
    const live = this.meshes.slice();
    const painted = await Promise.all(live.map((m) => m.refreshMask()));
    if (gen !== this.generation) return;
    deformStore.report({ maskPainted: painted.some(Boolean) });
  }

  setMask(index: number, values: Float32Array | null): void {
    this.meshes.find((m) => m.index === index)?.setMask(values);
  }

  release(root: THREE.Object3D | null): void {
    if (!root) return;
    this.generation++;
    this.meshes = this.meshes.filter((m) => {
      if (!root.getObjectById(m.mesh.id)) return true;
      m.dispose();
      return false;
    });
  }

  async ready(scene: THREE.Scene, camera: THREE.Camera, root: THREE.Object3D | null): Promise<void> {
    try {
      await this.renderer.compileAsync(scene, camera);
    } catch {
      return;
    }
    const view = this.stateFor(camera);
    if (!this.floatTargets || (view.method !== 'delta_mush' && !view.heat)) return;
    await Promise.all(this.meshes.map((m) => m.prepare(deformStore.settings)));
    this.frame(camera, root);
  }

  frame(camera: THREE.Camera, root: THREE.Object3D | null): void {
    const view = this.stateFor(camera);
    if (!this.floatTargets || (view.method !== 'delta_mush' && !view.heat)) return;
    root?.updateMatrixWorld(true);
    for (const m of this.meshes) m.run(view, deformStore.settings);
  }

  probe(index: number, method: DeformMethod): { positions: Float32Array; normals: Float32Array } | null {
    return this.meshes.find((m) => m.index === index)?.probe(method) ?? null;
  }

  prepareAll(): Promise<void[]> {
    return Promise.all(this.meshes.map((m) => m.prepare(deformStore.settings)));
  }

  private expose(): void {
    const info = this.renderer.info;
    (window as unknown as Record<string, unknown>).__frgDeform = {
      THREE,
      renderer: this.renderer,
      store: deformStore,
      preview: this,
      loader: () => import('three/addons/loaders/GLTFLoader.js'),
      counts: () => ({ programs: info.programs?.length ?? 0, geometries: info.memory.geometries, textures: info.memory.textures }),
    };
  }
}
