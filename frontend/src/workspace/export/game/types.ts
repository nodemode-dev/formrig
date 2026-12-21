export interface GameOptions { clips: 'none' | 'all'; fps: number; morphs: boolean; keepPose: boolean; textures: boolean }

export const GAME_DEFAULTS: GameOptions = { clips: 'none', fps: 30, morphs: true, keepPose: false, textures: true };

export interface GameReport {
  jointsGame: number;
  jointsSource: number;
  influencesBefore: number;
  influencesAfter: number;
  morphTargets: number;
  morphStored: number;
  bytes: number;
  clips: number;
  humanoid: boolean;
  warnings: string[];
  written: boolean;
  path: string;
}

const rec = (v: unknown): Record<string, unknown> => (v && typeof v === 'object' && !Array.isArray(v) ? (v as Record<string, unknown>) : {});
const num = (v: unknown, d = 0): number => (typeof v === 'number' && Number.isFinite(v) ? v : d);
const str = (v: unknown, d = ''): string => (typeof v === 'string' ? v : d);
const list = (v: unknown): unknown[] => (Array.isArray(v) ? v : []);

export function readOptions(raw: unknown): GameOptions {
  const r = rec(raw);
  return {
    clips: r.clips === 'all' ? 'all' : 'none',
    fps: Math.min(240, Math.max(1, num(r.fps, GAME_DEFAULTS.fps))),
    morphs: r.morphs !== false,
    keepPose: r.keepPose === true,
    textures: r.textures !== false,
  };
}

export function readReport(raw: unknown): GameReport {
  const r = rec(raw);
  const skeleton = rec(r.skeleton);
  const parts = list(r.parts).map(rec);
  const most = (key: string): number => parts.reduce((n, p) => Math.max(n, num(p[key])), 0);
  const sum = (key: string): number => parts.reduce((n, p) => n + num(p[key]), 0);
  const dense = sum('morph_deltas_dense');
  return {
    jointsGame: num(skeleton.game_joints),
    jointsSource: num(skeleton.source_joints),
    influencesBefore: most('influences_before'),
    influencesAfter: most('influences_after'),
    morphTargets: sum('morph_targets'),
    morphStored: dense > 0 ? sum('morph_deltas_stored') / dense : 0,
    bytes: num(r.bytes),
    clips: list(r.clips).length,
    humanoid: skeleton.humanoid_complete === true,
    warnings: list(r.warnings).filter((w): w is string => typeof w === 'string'),
    written: r.written === true,
    path: str(r.path),
  };
}

export function sizeText(bytes: number): string {
  if (bytes >= 1048576) return `${(bytes / 1048576).toFixed(1)} MB`;
  if (bytes >= 1024) return `${Math.round(bytes / 1024)} KB`;
  return `${bytes} B`;
}
