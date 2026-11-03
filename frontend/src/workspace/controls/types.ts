export type Side = 'left' | 'right' | 'center';
export type ShapeName = 'circle' | 'square' | 'cube' | 'arrow' | 'sphere' | 'gear' | 'eye' | 'knot' | 'rod';
export type GizmoMode = 'translate' | 'rotate';

export interface AttrInfo {
  name: string;
  kind: 'number' | 'bool' | 'choice';
  value: number | string | boolean;
  min: number;
  max: number;
  options: string[];
}

export interface ControlInfo {
  name: string;
  kind: string;
  shape: ShapeName;
  color: string;
  side: Side;
  layer: string;
  limb: string;
  space: string;
  spaces: string[];
  size: number;
  attrs: AttrInfo[];
  gizmo: GizmoMode;
  t: number[];
  r: number[];
  pinned: boolean;
  index: number;
}

export interface LayerInfo { name: string; visible: boolean }

export type Solver = 'two_bone' | 'leg3' | 'spline' | 'fk';
export type FitMode = 'fixed' | 'stretch' | 'blend';
export type CurveKind = 'bezier' | 'catmull_rom' | 'bspline';
export type EaseKind = 'linear' | 'ease_in' | 'ease_out' | 'ease_in_out';

export const SOLVERS: Solver[] = ['two_bone', 'leg3', 'spline', 'fk'];
export const FITS: FitMode[] = ['fixed', 'stretch', 'blend'];
export const CURVES: CurveKind[] = ['bezier', 'catmull_rom', 'bspline'];
export const EASES: EaseKind[] = ['linear', 'ease_in', 'ease_out', 'ease_in_out'];

export interface LimbSettings {
  solver: Solver;
  coupling_k: number;
  bias: [number, number];
  hock_min: number;
  hock_max: number;
  soft_reach: number;
  stretch: boolean;
  fit: FitMode;
  stretch_amount: number;
  curve: CurveKind;
  even_divisions: boolean;
  twist_start: number;
  twist_end: number;
  twist_ease: EaseKind;
  drag: 'off' | 'fabrik';
  cone: number | null;
  twist_limit: number | null;
  up_mode: UpMode;
  up_vector: [number, number, number];
  up_object: string;
  up_object_end: string;
  up_axis: string;
}

export type UpMode = 'none' | 'scene_up' | 'vector' | 'object' | 'object_rotation';
export const UP_MODES: UpMode[] = ['none', 'scene_up', 'vector', 'object', 'object_rotation'];
export const UP_AXES = ['x', 'y', 'z', '-x', '-y', '-z'];

export interface LimbRecord {
  id: string;
  kind: string;
  side: Side;
  name: string;
  solver: Solver;
  settings: LimbSettings;
}

export interface EyeRanges { inner: number; outer: number; up: number; down: number }

export interface EyeRecord {
  present: boolean;
  enabled: boolean;
  convergence: number;
  head_follow: number;
  distance: number;
  ranges: EyeRanges;
}

export interface PistonRecord {
  name: string;
  body: string;
  rod: string;
  mode: 'fixed' | 'stretch';
  stroke_min: number;
  stroke_max: number;
  max_aim: number;
}

export interface ControlState {
  exists: boolean;
  controls: ControlInfo[];
  layers: LayerInfo[];
  limbs: LimbRecord[];
  eyes: EyeRecord | null;
  pistons: PistonRecord[];
}

export const DEFAULT_LIMB: LimbSettings = {
  solver: 'two_bone', coupling_k: 1, bias: [1, 1], hock_min: 5, hock_max: 160, soft_reach: 0.97, stretch: false,
  fit: 'fixed', stretch_amount: 0, curve: 'catmull_rom', even_divisions: false, twist_start: 0, twist_end: 0, twist_ease: 'linear',
  drag: 'off', cone: null, twist_limit: null, up_mode: 'none', up_vector: [0, 1, 0], up_object: '', up_object_end: '', up_axis: 'y',
};

