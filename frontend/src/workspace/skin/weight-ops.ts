import { nativeDialogs, pickOpen } from '../../shell/file-dialog';
import { pickFiles, storeFile } from '../retarget/store';
import type { SkinController } from './controller';
import type { Stroke } from './surface';

export type SelectMode = 'off' | 'add' | 'remove';
export type GradientStep = 'off' | 'a' | 'b';

export type Selection = Map<number, Set<number>>

export interface OpResult {
  changed: number;
  skipped: number;
  text: string;
}

export interface TransferInfo {
  matched: number;
  minBefore: number;
  map: Array<{ from: string; to: string }>;
  skipped: number;
}

export interface TransferOptions {
  source: number;
  target: number;
  association: string;
  distance: number;
  angle: number;
  inpaint: boolean;
  smooth: number;
  matching: string;
  file: string;
  fileName: string;
  fileMesh: number;
  fileMeshes: Array<{ index: number; name: string; vertices: number; skinned: boolean }>;
  fileState: 'none' | 'reading' | 'ready' | 'failed';
  fileError: string;
  fit: boolean;
}

export const FILE_SOURCE = -1;
export const ALL_MESHES = -1;

export interface ToolParams {
  rings: number;
  iterations: number;
  amount: number;
  pasteMode: string;
  missing: string;
  gradType: string;
  gradValue: number;
  gradStrength: number;
  offset: number;
  gain: number;
  steps: number;
  allJoints: boolean;
}

const MATCHING: Record<string, string[]> = {
  name: ['name', 'hierarchy', 'closest_joint'],
  exact: ['name'],
  bone: ['closest_bone'],
};

export const MATCHINGS = Object.keys(MATCHING);

function rec(v: unknown): Record<string, unknown> {
  return v && typeof v === 'object' && !Array.isArray(v) ? (v as Record<string, unknown>) : {};
}

function count(r: Record<string, unknown>, ...keys: string[]): number {
  for (const k of keys) { const v = r[k]; if (typeof v === 'number' && Number.isFinite(v)) return v; if (Array.isArray(v)) return v.length; }
  return 0;
}

function readMap(v: unknown): Array<{ from: string; to: string }> {
  const out: Array<{ from: string; to: string }> = [];
  const name = (x: unknown): string => (typeof x === 'string' ? x : typeof x === 'number' ? String(x) : '');
  if (Array.isArray(v)) {
    for (const item of v) {
      const r = rec(item);
      const from = name(r.source ?? r.from ?? r.src);
      const to = name(r.target ?? r.to ?? r.dst);
      if (from || to) out.push({ from, to });
    }
  } else {
    for (const [k, x] of Object.entries(rec(v))) out.push({ from: k, to: Array.isArray(x) ? x.map(name).join(', ') : name(x) });
  }
  return out;
}

export class WeightOps {
  selectMode: SelectMode = 'off';
  selection: Selection | null = null;
  gradient: GradientStep = 'off';
  mesh = ALL_MESHES;
  copied = 0;
  targets: number[] = [];
  last: OpResult | null = null;
  transfer: TransferInfo | null = null;
  params: ToolParams = {
    rings: 1, iterations: 1, amount: 1, pasteMode: 'single_to_all', missing: 'error',
    gradType: 'linear', gradValue: 1, gradStrength: 1, offset: 0, gain: 1, steps: 5, allJoints: false,
  };
  xfer: TransferOptions = { source: 0, target: 1, association: 'closest_point', distance: 0, angle: 35, inpaint: true, smooth: 3, matching: 'name', file: '', fileName: '', fileMesh: 0, fileMeshes: [], fileState: 'none', fileError: '', fit: true };
  private from: number[] | null = null;

  constructor(private readonly ctl: SkinController) {}

  get selecting(): boolean { return this.selectMode !== 'off'; }

  get picking(): boolean { return this.gradient !== 'off'; }

  get meshCount(): number { return this.ctl.summary?.meshes.length ?? 0; }

  get activeMesh(): number {
    return this.mesh < 0 ? ALL_MESHES : Math.min(this.mesh, Math.max(0, this.meshCount - 1));
  }

  get selectedCount(): number {
    let n = 0;
    for (const v of this.selection?.values() ?? []) n += v.size;
    return n;
  }

  get selectedMeshes(): number {
    return this.selection?.size ?? 0;
  }

  reset(): void {
    this.selection = null;
    this.gradient = 'off';
    this.from = null;
    this.copied = 0;
    this.targets = [];
    this.last = null;
    this.transfer = null;
    this.ctl.surface.setSelection(null);
    this.ctl.emit();
  }

