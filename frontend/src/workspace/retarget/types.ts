export type SourceKind = 'library' | 'clip' | 'file';
export type Feet = 'plant' | 'off';
export type RootMode = 'keep' | 'in_place' | 'extract';
export type PoseMode = 'auto' | 't' | 'a';

export type Contact = 'basic' | 'hysteresis' | 'animal';
export type Switch = 'auto' | 'off';
export type Ground = 'default' | 'auto' | 'value';
export type HandMode = 'off' | 'ik';

export interface Stride { forwards: number; splay: number; sideways: number; alpha: number; travel: boolean }
export interface Orient { yaw: number; alpha: number; spine: number }
export interface Pelvis { vertical: number; speed: number; stretch_max: number; release_frames: number }

export interface RetargetOptions {
  feet: Feet;
  root_motion: RootMode;
  scale: 'auto' | number;
  pose: PoseMode;
  contact: Contact;
  twist: Switch;
  quadruped: Switch;
  stride: Stride | null;
  ground: Ground;
  ground_value: number;
  hands: HandMode;
  hands_alpha: number;
  orient: Orient | null;
  pelvis: Pelvis | null;
}

export interface ClipRow { index: number; name: string; duration: number }

export interface ChainRow {
  name: string;
  kind: string;
  source: string[];
  target: string[];
  enabled: boolean;
  edited: boolean;
}

export interface Slide { source: number; before: number; after: number }

export interface Outcome {
  name: string | null;
  scale: number;
  slide: Slide | null;
  legSlides: Array<{ leg: string; slide: Slide }>;
  plants: number | null;
  stances: number | null;
  groundSpeed: number | null;
  twistJoints: number | null;
  twistError: number | null;
  legs: number;
  stride: number | null;
  arms: Array<{ side: string; fk: number; ik: number }>;
  pelvis: { dropMm: number; offsetMm: number; stretchPercent: number; stretchFrames: number; released: number } | null;
  orient: { yaw: number; applied: number; clamped: number } | null;
}

export interface FieldSpec { id: string; label: string; min: number; max: number; step: number }

export interface BatchOutcome {
  added: string[];
  failed: number;
  selected: string | null;
}

export const KINDS: SourceKind[] = ['library', 'clip', 'file'];
export const KIND_LABEL: Record<SourceKind, string> = { library: 'Library', clip: 'Clip', file: 'File' };
export const FEET: Array<[Feet, string]> = [['plant', 'Plant'], ['off', 'Off']];
export const ROOTS: Array<[RootMode, string]> = [['keep', 'Keep'], ['in_place', 'In place'], ['extract', 'Extract']];
export const POSES: Array<[PoseMode, string]> = [['auto', 'Auto'], ['t', 'T pose'], ['a', 'A pose']];

export const CONTACTS: Array<[Contact, string]> = [['basic', 'Basic'], ['hysteresis', 'Steady'], ['animal', 'Animal']];
export const GROUNDS: Array<[Ground, string]> = [['default', 'Default'], ['auto', 'Auto'], ['value', 'Value']];
export const HANDS: Array<[HandMode, string]> = [['off', 'Off'], ['ik', 'Reach']];
export const SWITCHES: Array<[Switch, string]> = [['auto', 'Auto'], ['off', 'Off']];
export const STRIDE_ON: Array<[string, string]> = [['off', 'Off'], ['on', 'On']];
export const ORIENT_FIELDS: FieldSpec[] = [
  { id: 'yaw', label: 'Yaw', min: -90, max: 90, step: 1 },
  { id: 'alpha', label: 'Blend', min: 0, max: 1, step: 0.05 },
  { id: 'spine', label: 'Spine', min: 0, max: 1, step: 0.05 },
];
export const PELVIS_FIELDS: FieldSpec[] = [
  { id: 'vertical', label: 'Vertical', min: 0.01, max: 1, step: 0.01 },
  { id: 'speed', label: 'Speed', min: 0.01, max: 2, step: 0.01 },
  { id: 'stretch_max', label: 'Stretch', min: 0, max: 0.2, step: 0.01 },
  { id: 'release_frames', label: 'Release', min: 1, max: 30, step: 1 },
];
export const ORIENT_DEFAULT: Orient = { yaw: 0, alpha: 1, spine: 0.5 };
export const PELVIS_DEFAULT: Pelvis = { vertical: 0.11, speed: 0.17, stretch_max: 0.03, release_frames: 6 };
export const LEG_LABEL: Record<string, string> = { leftFront: 'Left front', leftHind: 'Left hind', rightFront: 'Right front', rightHind: 'Right hind', left: 'Left', right: 'Right' };
export const STRIDE_FIELDS: Array<{ id: 'forwards' | 'splay' | 'sideways' | 'alpha'; label: string; min: number; max: number; step: number }> = [
  { id: 'forwards', label: 'Length', min: 0.1, max: 3, step: 0.05 },
  { id: 'splay', label: 'Spread', min: 0, max: 3, step: 0.05 },
  { id: 'sideways', label: 'Side', min: -1, max: 1, step: 0.05 },
  { id: 'alpha', label: 'Blend', min: 0, max: 1, step: 0.05 },
];