export const DEFAULT_EYES: EyeRecord = { present: false, enabled: true, convergence: 1, head_follow: 0, distance: 1, ranges: { inner: 20, outer: 30, up: 20, down: 25 } };

export interface PoseJoint { index: number; local: number[]; world: number[] }
export interface PoseMorph { mesh: number; weights: number[] }
export interface PoseControl { name: string; world: number[]; frame?: number[] }

export interface PoseResult {
  joints: PoseJoint[];
  morphs: PoseMorph[];
  controls: PoseControl[];
  seconds?: number;
}

export interface PoseArgs {
  controls?: Record<string, { t?: number[]; r?: number[]; attrs?: Record<string, number | string | boolean> }>;
  clip?: number;
  time?: number;
  joints?: Record<number, { r: number[] }>;
}

export const LAYER_ORDER = ['body', 'arms', 'legs', 'fingers', 'face', 'tweaks'];
export const LAYER_LABEL: Record<string, string> = { body: 'Body', arms: 'Arms', legs: 'Legs', fingers: 'Fingers', face: 'Face', tweaks: 'Tweaks' };

const SHAPES: ShapeName[] = ['circle', 'square', 'cube', 'arrow', 'sphere', 'gear', 'eye', 'knot', 'rod'];
const KIND_SHAPE: Record<string, ShapeName> = { eye_target: 'eye', spline_ctl: 'knot', piston: 'rod' };
const SHAPE_ALIAS: Record<string, ShapeName> = { target: 'eye', piston: 'rod', curve: 'knot', knot: 'knot' };

function asRecord(v: unknown): Record<string, unknown> {
  return v && typeof v === 'object' && !Array.isArray(v) ? (v as Record<string, unknown>) : {};
}

function asString(v: unknown, fallback = ''): string {
  return typeof v === 'string' ? v : fallback;
}

function sideOf(raw: Record<string, unknown>, name: string): Side {
  const s = asString(raw.side).toLowerCase();
  if (s === 'left' || s === 'l') return 'left';
  if (s === 'right' || s === 'r') return 'right';
  if (s === 'center' || s === 'centre' || s === 'c' || s === 'middle') return 'center';
  if (/(^|[._:-])(l|left)([._:-]|$)|_l$|\.l$/i.test(name)) return 'left';
  if (/(^|[._:-])(r|right)([._:-]|$)|_r$|\.r$/i.test(name)) return 'right';
  return 'center';
}

function vec(v: unknown, n: number, unit: number): number[] {
  const out: number[] = Array.from({ length: n }, (_, i) => (i === unit && n === 4 ? 1 : 0));
  if (Array.isArray(v)) v.slice(0, n).forEach((x, i) => { if (typeof x === 'number') out[i] = x; });
  return out;
}

function readAttr(name: string, raw: unknown): AttrInfo | null {
  const r = asRecord(raw);
  const has = 'value' in r || 'min' in r || 'max' in r || 'options' in r;
  const value = has ? r.value : raw;
  if (r.toggle === true && typeof value === 'number') return { name, kind: 'bool', value: value !== 0, min: 0, max: 1, options: [] };
  const options = Array.isArray(r.options) ? r.options.map((o) => String(o)) : [];
  if (typeof value === 'boolean') return { name, kind: 'bool', value, min: 0, max: 1, options };
  if (typeof value === 'string') return { name, kind: 'choice', value, min: 0, max: 1, options: options.length ? options : [value] };
  if (typeof value === 'number' && Number.isFinite(value)) {
    const min = typeof r.min === 'number' ? r.min : 0;
    const max = typeof r.max === 'number' ? r.max : 1;
    return { name, kind: 'number', value, min, max: max > min ? max : min + 1, options };
  }
  return null;
}

