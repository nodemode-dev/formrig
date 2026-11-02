export type Side = 'left' | 'right' | 'center';
export type ShapeName = 'circle' | 'square' | 'cube' | 'arrow' | 'sphere' | 'gear';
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
}

export interface LayerInfo { name: string; visible: boolean }

export interface ControlState {
  exists: boolean;
  controls: ControlInfo[];
  layers: LayerInfo[];
}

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

const SHAPES: ShapeName[] = ['circle', 'square', 'cube', 'arrow', 'sphere', 'gear'];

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
    const shape = asString(r.shape, 'circle') as ShapeName;
    const kind = asString(r.kind, 'fk').toLowerCase();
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

export function readState(raw: unknown): ControlState {
  const r = asRecord(raw);
  const controls = readControls(r.controls);
  return { exists: controls.length > 0, controls, layers: readLayers(r.layers, controls) };
}
