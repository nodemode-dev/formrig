export type Fmt = 'glb' | 'gltf' | 'vrm' | 'bvh' | 'fbx' | 'usd';
export type Severity = 'error' | 'warning' | 'info';

export const FMT_ORDER: Fmt[] = ['glb', 'gltf', 'fbx', 'vrm', 'bvh', 'usd'];
export const FMT_LABEL: Record<Fmt, string> = { glb: 'GLB', gltf: 'glTF', fbx: 'FBX', vrm: 'VRM', bvh: 'BVH', usd: 'USD' };

export interface Axes { axis: string; unit: string }

export interface Profile {
  id: string;
  label: string;
  formats: Fmt[];
  note: string;
  axis: string;
  unit: string;
  fbx: Axes | null;
  influences: number | null;
  allowed: number[];
  free: string[];
  available: boolean;
  reason: string;
  aPose: boolean;
  unverified: string[];
}

export interface PoseBake {
  mode: string;
  before: number | null;
  after: number | null;
  skin: string;
  moved: number;
  armpit: number | null;
  pinch: boolean;
  bakeMode: string;
  axilla: AxillaReport | null;
  bindError: number | null;
}

export interface AxillaSide { side: string; vertices: number; volumeBefore: number | null; volumeAfter: number | null; minAfter: number | null; maxAfter: number | null; flips: number | null }
export interface AxillaReport { mode: string; iterations: number; vertices: number; tried: number; sides: AxillaSide[] }

export interface Finding { severity: Severity; text: string; fix: string; auto: boolean; detail: string }

export interface TextureReport { mode: string; attached: number; folder: string; dropped: string[] }

export interface RunReply { path: string; route: string; findings: Finding[]; written: boolean; message: string; fixed: string[]; bake: PoseBake | null; textures: TextureReport | null }

export const TEXTURE_MODES: Array<[string, string]> = [['copy', 'Beside the file'], ['embed', 'In the file'], ['none', 'Leave out']];

export const POSE_MODES: Array<[string, string]> = [['auto', 'Automatic'], ['t', 'T pose'], ['a', 'A pose'], ['keep', 'As it is']];
export const SKIN_BAKES: Array<[string, string]> = [['dqs', 'Volume keeping'], ['linear', 'Linear']];
export const BAKE_MODES: Array<[string, string]> = [['repose', 'Move the mesh'], ['reorient', 'Keep the mesh']];
export const AXILLAS: Array<[string, string]> = [['auto', 'Automatic'], ['smooth', 'Smooth weights'], ['fit', 'Fit weights'], ['ddm', 'Delta mush'], ['helper', 'Helper joint'], ['off', 'Off']];
export const AXILLA_LABEL: Record<string, string> = { smooth: 'Smooth weights', fit: 'Fit weights', ddm: 'Delta mush', helper: 'Helper joint', off: 'Off' };

const rec = (v: unknown): Record<string, unknown> => (v && typeof v === 'object' && !Array.isArray(v) ? (v as Record<string, unknown>) : {});
const str = (v: unknown, d = ''): string => (typeof v === 'string' ? v : d);
const nums = (v: unknown): number[] => (Array.isArray(v) ? v.filter((n): n is number => typeof n === 'number' && Number.isFinite(n)) : []);

const plain = (id: string, label: Fmt, note: string): Profile => ({ id: `plain:${id}`, label: FMT_LABEL[label], formats: [label], note, axis: 'y_up', unit: 'm', fbx: null, influences: null, allowed: [], free: [], available: true, reason: '', aPose: false, unverified: [] });

export const PLAIN: Profile[] = [
  plain('glb', 'glb', 'One binary file with the mesh, skeleton, skin, morphs and clips. Best for games and viewers.'),
  plain('gltf', 'gltf', 'A text glTF with the buffers inside. Easy to inspect and diff.'),
  plain('vrm', 'vrm', 'VRM 1.0 avatar with humanoid bones, expressions, spring bones and the meta below.'),
  plain('bvh', 'bvh', 'Biovision motion: the skeleton and the first clip, or the rest pose when there is no clip. No mesh.'),
];

function fmt(v: unknown): Fmt | null {
  const s = str(v).toLowerCase();
  const f = s === 'glb' || s === 'gltf' || s === 'vrm' || s === 'fbx' ? s : s.startsWith('usd') ? 'usd' : null;
  return f as Fmt | null;
}