function readAttrs(raw: unknown): AttrInfo[] {
  const out: AttrInfo[] = [];
  if (Array.isArray(raw)) {
    for (const item of raw) {
      const r = asRecord(item);
      const name = asString(r.name);
      const a = name ? readAttr(name, r) : null;
      if (a) out.push(a);
    }
  } else {
    for (const [name, v] of Object.entries(asRecord(raw))) {
      const a = readAttr(name, v);
      if (a) out.push(a);
    }
  }
  return out;
}

function defaultGizmo(kind: string): GizmoMode {
  return /^(fk|neck|head|finger|toes|chain)$/.test(kind) ? 'rotate' : 'translate';
}

export function readControls(raw: unknown): ControlInfo[] {
  const list = Array.isArray(raw) ? raw : Object.entries(asRecord(raw)).map(([name, v]) => ({ name, ...asRecord(v) }));
  const out: ControlInfo[] = [];
  for (const item of list) {
    const r = asRecord(item);
    const name = asString(r.name);
    if (!name) continue;
    const kind = asString(r.kind, 'fk').toLowerCase();
    const named = asString(r.shape);
    const shape = (SHAPES.includes(named as ShapeName) ? named : SHAPE_ALIAS[named] ?? KIND_SHAPE[kind] ?? 'circle') as ShapeName;
    const mode = asString(r.gizmo ?? r.mode).toLowerCase();
    const spaces = Array.isArray(r.spaces) ? r.spaces.map((s) => String(s)) : [];
    const space = asString(r.space ?? r.parent_space);
    out.push({
      name,
      kind,
      shape: SHAPES.includes(shape) ? shape : 'circle',
      color: asString(r.color ?? r.colour ?? r.color_token),
      side: sideOf(r, name),
      layer: asString(r.layer, 'body').toLowerCase(),
      limb: asString(r.limb ?? r.group, ''),
      space,
      spaces: spaces.length || !space ? spaces : [space],
      size: typeof r.size === 'number' && r.size > 0 ? r.size : typeof r.scale === 'number' && r.scale > 0 ? r.scale : 1,
      attrs: readAttrs(r.attrs ?? r.attributes),
      gizmo: mode === 'translate' || mode === 'move' ? 'translate' : mode === 'rotate' ? 'rotate' : defaultGizmo(kind),
      t: vec(r.t, 3, 0),
      r: vec(r.r, 4, 3),
      pinned: r.pinned === true,
      index: typeof r.index === 'number' && Number.isFinite(r.index) ? r.index : Number(/(\d+)$/.exec(name)?.[1] ?? 0),
    });
  }
  return out;
}

export function readLayers(raw: unknown, controls: ControlInfo[]): LayerInfo[] {
  const out = new Map<string, boolean>();
  if (Array.isArray(raw)) {
    for (const item of raw) {
      if (typeof item === 'string') out.set(item.toLowerCase(), true);
      else {
        const r = asRecord(item);
        const name = asString(r.name ?? r.layer).toLowerCase();
        if (name) out.set(name, r.visible !== false);
      }
    }
  } else {
    for (const [name, v] of Object.entries(asRecord(raw))) out.set(name.toLowerCase(), typeof v === 'boolean' ? v : asRecord(v).visible !== false);
  }
  for (const c of controls) if (!out.has(c.layer)) out.set(c.layer, true);
  return Array.from(out, ([name, visible]) => ({ name, visible }));
}

function num(v: unknown, fallback: number): number {
  return typeof v === 'number' && Number.isFinite(v) ? v : fallback;
}

function pick<T extends string>(v: unknown, list: readonly T[], fallback: T): T {
  return typeof v === 'string' && (list as readonly string[]).includes(v) ? (v as T) : fallback;
}

