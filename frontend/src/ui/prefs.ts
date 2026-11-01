import { LANG_CODES, type Lang } from './i18n/langs';

export type DialogValue = string | boolean;

export const PREFS_KEY = 'formrig.prefs';
export const PREFS_EVENT = 'frg:prefs-changed';

interface Field<T> { def: T; read(v: unknown): T }

const flag = (def: boolean): Field<boolean> => ({ def, read: (v) => (typeof v === 'boolean' ? v : def) });
const num = (def: number, min: number, max: number): Field<number> => ({ def, read: (v) => (typeof v === 'number' && Number.isFinite(v) ? Math.min(max, Math.max(min, v)) : def) });
const text = (def: string, max = 400): Field<string> => ({ def, read: (v) => (typeof v === 'string' ? v.slice(0, max) : def) });
const pick = <T extends string | number>(def: T, options: readonly T[]): Field<T> => ({ def, read: (v) => (options.includes(v as T) ? (v as T) : def) });
const list = (): Field<string[]> => ({ def: [], read: (v) => (Array.isArray(v) ? v.filter((x): x is string => typeof x === 'string').slice(0, 200) : []) });

export const FONT_SIZES = ['small', 'normal', 'large'] as const;
export const VIEW_MODES = ['shaded', 'wire', 'xray'] as const;
export const BIND_METHODS = ['closest', 'heat', 'voxel'] as const;
export const FINGER_DETAILS = ['none', 'simple', 'full'] as const;
export const EXPORT_PROFILES = ['generic', 'unity', 'unreal', 'godot'] as const;
export const EXPORT_FORMATS = ['glb', 'gltf'] as const;

const SPEC = {
  language: pick<Lang>('en', LANG_CODES),
  autoShowHome: flag(true),
  homeOnLastClose: flag(false),
  recentFileCount: num(10, 0, 40),
  themeAuto: flag(false),
  themeLight: text('light', 60),
  themeDark: text('studio', 60),
  favouriteThemes: list(),
  uiFontSize: pick<(typeof FONT_SIZES)[number]>('normal', FONT_SIZES),
  animations: flag(true),
  noticeSeconds: num(0, 0, 30),
  defaultView: pick<(typeof VIEW_MODES)[number]>('shaded', VIEW_MODES),
  skeletonAtOpen: flag(true),
  useGpu: flag(true),
  renderer: pick<'auto' | 'webgpu' | 'webgl'>('auto', ['auto', 'webgpu', 'webgl']),
  antialias: pick<number>(4, [0, 2, 4]),
  framePacingMs: pick<number>(0, [0, 16, 33]),
  workerThreads: num(0, 0, 16),
  bindMethod: pick<(typeof BIND_METHODS)[number]>('heat', BIND_METHODS),
  maxInfluences: pick<number>(4, [4, 8]),
  fingerDetail: pick<(typeof FINGER_DETAILS)[number]>('simple', FINGER_DETAILS),
  exportProfile: pick<(typeof EXPORT_PROFILES)[number]>('generic', EXPORT_PROFILES),
  exportFormat: pick<(typeof EXPORT_FORMATS)[number]>('glb', EXPORT_FORMATS),
  askBeforeReplace: flag(true),
  agentsAllowed: flag(true),
  localOnly: flag(true),
  modelFolder: text('', 400),
};

type Spec = typeof SPEC;
type Simple = { [K in keyof Spec]: Spec[K] extends Field<infer T> ? T : never };

export interface Prefs extends Simple {
  dialogValues: Record<string, Record<string, DialogValue>>;
  shortcuts: Record<string, string[]>;
  shortcutSets: Record<string, Record<string, string[]>>;
}

const isRecord = (v: unknown): v is Record<string, unknown> => !!v && typeof v === 'object' && !Array.isArray(v);

function dialogValues(v: unknown): Prefs['dialogValues'] {
  const out: Prefs['dialogValues'] = {};
  if (!isRecord(v)) return out;
  for (const [title, vals] of Object.entries(v)) {
    if (!isRecord(vals)) continue;
    const kept: Record<string, DialogValue> = {};
    for (const [k, x] of Object.entries(vals)) if (typeof x === 'string' || typeof x === 'boolean') kept[k] = x;
    out[title] = kept;
  }
  return out;
}

function combos(v: unknown): Record<string, string[]> {
  const out: Record<string, string[]> = {};
  if (!isRecord(v)) return out;
  for (const [id, keys] of Object.entries(v)) if (Array.isArray(keys)) out[id] = keys.filter((k): k is string => typeof k === 'string');
  return out;
}

function sets(v: unknown): Prefs['shortcutSets'] {
  const out: Prefs['shortcutSets'] = {};
  if (!isRecord(v)) return out;
  for (const [name, bindings] of Object.entries(v)) out[name] = combos(bindings);
  return out;
}

function defaults(): Prefs {
  const simple = {} as Record<string, unknown>;
  for (const [k, f] of Object.entries(SPEC)) simple[k] = (f as Field<unknown>).def;
  return { ...(simple as Simple), dialogValues: {}, shortcuts: {}, shortcutSets: {} };
}

export const DEFAULT_PREFS: Prefs = defaults();

let cache: Prefs | null = null;

export function loadPrefs(): Prefs {
  if (cache) return cache;
  let raw: unknown = null;
  try { raw = JSON.parse(localStorage.getItem(PREFS_KEY) ?? 'null'); } catch { raw = null; }
  const src = isRecord(raw) ? raw : {};
  const simple = {} as Record<string, unknown>;
  for (const [k, f] of Object.entries(SPEC)) simple[k] = (f as Field<unknown>).read(src[k]);
  cache = { ...(simple as Simple), dialogValues: dialogValues(src.dialogValues), shortcuts: combos(src.shortcuts), shortcutSets: sets(src.shortcutSets) };
  return cache;
}

export function savePrefs(p: Prefs): void {
  cache = p;
  try { localStorage.setItem(PREFS_KEY, JSON.stringify(p)); } catch { return; }
}

export function updatePrefs(patch: Partial<Prefs>): Prefs {
  const next = { ...loadPrefs(), ...patch };
  savePrefs(next);
  document.dispatchEvent(new CustomEvent(PREFS_EVENT, { detail: { keys: Object.keys(patch) } }));
  return next;
}

export function resetPrefs(): void {
  cache = null;
  try {
    for (const k of Object.keys(localStorage)) if (k.startsWith('formrig.') || k === 'nodemode_ui_settings') localStorage.removeItem(k);
  } catch { return; }
}