  setMesh(i: number): void {
    this.mesh = i;
    this.ctl.emit();
  }

  setSelectMode(mode: SelectMode): void {
    this.selectMode = mode;
    if (mode !== 'off') this.gradient = 'off';
    this.ctl.emit();
  }

  clear(): void {
    this.selection = null;
    this.ctl.surface.setSelection(null);
    this.ctl.emit();
  }

  private merged(stroke: Stroke, remove: boolean): Selection | null {
    const out: Selection = new Map();
    for (const [m, verts] of this.selection ?? []) out.set(m, new Set(verts));
    for (const [m, hit] of stroke) {
      const verts = out.get(m) ?? new Set<number>();
      for (const v of hit.keys()) { if (remove) verts.delete(v); else verts.add(v); }
      if (verts.size) out.set(m, verts); else out.delete(m);
    }
    return out.size ? out : null;
  }

  live(stroke: Stroke, remove: boolean): void {
    this.ctl.surface.setSelection(this.merged(stroke, remove));
  }

  commit(stroke: Stroke, remove: boolean): void {
    this.selection = this.merged(stroke, remove);
    this.ctl.surface.setSelection(this.selection);
    this.ctl.emit();
  }

  startGradient(): void {
    this.gradient = this.gradient === 'off' ? 'a' : 'off';
    this.from = null;
    if (this.gradient !== 'off') this.selectMode = 'off';
    this.ctl.emit();
  }

  pick(point: number[]): void {
    if (this.gradient === 'a') { this.from = point; this.gradient = 'b'; this.ctl.emit(); return; }
    if (this.gradient === 'b' && this.from) {
      const a = this.from;
      this.from = null;
      this.gradient = 'off';
      this.ctl.emit();
      void this.applyGradient(a, point);
    }
  }

  private scopes(): Array<Record<string, unknown>> {
    if (!this.selection) return this.activeMesh === ALL_MESHES ? [{}] : [{ mesh: this.activeMesh }];
    return Array.from(this.selection, ([mesh, verts]) => ({ mesh, vertices: Array.from(verts).sort((a, b) => a - b) }));
  }

  private summarize(raw: unknown): OpResult {
    const r = rec(raw);
    const w = rec(r.weights);
    return { changed: count(w, 'changed'), skipped: count(w, 'skipped'), text: '' };
  }

  private async run(label: string, name: string, args: Record<string, unknown> | ((mesh: number) => Record<string, unknown> | null), scoped = true): Promise<unknown> {
    const make = (scope: Record<string, unknown>): Record<string, unknown> | null => {
      const extra = typeof args === 'function' ? args(Number(scope.mesh)) : args;
      return extra ? { ...(scoped ? scope : {}), ...extra } : null;
    };
    const list = (scoped ? this.scopes() : [{}]).map(make).filter((a): a is Record<string, unknown> => a !== null);
    if (!list.length) return undefined;
    const outs = await this.ctl.callMany<unknown>(label, name, list);
    if (outs === undefined) return undefined;
    let changed = 0;
    let skipped = 0;
    for (const o of outs) { const s = this.summarize(o); changed += s.changed; skipped += s.skipped; }
    this.last = { changed, skipped, text: '' };
    this.ctl.emit();
    return outs[outs.length - 1];
  }

  hammer(): Promise<unknown> {
    return this.run('Hammer weights', 'weights.hammer', { rings: this.params.rings, iterations: this.params.iterations });
  }

  move(): Promise<unknown> {
    const source = this.ctl.joint;
    const targets = this.targets.filter((j) => j !== source);
    if (source === null || !targets.length) return Promise.resolve(undefined);
    return this.run('Move weights', 'weights.move', { source, targets, amount: this.params.amount });
  }

  addTarget(joint: number): void {
    if (joint === this.ctl.joint || this.targets.includes(joint)) return;
    this.targets = [...this.targets, joint];
    this.ctl.emit();
  }

  dropTarget(joint: number): void {
    this.targets = this.targets.filter((j) => j !== joint);
    this.ctl.emit();
  }

  async copy(): Promise<void> {
    const only = this.selection?.size === 1 ? this.selection.entries().next().value : undefined;
    if (!only) return;
    const out = await this.ctl.call<unknown>('Copy weights', 'weights.copy', { mesh: only[0], vertices: Array.from(only[1]).sort((a, b) => a - b) });
    if (out === undefined) return;
    this.copied = count(rec(out), 'rows', 'count');
    this.ctl.emit();
  }