function readSettings(solver: unknown, raw: unknown): LimbSettings {
  const s = asRecord(raw);
  const d = DEFAULT_LIMB;
  const bias = Array.isArray(s.bias) ? s.bias : [];
  const upv = Array.isArray(s.up_vector) ? s.up_vector : [];
  const limitOf = (one: unknown, list: unknown): number | null => (typeof one === 'number' ? one : Array.isArray(list) && typeof list[0] === 'number' ? list[0] : null);
  return {
    solver: pick(solver ?? s.solver, SOLVERS, d.solver),
    coupling_k: num(s.coupling_k, d.coupling_k),
    bias: [num(bias[0], d.bias[0]), num(bias[1], d.bias[1])],
    hock_min: num(s.hock_min, d.hock_min),
    hock_max: num(s.hock_max, d.hock_max),
    soft_reach: num(s.soft_reach, d.soft_reach),
    stretch: s.stretch === true || (typeof s.stretch === 'number' && s.stretch > 0),
    fit: pick(s.fit, FITS, d.fit),
    stretch_amount: num(s.stretch_amount, d.stretch_amount),
    curve: pick(s.curve, CURVES, d.curve),
    even_divisions: s.even_divisions === true,
    twist_start: num(s.twist_start, d.twist_start),
    twist_end: num(s.twist_end, d.twist_end),
    twist_ease: pick(s.twist_ease, EASES, d.twist_ease),
    drag: s.drag === 'fabrik' ? 'fabrik' : 'off',
    cone: limitOf(s.cone, s.cone_list),
    twist_limit: limitOf(s.twist_limit, s.twist_list),
    up_mode: pick(s.up_mode, UP_MODES, d.up_mode),
    up_vector: [num(upv[0], 0), num(upv[1], 1), num(upv[2], 0)],
    up_object: asString(s.up_object),
    up_object_end: asString(s.up_object_end),
    up_axis: pick(s.up_axis, UP_AXES, d.up_axis),
  };
}

export function readLimbs(raw: unknown): LimbRecord[] {
  const list = Array.isArray(raw) ? raw : Object.entries(asRecord(raw)).map(([id, v]) => ({ id, ...asRecord(v) }));
  const out: LimbRecord[] = [];
  for (const item of list) {
    const r = asRecord(item);
    const id = asString(r.id ?? r.limb ?? r.name);
    if (!id) continue;
    out.push({ id, kind: asString(r.kind), side: sideOf(r, id), name: asString(r.name, id), solver: pick(r.solver, SOLVERS, 'two_bone'), settings: readSettings(r.solver, r.settings) });
  }
  return out;
}

export function readEyes(raw: unknown): EyeRecord | null {
  const r = asRecord(raw);
  if (!Object.keys(r).length) return null;
  const g = asRecord(r.ranges);
  const d = DEFAULT_EYES;
  return {
    present: r.present !== false,
    enabled: r.enabled !== false,
    convergence: num(r.convergence, d.convergence),
    head_follow: num(r.head_follow, d.head_follow),
    distance: num(r.distance, d.distance),
    ranges: { inner: num(g.inner, d.ranges.inner), outer: num(g.outer, d.ranges.outer), up: num(g.up, d.ranges.up), down: num(g.down, d.ranges.down) },
  };
}

export function readPistons(raw: unknown): PistonRecord[] {
  const list = Array.isArray(raw) ? raw : Object.entries(asRecord(raw)).map(([name, v]) => ({ name, ...asRecord(v) }));
  const out: PistonRecord[] = [];
  for (const item of list) {
    const r = asRecord(item);
    const name = asString(r.name);
    if (!name) continue;
    out.push({ name, body: asString(r.body), rod: asString(r.rod), mode: r.mode === 'stretch' ? 'stretch' : 'fixed', stroke_min: num(r.stroke_min, 0), stroke_max: num(r.stroke_max, 0.2), max_aim: num(r.max_aim, 35) });
  }
  return out;
}

export function readState(raw: unknown): ControlState {
  const r = asRecord(raw);
  const controls = readControls(r.controls);
  return { exists: controls.length > 0, controls, layers: readLayers(r.layers, controls), limbs: readLimbs(r.limbs), eyes: readEyes(r.eyes ?? r.eye), pistons: readPistons(r.pistons) };
}