export const STRIDE_DEFAULT: Stride = { forwards: 1, splay: 1, sideways: 0, alpha: 1, travel: true };

export const DEFAULTS: RetargetOptions = {
  feet: 'plant', root_motion: 'keep', scale: 'auto', pose: 'auto', contact: 'basic', twist: 'auto', quadruped: 'auto', stride: null,
  ground: 'default', ground_value: 0, hands: 'off', hands_alpha: 1, orient: null, pelvis: null,
};

const rec = (v: unknown): Record<string, unknown> => (v && typeof v === 'object' && !Array.isArray(v) ? (v as Record<string, unknown>) : {});
const strs = (v: unknown): string[] => (Array.isArray(v) ? v.filter((x): x is string => typeof x === 'string') : []);

export function readOptions(raw: unknown): RetargetOptions {
  const r = rec(raw);
  const scale = r.scale === 'auto' ? 'auto' : typeof r.scale === 'number' && r.scale > 0 ? r.scale : DEFAULTS.scale;
  return {
    feet: r.feet === 'off' ? 'off' : 'plant',
    root_motion: r.root_motion === 'in_place' || r.root_motion === 'extract' ? r.root_motion : 'keep',
    scale,
    pose: r.pose === 't' || r.pose === 'a' ? r.pose : 'auto',
    contact: r.contact === 'hysteresis' || r.contact === 'animal' ? r.contact : 'basic',
    twist: r.twist === 'off' ? 'off' : 'auto',
    quadruped: r.quadruped === 'off' ? 'off' : 'auto',
    stride: readStride(r.stride),
    ground: r.ground === 'auto' || r.ground === 'value' ? r.ground : 'default',
    ground_value: typeof r.ground_value === 'number' && Number.isFinite(r.ground_value) ? r.ground_value : 0,
    hands: r.hands === 'ik' ? 'ik' : 'off',
    hands_alpha: typeof r.hands_alpha === 'number' && Number.isFinite(r.hands_alpha) ? Math.min(1, Math.max(0, r.hands_alpha)) : 1,
    orient: readFields(r.orient, ORIENT_DEFAULT),
    pelvis: readFields(r.pelvis, PELVIS_DEFAULT),
  };
}

function readFields<T extends object>(raw: unknown, base: T): T | null {
  if (!raw || typeof raw !== 'object' || Array.isArray(raw)) return null;
  const r = raw as Record<string, unknown>;
  const out: Record<string, number> = {};
  for (const [k, d] of Object.entries(base)) out[k] = typeof r[k] === 'number' && Number.isFinite(r[k]) ? (r[k] as number) : (d as number);
  return out as T;
}

function readStride(raw: unknown): Stride | null {
  if (!raw || typeof raw !== 'object' || Array.isArray(raw)) return null;
  const r = raw as Record<string, unknown>;
  const n = (k: string, d: number): number => (typeof r[k] === 'number' && Number.isFinite(r[k]) ? (r[k] as number) : d);
  return { forwards: n('forwards', 1), splay: n('splay', 1), sideways: n('sideways', 0), alpha: n('alpha', 1), travel: r.travel !== false };
}

export function optionArgs(o: RetargetOptions, keys: Set<string> | null): Record<string, unknown> {
  const out: Record<string, unknown> = { feet: o.feet, root_motion: o.root_motion, scale: o.scale, pose: o.pose };
  const has = (k: string): boolean => keys !== null && keys.has(k);
  if (o.contact !== DEFAULTS.contact && has('contact')) out.contact = o.contact;
  if (o.twist !== DEFAULTS.twist && has('twist')) out.twist = o.twist;
  if (o.quadruped !== DEFAULTS.quadruped && has('quadruped')) out.quadruped = o.quadruped;
  if (o.stride && has('stride')) out.stride = o.stride;
  if (o.ground !== 'default' && has('ground_speed')) out.ground_speed = o.ground === 'auto' ? 'auto' : o.ground_value;
  if (o.hands === 'ik' && has('hands')) { out.hands = 'ik'; if (o.hands_alpha !== 1 && has('hands_alpha')) out.hands_alpha = o.hands_alpha; }
  if (o.orient && has('orient_warp')) out.orient_warp = o.orient;
  if (o.pelvis && has('pelvis')) out.pelvis = { limit: true, ...o.pelvis };
  return out;
}

export function readClips(raw: unknown): ClipRow[] {
  const list = rec(raw).clips;
  if (!Array.isArray(list)) return [];
  const out: ClipRow[] = [];
  list.forEach((c, i) => {
    const r = rec(c);
    if (typeof r.name !== 'string') return;
    out.push({ index: typeof r.index === 'number' ? r.index : i, name: r.name, duration: typeof r.duration === 'number' ? r.duration : 0 });
  });
  return out;
}

