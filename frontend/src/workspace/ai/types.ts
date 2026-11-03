import { readLicenceParts, type LicencePart } from '../face/licence-parts';

export type Severity = 'info' | 'warn' | 'conflict';
export type ModelKind = 'local' | 'cloud' | 'byo';

export interface LicenceNote { severity: Severity; text: string; source: string }
export interface Probe { available: boolean; device: string | null; reasons: string[]; vramGb: number | null }
export interface Weight { url: string; sizeMb: number; licence: string; licenceUrl: string }

export interface ModelInfo {
  id: string;
  name: string;
  kind: ModelKind;
  task: string;
  categories: string[];
  codeLicence: string;
  codeLicenceUrl: string;
  weights: Weight[];
  sizeMb: number;
  notes: LicenceNote[];
  installed: boolean;
  needsKey: boolean;
  keySet: boolean;
  probe: Probe | null;
  message: string;
  installing: boolean;
  needsConsent: boolean;
  hardwareOk: boolean;
}

export interface ConsentPlan { parts: LicencePart[]; sourceBuilds: string[] }

export interface Recipe {
  id: string;
  name: string;
  task: string;
  description: string;
  placed: boolean;
  installLine: string;
  downloadMb: number;
  python: string;
  sourceBuilds: string[];
  parts: LicencePart[];
  notes: LicenceNote[];
}

export interface JobState {
  id: string;
  model: string;
  op: string;
  state: string;
  fraction: number;
  stage: string;
  error: string | null;
  result: Record<string, unknown> | null;
}

export interface OptionSpec { name: string; label: string; kind: 'enum' | 'bool' | 'number'; choices: string[]; def: string | number | boolean | null; min: number | null; max: number | null; integer: boolean; help: string }

export function readOptions(raw: unknown): OptionSpec[] {
  const props = rec(rec(raw).properties);
  const out: OptionSpec[] = [];
  for (const [name, p0] of Object.entries(props)) {
    const p = rec(p0);
    const choices = arr(p.enum).filter((x): x is string => typeof x === 'string');
    const kind = choices.length ? 'enum' : p.type === 'boolean' ? 'bool' : p.type === 'number' || p.type === 'integer' ? 'number' : null;
    if (!kind) continue;
    const d = p.default;
    out.push({
      name,
      label: str(p.title, name.replace(/_/g, ' ')),
      kind,
      choices,
      def: typeof d === 'string' || typeof d === 'number' || typeof d === 'boolean' ? d : null,
      min: num(p.minimum),
      max: num(p.maximum),
      integer: p.type === 'integer',
      help: str(p.description),
    });
  }
  return out;
}

export interface CandidateSkin { mesh: number; rows: number }
export interface Candidate { index: number; source: string; joints: number; weights: boolean; label: string; skin: CandidateSkin[] }
export interface CompareRow { group: string; maxDiff: number; agree: number }
export interface CompareResult { rows: CompareRow[]; scoreA: number | null; scoreB: number | null; overall: number | null }

export const rec = (v: unknown): Record<string, unknown> => (v && typeof v === 'object' && !Array.isArray(v) ? (v as Record<string, unknown>) : {});
const str = (v: unknown, d = ''): string => (typeof v === 'string' ? v : d);
const num = (v: unknown): number | null => (typeof v === 'number' && Number.isFinite(v) ? v : null);
const arr = (v: unknown): unknown[] => (Array.isArray(v) ? v : []);

function severity(v: unknown): Severity {
  return v === 'conflict' || v === 'warn' ? v : 'info';
}

export function readNote(raw: unknown): LicenceNote {
  if (typeof raw === 'string') return { severity: 'info', text: raw, source: '' };
  const r = rec(raw);
  return { severity: severity(r.severity), text: str(r.text ?? r.note ?? r.finding ?? r.message), source: str(r.source ?? r.cite ?? r.url) };
}

export function readProbe(raw: unknown): Probe | null {
  const r = rec(raw);
  if (!Object.keys(r).length) return null;
  const device = r.device;
  return {
    available: r.available === true,
    device: typeof device === 'string' ? device : null,
    reasons: arr(r.reasons).filter((x): x is string => typeof x === 'string'),
    vramGb: num(r.vram_gb),
  };
}

