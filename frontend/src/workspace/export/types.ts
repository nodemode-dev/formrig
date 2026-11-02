export type Fmt = 'glb' | 'gltf' | 'vrm' | 'fbx' | 'usd';
export type Severity = 'error' | 'warning' | 'info';

export const FMT_ORDER: Fmt[] = ['glb', 'gltf', 'fbx', 'vrm', 'usd'];
export const FMT_LABEL: Record<Fmt, string> = { glb: 'GLB', gltf: 'glTF', fbx: 'FBX', vrm: 'VRM', usd: 'USD' };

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
}

export interface Finding { severity: Severity; text: string; fix: string; auto: boolean }

export interface RunReply { path: string; route: string; findings: Finding[]; written: boolean; message: string; fixed: string[] }

const rec = (v: unknown): Record<string, unknown> => (v && typeof v === 'object' && !Array.isArray(v) ? (v as Record<string, unknown>) : {});
const str = (v: unknown, d = ''): string => (typeof v === 'string' ? v : d);
const nums = (v: unknown): number[] => (Array.isArray(v) ? v.filter((n): n is number => typeof n === 'number' && Number.isFinite(n)) : []);

const plain = (id: string, label: Fmt, note: string): Profile => ({ id: `plain:${id}`, label: FMT_LABEL[label], formats: [label], note, axis: 'y_up', unit: 'm', fbx: null, influences: null, allowed: [], free: [], available: true, reason: '' });

export const PLAIN: Profile[] = [
  plain('glb', 'glb', 'One binary file with the mesh, skeleton, skin, morphs and clips. Best for games and viewers.'),
  plain('gltf', 'gltf', 'A text glTF with the buffers inside. Easy to inspect and diff.'),
  plain('vrm', 'vrm', 'VRM 1.0 avatar with humanoid bones, expressions, spring bones and the meta below.'),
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
    out.push({ severity, text, fix: str(f.fix ?? f.hint ?? f.fix_hint), auto: f.auto === true });
  }
  return out;
}

export function readRun(raw: unknown): RunReply {
  const r = rec(raw);
  return {
    path: str(r.path),
    route: str(r.route),
    findings: readFindings(r),
    written: r.written !== false,
    message: str(r.message),
    fixed: Array.isArray(r.fixed) ? r.fixed.filter((x): x is string => typeof x === 'string') : [],
  };
}
