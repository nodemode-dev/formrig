export type SourceKind = 'library' | 'clip' | 'file';
export type Feet = 'plant' | 'off';
export type RootMode = 'keep' | 'in_place' | 'extract';
export type PoseMode = 'auto' | 't' | 'a';

export type Contact = 'basic' | 'hysteresis';
export type Switch = 'auto' | 'off';

export interface Stride { forwards: number; splay: number; sideways: number; alpha: number; travel: boolean }

export interface RetargetOptions {
  feet: Feet;
  root_motion: RootMode;
  scale: 'auto' | number;
  pose: PoseMode;
  contact: Contact;
  twist: Switch;
  quadruped: Switch;
  stride: Stride | null;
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

export interface Outcome {
  name: string | null;
  scale: number;
  slide: { source: number; before: number; after: number } | null;
  plants: number | null;
  twistJoints: number | null;
  twistError: number | null;
  legs: number;
  stride: number | null;
}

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

export const CONTACTS: Array<[Contact, string]> = [['basic', 'Basic'], ['hysteresis', 'Steady']];
export const SWITCHES: Array<[Switch, string]> = [['auto', 'Auto'], ['off', 'Off']];
export const STRIDE_ON: Array<[string, string]> = [['off', 'Off'], ['on', 'On']];
export const STRIDE_FIELDS: Array<{ id: 'forwards' | 'splay' | 'sideways' | 'alpha'; label: string; min: number; max: number; step: number }> = [
  { id: 'forwards', label: 'Length', min: 0.1, max: 3, step: 0.05 },
  { id: 'splay', label: 'Spread', min: 0, max: 3, step: 0.05 },
  { id: 'sideways', label: 'Side', min: -1, max: 1, step: 0.05 },
  { id: 'alpha', label: 'Blend', min: 0, max: 1, step: 0.05 },
];

export const STRIDE_DEFAULT: Stride = { forwards: 1, splay: 1, sideways: 0, alpha: 1, travel: true };

export const DEFAULTS: RetargetOptions = { feet: 'plant', root_motion: 'keep', scale: 'auto', pose: 'auto', contact: 'basic', twist: 'auto', quadruped: 'auto', stride: null };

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
    contact: r.contact === 'hysteresis' ? 'hysteresis' : 'basic',
    twist: r.twist === 'off' ? 'off' : 'auto',
    quadruped: r.quadruped === 'off' ? 'off' : 'auto',
    stride: readStride(r.stride),
  };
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
  const pick = (k: string): Record<string, unknown> => (Object.keys(rec(r[k])).length ? rec(r[k]) : rec(stats[k]));
  const contact = pick('contact');
  const twist = pick('twist');
  const stride = pick('stride');
  const legs = Array.isArray(r.legs) ? r.legs : Array.isArray(stats.legs) ? stats.legs : [];
  return {
    name: typeof r.name === 'string' ? r.name : null,
    scale: typeof r.scale === 'number' && r.scale > 0 ? r.scale : 1,
    slide: sides.length ? { source: mean('source_mm'), before: mean('before_mm'), after: mean('after_mm') } : null,
    plants: 'plants' in contact ? num(contact.plants) : null,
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