  paste(): Promise<unknown> {
    return this.run('Paste weights', 'weights.paste', { mode: this.params.pasteMode, missing_influence: this.params.missing });
  }

  async chooseFile(): Promise<void> {
    let path: string | null = null;
    let name = '';
    try {
      if (nativeDialogs()) {
        path = await pickOpen('model');
        name = path ? (path.split(/[\\/]/).pop() ?? path) : '';
      } else {
        const files = await pickFiles(false, '.glb,.gltf,.fbx');
        const file = files[0];
        if (file) { const stored = await storeFile(file); path = stored.path; name = stored.name; }
      }
    } catch (err) {
      this.ctl.notify(err instanceof Error ? err.message : String(err));
      return;
    }
    if (!path) return;
    this.xfer.file = path;
    this.xfer.fileName = name;
    this.xfer.fileMesh = 0;
    this.xfer.fileMeshes = [];
    this.xfer.fileState = this.ctl.has('weights.source_meshes') ? 'reading' : 'failed';
    this.xfer.fileError = '';
    this.ctl.emit();
    if (!this.ctl.has('weights.source_meshes')) return;
    try {
      const r = rec(await this.ctl.ask<unknown>('weights.source_meshes', { file: path }));
      const list = Array.isArray(r.meshes) ? r.meshes : [];
      if (this.xfer.file !== path) return;
      this.xfer.fileMeshes = list.map((m, i) => { const x = rec(m); return { index: typeof x.index === 'number' ? x.index : i, name: typeof x.name === 'string' ? x.name : '', vertices: typeof x.vertices === 'number' ? x.vertices : 0, skinned: x.skinned === true }; });
      this.xfer.fileMesh = this.xfer.fileMeshes.find((m) => m.skinned)?.index ?? this.xfer.fileMeshes[0]?.index ?? 0;
      this.xfer.fileState = 'ready';
    } catch (err) {
      if (this.xfer.file !== path) return;
      this.xfer.fileMeshes = [];
      this.xfer.fileState = 'failed';
      this.xfer.fileError = err instanceof Error ? err.message : String(err);
    }
    this.ctl.emit();
  }

  async applyTransfer(): Promise<void> {
    const x = this.xfer;
    const fromFile = x.source === FILE_SOURCE;
    if (fromFile ? !x.file : x.source === x.target) return;
    const args: Record<string, unknown> = {
      source_mesh: fromFile ? x.fileMesh : x.source, target_mesh: x.target, surface_association: x.association,
      max_normal_angle: x.angle, inpaint: x.inpaint, smooth_iterations: x.smooth, influence_association: MATCHING[x.matching] ?? MATCHING.name,
    };
    if (x.distance > 0) args.max_distance = x.distance;
    if (fromFile) { args.source_file = x.file; args.align = x.fit ? 'auto' : 'none'; }
    const out = await this.run('Transfer weights', 'weights.transfer', args, false);
    if (out === undefined) return;
    const r = rec(out);
    this.transfer = {
      matched: typeof r.matched_fraction === 'number' ? r.matched_fraction : 0,
      minBefore: typeof r.min_before_clamp === 'number' ? r.min_before_clamp : 0,
      map: readMap(r.influence_map),
      skipped: count(r, 'skipped'),
    };
    this.ctl.emit();
  }

  private applyGradient(a: number[], b: number[]): Promise<unknown> {
    const joint = this.ctl.joint;
    if (joint === null) return Promise.resolve(undefined);
    const p = this.params;
    const view = this.ctl.screenView();
    if (!view) return Promise.resolve(undefined);
    return this.run('Gradient', 'weights.gradient', { joint, point_a: a, point_b: b, type: p.gradType, value: p.gradValue, strength: p.gradStrength, space: 'screen', view });
  }

  invert(): Promise<unknown> {
    const joint = this.ctl.joint;
    if (joint === null) return Promise.resolve(undefined);
    return this.run('Invert weights', 'weights.invert', { joint });
  }

  levels(): Promise<unknown> {
    const joint = this.ctl.joint;
    if (joint === null) return Promise.resolve(undefined);
    return this.run('Levels', 'weights.levels', { joint, offset: this.params.offset, gain: this.params.gain });
  }

  quantize(): Promise<unknown> {
    const p = this.params;
    const joint = this.ctl.joint;
    if (!p.allJoints && joint === null) return Promise.resolve(undefined);
    return this.run('Quantize weights', 'weights.quantize', { steps: p.steps, ...(p.allJoints ? {} : { joint }) });
  }
}
