import type * as THREE from 'three';
import { poseModel } from '../../controls/pose-apply';
import type { ExprRec, MorphMeshRec } from './types';

export const keyOf = (mesh: number, name: string): string => `${mesh}|${name}`;

export class ShapePreview {
  readonly weights = new Map<string, number>();
  readonly exprs = new Map<string, number>();
  version = 0;
  private applied = new Map<string, number>();
  private meshes: MorphMeshRec[] = [];
  private expressions: ExprRec[] = [];
  private redraw: () => void = () => undefined;

  bind(redraw: () => void): void { this.redraw = redraw; }

  setCatalog(meshes: MorphMeshRec[], expressions: ExprRec[]): void {
    this.meshes = meshes;
    this.expressions = expressions;
    const live = new Set(meshes.flatMap((m) => m.morphs.map((x) => keyOf(m.mesh, x.name))));
    for (const k of Array.from(this.weights.keys())) if (!live.has(k)) this.weights.delete(k);
    const names = new Set(expressions.map((e) => e.name));
    for (const k of Array.from(this.exprs.keys())) if (!names.has(k)) this.exprs.delete(k);
  }

  threeMesh(mesh: number): THREE.Mesh | null {
    return poseModel.meshes[mesh] ?? null;
  }

  slot(mesh: number, name: string): number {
    const m = this.threeMesh(mesh);
    if (!m?.morphTargetInfluences) return -1;
    const dict = m.morphTargetDictionary;
    if (dict && typeof dict[name] === 'number') return dict[name] as number;
    const entry = this.meshes.find((x) => x.mesh === mesh)?.morphs.find((x) => x.name === name);
    return entry && entry.index < m.morphTargetInfluences.length ? entry.index : -1;
  }

  private combined(): Map<string, number> {
    const out = new Map<string, number>();
    for (const [k, v] of this.weights) if (v !== 0) out.set(k, v);
    for (const e of this.expressions) {
      const v = this.exprs.get(e.name) ?? 0;
      if (v === 0) continue;
      for (const m of e.morphs) {
        const k = keyOf(m.mesh, m.name);
        out.set(k, Math.min(1, Math.max(-1, (out.get(k) ?? 0) + v * m.weight)));
      }
    }
    return out;
  }

  apply(): boolean {
    const want = this.combined();
    if (want.size === 0 && this.applied.size === 0) return false;
    const next = new Map<string, number>();
    for (const [k, v] of want) {
      const [mesh, ...rest] = k.split('|');
      const i = this.slot(Number(mesh), rest.join('|'));
      const inf = this.threeMesh(Number(mesh))?.morphTargetInfluences;
      if (i < 0 || !inf) continue;
      inf[i] = v;
      next.set(k, v);
    }
    for (const k of this.applied.keys()) {
      if (next.has(k)) continue;
      const [mesh, ...rest] = k.split('|');
      const i = this.slot(Number(mesh), rest.join('|'));
      const inf = this.threeMesh(Number(mesh))?.morphTargetInfluences;
      if (i >= 0 && inf) inf[i] = 0;
    }
    this.applied = next;
    return true;
  }

  reset(): void {
    this.applied = new Map();
  }

  set(mesh: number, name: string, value: number): void {
    const k = keyOf(mesh, name);
    if (value === 0) this.weights.delete(k);
    else this.weights.set(k, value);
    this.version++;
    this.apply();
    this.redraw();
  }

  setExpr(name: string, value: number): void {
    if (value === 0) this.exprs.delete(name);
    else this.exprs.set(name, value);
    this.version++;
    this.apply();
    this.redraw();
  }

  clearAll(): void {
    this.weights.clear();
    this.exprs.clear();
    this.version++;
    this.apply();
    this.redraw();
  }

  get active(): boolean {
    return this.weights.size > 0 || this.exprs.size > 0 || this.applied.size > 0;
  }

  rename(mesh: number, from: string, to: string): void {
    const v = this.weights.get(keyOf(mesh, from));
    if (v === undefined) return;
    this.weights.delete(keyOf(mesh, from));
    this.weights.set(keyOf(mesh, to), v);
  }
}