export function readModel(raw: unknown): ModelInfo | null {
  const r = rec(raw);
  const id = str(r.id);
  if (!id) return null;
  const m = rec(r.manifest);
  const src = Object.keys(m).length ? { ...m, ...r } : r;
  const code = rec(src.code);
  const status = rec(src.status);
  const kind = str(src.kind, 'local');
  const weights = arr(src.weights).map((w) => {
    const x = rec(w);
    return { url: str(x.url), sizeMb: num(x.size_mb) ?? 0, licence: str(x.licence_spdx), licenceUrl: str(x.licence_url) };
  });
  const sizeMb = num(src.size_mb) ?? weights.reduce((a, w) => a + w.sizeMb, 0);
  const installed = src.installed === true || kind === 'cloud';
  const hw = rec(src.hardware);
  const hardware = Object.keys(hw).length ? { available: hw.ok === true, device: typeof hw.device === 'string' ? hw.device : null, reasons: arr(hw.reasons).filter((x): x is string => typeof x === 'string'), vramGb: null } : null;
  const install = rec(src.install);
  return {
    id,
    name: str(src.name, id),
    kind: kind === 'cloud' || kind === 'byo' ? kind : 'local',
    task: str(src.task),
    categories: arr(src.categories).filter((x): x is string => typeof x === 'string'),
    codeLicence: str(code.licence_spdx),
    codeLicenceUrl: str(code.licence_url),
    weights,
    sizeMb,
    notes: arr(src.licence_notes).map(readNote).filter((n) => n.text),
    installed,
    needsKey: kind === 'cloud',
    keySet: false,
    probe: readProbe(src.probe) ?? hardware,
    message: str(install.error ?? status.message ?? src.message),
    hardwareOk: hw.ok !== false,
    installing: install.state === 'running',
    needsConsent: src.needs_consent === true,
  };
}

export function readModels(raw: unknown): ModelInfo[] {
  const r = rec(raw);
  const list = Array.isArray(raw) ? raw : arr(r.items ?? r.models);
  return list.map(readModel).filter((m): m is ModelInfo => m !== null);
}

const names = (v: unknown): string[] => arr(v).filter((x): x is string => typeof x === 'string');

export function readConsent(raw: unknown): ConsentPlan {
  const r = rec(raw);
  const plan = Object.keys(rec(r.plan)).length ? rec(r.plan) : r;
  return { parts: readLicenceParts(plan.licence_parts), sourceBuilds: names(plan.source_builds) };
}

export function readRecipes(raw: unknown): Recipe[] {
  const out: Recipe[] = [];
  for (const item of arr(rec(raw).items)) {
    const r = rec(item);
    const id = str(r.id);
    if (!id) continue;
    const seen = new Set<string>();
    const notes = [...arr(r.notes), ...arr(r.conflicts), ...arr(r.warnings)].map(readNote).filter((n) => {
      const key = `${n.severity}|${n.text}`;
      if (!n.text || seen.has(key)) return false;
      seen.add(key);
      return true;
    });
    out.push({
      id,
      name: str(r.name, id),
      task: str(r.task),
      description: str(r.description),
      placed: r.recipe_installed === true,
      installLine: str(r.install_line),
      downloadMb: num(r.download_mb) ?? 0,
      python: str(r.python),
      sourceBuilds: names(r.source_builds),
      parts: readLicenceParts(r.licence_parts),
      notes,
    });
  }
  return out;
}

export function readJob(raw: unknown): JobState {
  const r0 = rec(raw);
  const r = rec(r0.job ?? raw);
  const f = num(r.fraction ?? r.progress) ?? 0;
  const result = rec(r.result);
  return {
    id: str(r.id ?? r.job_id),
    model: str(r.model ?? r.model_id ?? r.adapter),
    op: str(r.op ?? r.kind, 'run'),
    state: str(r.state ?? r.status, 'idle'),
    fraction: Math.min(1, Math.max(0, f > 1 ? f / 100 : f)),
    stage: str(r.stage ?? r.message),
    error: typeof r.error === 'string' ? r.error : null,
    result: Object.keys(result).length ? result : null,
  };
}

export function readCandidates(raw: unknown): Candidate[] {
  const r = rec(raw);
  const list = Array.isArray(raw) ? raw : arr(r.candidates ?? r.items);
  return list.map((c, i) => {
    const x = rec(c);
    const joints = Array.isArray(x.joints) ? x.joints.length : num(x.joints) ?? num(x.joint_count) ?? 0;
    const w = x.weights;
    const rowsOf = (v: unknown): number => (Array.isArray(v) ? v.length : num(v) ?? 0);
    const skin: CandidateSkin[] = [];
    const first = rec(w);
    if (Object.keys(first).length) skin.push({ mesh: num(first.mesh) ?? 0, rows: rowsOf(first.rows) });
    for (const m of arr(x.more_weights)) { const y = rec(m); skin.push({ mesh: num(y.mesh) ?? skin.length, rows: rowsOf(y.rows) }); }
    return {
      skin,
      index: num(x.index) ?? i,
      source: str(x.source, 'ai'),
      joints,
      weights: w === true || (!!w && typeof w === 'object' && Object.keys(rec(w)).length > 0) || num(x.weight_rows) !== null && (num(x.weight_rows) ?? 0) > 0,
      label: str(x.label ?? x.name),
    };
  });
}

export function readCompare(raw: unknown): CompareResult {
  const r = rec(raw);
  const regions = arr(r.regions ?? r.groups ?? r.rows ?? r.limbs);
  const rows = regions.map((g) => {
    const x = rec(g);
    return {
      group: str(x.group ?? x.limb ?? x.name),
      maxDiff: num(x.largest_weight_difference) ?? 0,
      agree: num(x.dominant_agreement_percent) ?? 0,
    };
  }).filter((x) => x.group);
  const report = rec(r.report);
  return { rows, scoreA: num(rec(report.a).score), scoreB: num(rec(report.b).score), overall: num(r.dominant_agreement_percent) };
}
