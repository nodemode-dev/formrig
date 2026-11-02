import { nativeDialogs, pickOpen } from '../../shell/file-dialog';
import { pickFiles, storeFile } from '../retarget/store';
import type { SkinController } from './controller';
import type { Stroke } from './surface';

export type SelectMode = 'off' | 'add' | 'remove';
export type GradientStep = 'off' | 'a' | 'b';

export interface Selection { mesh: number; verts: Set<number> }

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
  fit: boolean;
}

export const FILE_SOURCE = -1;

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
  mesh = 0;
  copied = 0;
  targets: number[] = [];
  last: OpResult | null = null;
  transfer: TransferInfo | null = null;
  params: ToolParams = {
    rings: 1, iterations: 1, amount: 1, pasteMode: 'single_to_all', missing: 'error',
    gradType: 'linear', gradValue: 1, gradStrength: 1, offset: 0, gain: 1, steps: 5, allJoints: false,
  };
  xfer: TransferOptions = { source: 0, target: 1, association: 'closest_point', distance: 0, angle: 35, inpaint: true, smooth: 3, matching: 'name', file: '', fileName: '', fileMesh: 0, fit: true };
  private from: number[] | null = null;

  constructor(private readonly ctl: SkinController) {}

  get selecting(): boolean { return this.selectMode !== 'off'; }

  get picking(): boolean { return this.gradient !== 'off'; }

  get meshCount(): number { return this.ctl.summary?.meshes.length ?? 0; }

  get activeMesh(): number {
    return this.selection ? this.selection.mesh : Math.min(this.mesh, Math.max(0, this.meshCount - 1));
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
    if (this.selection && this.selection.mesh !== i) this.clear();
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
    let mesh = -1;
    let best = 0;
    for (const [m, verts] of stroke) if (verts.size > best) { best = verts.size; mesh = m; }
    const base = this.selection;
    if (mesh < 0) return base;
    const verts = base && base.mesh === mesh ? new Set(base.verts) : new Set<number>();
    for (const v of stroke.get(mesh)?.keys() ?? []) { if (remove) verts.delete(v); else verts.add(v); }
    return verts.size ? { mesh, verts } : null;
  }

  live(stroke: Stroke, remove: boolean): void {
    this.ctl.surface.setSelection(this.merged(stroke, remove));
  }

  commit(stroke: Stroke, remove: boolean): void {
    this.selection = this.merged(stroke, remove);
    if (this.selection) this.mesh = this.selection.mesh;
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

  private scope(): Record<string, unknown> {
    const args: Record<string, unknown> = { mesh: this.activeMesh };
    if (this.selection) args.vertices = Array.from(this.selection.verts).sort((a, b) => a - b);
    return args;
  }

  private summarize(raw: unknown): OpResult {
    const r = rec(raw);
    const w = rec(r.weights);
    return { changed: count(w, 'changed'), skipped: count(w, 'skipped'), text: '' };
  }

  private async run(label: string, name: string, args: Record<string, unknown>): Promise<unknown> {
    const out = await this.ctl.call<unknown>(label, name, args);
    if (out === undefined) return undefined;
    this.last = this.summarize(out);
    this.ctl.emit();
    return out;
  }

  hammer(): Promise<unknown> {
    return this.run('Hammer weights', 'weights.hammer', { ...this.scope(), rings: this.params.rings, iterations: this.params.iterations });
  }

  move(): Promise<unknown> {
    const source = this.ctl.joint;
    if (source === null || !this.targets.length) return Promise.resolve(undefined);
    return this.run('Move weights', 'weights.move', { ...this.scope(), source, targets: this.targets, amount: this.params.amount });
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
    if (!this.selection) return;
    const out = await this.ctl.call<unknown>('Copy weights', 'weights.copy', { mesh: this.selection.mesh, vertices: Array.from(this.selection.verts).sort((a, b) => a - b) });
    if (out === undefined) return;
    this.copied = count(rec(out), 'rows', 'count');
    this.ctl.emit();
  }

  paste(): Promise<unknown> {
    return this.run('Paste weights', 'weights.paste', { ...this.scope(), mode: this.params.pasteMode, missing_influence: this.params.missing });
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
    const out = await this.run('Transfer weights', 'weights.transfer', args);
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
    return this.run('Gradient', 'weights.gradient', { ...this.scope(), joint, point_a: a, point_b: b, type: p.gradType, value: p.gradValue, strength: p.gradStrength, space: 'object' });
  }

  invert(): Promise<unknown> {
    const joint = this.ctl.joint;
    if (joint === null) return Promise.resolve(undefined);
    return this.run('Invert weights', 'weights.invert', { ...this.scope(), joint });
  }

  levels(): Promise<unknown> {
    const joint = this.ctl.joint;
    if (joint === null) return Promise.resolve(undefined);
    return this.run('Levels', 'weights.levels', { ...this.scope(), joint, offset: this.params.offset, gain: this.params.gain });
  }

  quantize(): Promise<unknown> {
    const p = this.params;
    const joint = this.ctl.joint;
    if (!p.allJoints && joint === null) return Promise.resolve(undefined);
    return this.run('Quantize weights', 'weights.quantize', { ...this.scope(), steps: p.steps, ...(p.allJoints ? {} : { joint }) });
  }
}