export function readChains(raw: unknown): ChainRow[] {
  const r = rec(raw);
  const list = Array.isArray(raw) ? raw : Array.isArray(r.chains) ? r.chains : [];
  const out: ChainRow[] = [];
  for (const item of list) {
    const c = rec(item);
    const name = typeof c.name === 'string' ? c.name : typeof c.chain === 'string' ? c.chain : typeof c.id === 'string' ? c.id : '';
    if (!name) continue;
    out.push({
      name,
      kind: typeof c.kind === 'string' ? c.kind : '',
      source: strs(c.source),
      target: strs(c.target),
      enabled: c.enabled !== false,
      edited: c.edited === true,
    });
  }
  return out;
}

const num = (v: unknown): number => (typeof v === 'number' && Number.isFinite(v) ? v : 0);

export function readOutcome(raw: unknown): Outcome {
  const r = rec(raw);
  const slide = rec(rec(r.stats).foot_slide);
  const sides = Object.values(slide).map(rec).filter((s) => 'after_mm' in s);
  const mean = (key: string): number => sides.reduce((a, s) => a + num(s[key]), 0) / Math.max(1, sides.length);
  const stats = rec(r.stats);
  const four = Object.keys(slide).some((k) => k.endsWith('Front') || k.endsWith('Hind'));
  const legSlides = four ? Object.entries(slide).map(([leg, v]) => ({ leg, slide: { source: num(rec(v).source_mm), before: num(rec(v).before_mm), after: num(rec(v).after_mm) } })) : [];
  const stanceList = Array.isArray(rec(r.contact).legs) ? (rec(r.contact).legs as unknown[]) : [];
  const gs = rec(rec(r.contact).ground_speed);
  const handsRaw = rec(r.hands);
  const arms = (Array.isArray(handsRaw.arms) ? handsRaw.arms : []).map((a) => {
    const x = rec(a);
    return { side: typeof x.side === 'string' ? x.side : '', fk: num(rec(x.goal_error_mm_fk).max), ik: num(rec(x.goal_error_mm_ik).max) };
  });
  const pv = rec(r.pelvis);
  const orient = rec(r.orient_warp);
  const released = Array.isArray(pv.released) ? pv.released.reduce<number>((a, x) => a + num(rec(x).frames), 0) : 0;
  const pick = (k: string): Record<string, unknown> => (Object.keys(rec(r[k])).length ? rec(r[k]) : rec(stats[k]));
  const contact = pick('contact');
  const twist = pick('twist');
  const stride = pick('stride');
  const legs = Array.isArray(r.legs) ? r.legs : Array.isArray(stats.legs) ? stats.legs : [];
  return {
    name: typeof r.name === 'string' ? r.name : null,
    scale: typeof r.scale === 'number' && r.scale > 0 ? r.scale : 1,
    slide: sides.length && !four ? { source: mean('source_mm'), before: mean('before_mm'), after: mean('after_mm') } : null,
    legSlides,
    plants: 'plants' in contact ? num(contact.plants) : null,
    stances: stanceList.length ? stanceList.reduce<number>((a, x) => a + num(rec(x).stances), 0) : null,
    groundSpeed: 'mps' in gs ? num(gs.mps) : null,
    arms,
    pelvis: pv.limit === true ? { dropMm: num(r.pelvis_drop_mm), offsetMm: num(pv.max_offset_mm), stretchPercent: num(pv.stretch_max_applied) * 100, stretchFrames: num(pv.stretch_frames), released } : null,
    orient: Object.keys(orient).length ? { yaw: num(orient.yaw_degrees), applied: num(orient.applied_max_degrees), clamped: num(orient.clamped_frames) } : null,
    twistJoints: Array.isArray(twist.sections) ? twist.sections.reduce<number>((a, s) => a + (Array.isArray(rec(s).joints) ? (rec(s).joints as unknown[]).length : 0), 0) : null,
    twistError: 'max_error_deg' in twist ? num(twist.max_error_deg) : 'max_chain_error_deg' in twist ? num(twist.max_chain_error_deg) : null,
    legs: legs.length,
    stride: 'forwards' in stride && num(stride.forwards) !== 1 ? num(stride.forwards) : null,
  };
}

export function readBatch(raw: unknown): BatchOutcome {
  const r = rec(raw);
  const added = (Array.isArray(r.added) ? r.added : []).map((a) => rec(a)).filter((a) => typeof a.name === 'string');
  const index = typeof r.selected === 'number' ? r.selected : null;
  const picked = added.find((a) => a.index === index) ?? added[added.length - 1];
  return {
    added: added.map((a) => String(a.name)),
    failed: Array.isArray(r.failed) ? r.failed.length : 0,
    selected: picked ? String(picked.name) : null,
  };
}
