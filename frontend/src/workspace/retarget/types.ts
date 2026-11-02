export type SourceKind = 'library' | 'clip' | 'file';
export type Feet = 'plant' | 'off';
export type RootMode = 'keep' | 'in_place' | 'extract';
export type PoseMode = 'auto' | 't' | 'a';

export interface RetargetOptions {
  feet: Feet;
  root_motion: RootMode;
  scale: 'auto' | number;
  pose: PoseMode;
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

export const DEFAULTS: RetargetOptions = { feet: 'plant', root_motion: 'keep', scale: 'auto', pose: 'auto' };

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
  };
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
  const sides = [rec(slide.left), rec(slide.right)].filter((s) => 'after_mm' in s);
  const mean = (key: string): number => sides.reduce((a, s) => a + num(s[key]), 0) / Math.max(1, sides.length);
  return {
    name: typeof r.name === 'string' ? r.name : null,
    scale: typeof r.scale === 'number' && r.scale > 0 ? r.scale : 1,
    slide: sides.length ? { source: mean('source_mm'), before: mean('before_mm'), after: mean('after_mm') } : null,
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
