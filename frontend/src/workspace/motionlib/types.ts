export interface LibEntry { name: string; category: string; performer: string; rootMotion: string; fps: number; frames: number; seconds: number }

export interface LibCategory { name: string; count: number }

export interface LibPage {
  installed: boolean;
  version: string;
  total: number;
  clips: number;
  categories: LibCategory[];
  items: LibEntry[];
  notice: string;
}

export interface TargetInfo { ready: boolean; reason: string; missing: string[]; warnings: string[]; floorMm: number | null }

export interface Outcome { name: string; duration: number; scale: number; plants: number; ankleMiss: number | null; plantDrift: number | null; lowered: number; warnings: string[] }

export interface DocClip { index: number; name: string }

export const CATEGORY_LABEL: Record<string, string> = {
  gesture: 'Gestures', idle: 'Idle', other: 'Other', pick: 'Handling', react: 'Reactions', run: 'Run cycles', sit: 'Sitting', stand: 'Standing', talk: 'Talking', turn: 'Turning', walk: 'Walking',
};

export const ROOTS: Array<[string, string]> = [['keep', 'Keep'], ['in_place', 'In place']];

export interface MotionOptions { stance: boolean; bodyIk: boolean; root: 'keep' | 'in_place' }

export const DEFAULTS: MotionOptions = { stance: true, bodyIk: true, root: 'keep' };

export const PAGE = 60;

const rec = (v: unknown): Record<string, unknown> => (v && typeof v === 'object' && !Array.isArray(v) ? (v as Record<string, unknown>) : {});
const num = (v: unknown, d = 0): number => (typeof v === 'number' && Number.isFinite(v) ? v : d);
const str = (v: unknown, d = ''): string => (typeof v === 'string' ? v : d);
const strs = (v: unknown): string[] => (Array.isArray(v) ? v.filter((x): x is string => typeof x === 'string') : []);

export function readOptions(raw: unknown): MotionOptions {
  const r = rec(raw);
  return { stance: r.stance !== false, bodyIk: r.bodyIk !== false, root: r.root === 'in_place' ? 'in_place' : 'keep' };
}

export function readPage(raw: unknown): LibPage {
  const r = rec(raw);
  const items: LibEntry[] = [];
  if (Array.isArray(r.items)) {
    for (const item of r.items) {
      const e = rec(item);
      const name = str(e.name);
      if (!name) continue;
      items.push({ name, category: str(e.category), performer: str(e.performer), rootMotion: str(e.root_motion), fps: num(e.fps), frames: num(e.frames), seconds: num(e.seconds) });
    }
  }
  const categories: LibCategory[] = [];
  if (Array.isArray(r.categories)) {
    for (const c of r.categories) {
      const x = rec(c);
      if (str(x.name)) categories.push({ name: str(x.name), count: num(x.count) });
    }
  }
  return { installed: r.installed === true, version: str(r.version), total: num(r.total), clips: num(r.clips), categories, items, notice: str(r.notice) };
}

export function readTarget(raw: unknown): TargetInfo {
  const r = rec(raw);
  const floor = r.floor_m;
  return {
    ready: r.ready === true,
    reason: str(r.reason),
    missing: strs(r.missing),
    warnings: strs(r.warnings),
    floorMm: typeof floor === 'number' ? Math.round(floor * 1000) : null,
  };
}

export function readOutcome(raw: unknown): Outcome {
  const r = rec(raw);
  const contacts = rec(r.contacts);
  const spans = (v: unknown): number => (Array.isArray(v) ? v.length : 0);
  return {
    name: str(r.name),
    duration: num(r.duration),
    scale: num(r.scale, 1),
    plants: spans(contacts.left) + spans(contacts.right),
    ankleMiss: typeof r.ankle_miss_mm === 'number' ? r.ankle_miss_mm : null,
    plantDrift: typeof r.plant_drift_mm === 'number' ? r.plant_drift_mm : null,
    lowered: num(r.lowered_frames),
    warnings: strs(r.warnings),
  };
}