export function readProfiles(raw: unknown): Profile[] {
  const list = Array.isArray(raw) ? raw : rec(raw).profiles ?? rec(raw).items;
  if (!Array.isArray(list)) return [];
  const out: Profile[] = [];
  for (const item of list) {
    const r = rec(item);
    const id = str(r.id);
    if (!id) continue;
    const formats = (Array.isArray(r.formats) ? r.formats : [r.format]).map(fmt).filter((f): f is Fmt => f !== null);
    const fx = rec(r.fbx);
    const n = Number(r.influences);
    out.push({
      id,
      label: str(r.label ?? r.name, id),
      formats: formats.length ? formats : ['glb'],
      note: str(r.description ?? r.summary),
      axis: str(r.axis, 'y_up'),
      unit: str(r.unit, 'm'),
      fbx: typeof fx.axis === 'string' && typeof fx.unit === 'string' ? { axis: fx.axis, unit: fx.unit } : null,
      influences: Number.isFinite(n) && n > 0 ? n : null,
      allowed: nums(r.influences_allowed),
      free: Array.isArray(r.free) ? r.free.filter((x): x is string => typeof x === 'string') : [],
      available: r.available !== false,
      reason: str(r.not_available ?? r.reason ?? r.message),
      aPose: r.a_pose === true,
      unverified: Array.isArray(r.unverified) ? r.unverified.filter((x): x is string => typeof x === 'string' && x !== '') : [],
    });
  }
  return out;
}

export function readFindings(raw: unknown): Finding[] {
  const r = rec(raw);
  const list = Array.isArray(raw) ? raw : r.findings ?? r.issues;
  if (!Array.isArray(list)) return [];
  const out: Finding[] = [];
  for (const item of list) {
    const f = rec(item);
    const sev = str(f.severity ?? f.level ?? f.kind, 'info').toLowerCase();
    const severity: Severity = sev.startsWith('err') ? 'error' : sev.startsWith('warn') ? 'warning' : 'info';
    const text = str(f.message ?? f.text, typeof item === 'string' ? item : '');
    if (!text) continue;
    out.push({ severity, text, fix: str(f.fix ?? f.hint ?? f.fix_hint), auto: f.auto === true, detail: str(f.detail) });
  }
  return out;
}

function readBake(raw: unknown): PoseBake | null {
  const b = rec(raw);
  if (Object.keys(b).length === 0) return null;
  const n = (v: unknown): number | null => (typeof v === 'number' && Number.isFinite(v) ? v : null);
  const arm = (v: unknown): number | null => {
    if (!Array.isArray(v)) return n(v);
    const d = v.map((x) => n(rec(x).degrees)).filter((x): x is number => x !== null);
    return d.length ? d.reduce((a, x) => a + x, 0) / d.length : null;
  };
  const ax = rec(b.axilla);
  const sides = (Array.isArray(ax.sides) ? ax.sides : []).map((s): AxillaSide => {
    const x = rec(s);
    const vol = rec(x.volume_ratio);
    const edge = rec(x.edge_stretch);
    const flips = rec(x.normal_flips);
    return { side: str(x.side), vertices: n(x.vertices) ?? 0, volumeBefore: n(vol.before_fix), volumeAfter: n(vol.after_fix), minAfter: n(rec(edge.after_fix).min), maxAfter: n(rec(edge.after_fix).max), flips: n(flips.after_fix) };
  });
  return {
    bakeMode: str(b.bake_mode, 'repose'),
    bindError: n(b.bind_error),
    axilla: Object.keys(ax).length ? { mode: str(ax.mode), iterations: n(ax.iterations) ?? 0, vertices: n(ax.vertices) ?? 0, tried: Array.isArray(ax.tried) ? ax.tried.length : 0, sides } : null,
    mode: str(b.mode),
    before: arm(b.arm_degrees_before),
    after: arm(b.arm_degrees_after),
    skin: str(b.skin_bake),
    moved: n(b.moved_vertices) ?? 0,
    armpit: n(b.armpit_ratio),
    pinch: b.pinch_flag === true,
  };
}

export function readRun(raw: unknown): RunReply {
  const r = rec(raw);
  const tex = rec(rec(r.fbx).textures);
  return {
    bake: readBake(r.pose_bake),
    textures: Object.keys(tex).length ? {
      mode: str(tex.mode),
      attached: typeof tex.attached === 'number' ? tex.attached : 0,
      folder: str(tex.folder),
      dropped: Array.isArray(tex.dropped) ? tex.dropped.filter((x): x is string => typeof x === 'string') : [],
    } : null,
    path: str(r.path),
    route: str(r.route),
    findings: readFindings(r),
    written: r.written !== false,
    message: str(r.message),
    fixed: Array.isArray(r.fixed) ? r.fixed.filter((x): x is string => typeof x === 'string') : [],
  };
}
