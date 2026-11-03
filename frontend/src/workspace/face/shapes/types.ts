export type BrushKind = 'grab' | 'push' | 'smooth' | 'erase' | 'inflate';
export type Falloff = 'smooth' | 'linear' | 'sharp' | 'constant';

export const BRUSH_KINDS: BrushKind[] = ['grab', 'push', 'smooth', 'erase', 'inflate'];
export const FALLOFFS: Falloff[] = ['smooth', 'linear', 'sharp', 'constant'];

export interface Brush { kind: BrushKind; radius: number; strength: number; falloff: Falloff; mirror: boolean }

export interface MorphEntry { name: string; index: number; maxDelta: number; edited: boolean }
export interface MorphMeshRec { mesh: number; name: string; morphs: MorphEntry[] }

export interface ExprMorph { mesh: number; name: string; weight: number }

export interface ExprRec {
  name: string;
  kind: string;
  preset?: string;
  morphs: ExprMorph[];
  binary: boolean;
  rest: Record<string, unknown>;
}

export interface QaRow { name: string; flagged: boolean; values: Array<[string, string]> }
export interface QaCard { summary: Array<[string, string]>; rows: QaRow[] }

export interface Sel { mesh: number; name: string }

export interface GenCard { rows: Array<[string, string]>; reason: string }

export const TONGUES: Array<[string, string]> = [['auto', 'Automatic'], ['omit', 'Leave out'], ['pad', 'Empty shape'], ['synth', 'Synthesise a tongue']];
export const LOOKS: Array<[string, string]> = [['none', 'None'], ['morph', 'Shapes']];

const num = (v: unknown, d = 0): number => (typeof v === 'number' && Number.isFinite(v) ? v : d);
const rec = (v: unknown): Record<string, unknown> => (v && typeof v === 'object' ? (v as Record<string, unknown>) : {});

export function readMorphs(raw: unknown): MorphMeshRec[] {
  const r = rec(raw);
  const list = Array.isArray(r.meshes) ? r.meshes : Array.isArray(raw) ? raw : [];
  const out: MorphMeshRec[] = [];
  list.forEach((m, at) => {
    const o = rec(m);
    const morphs = Array.isArray(o.morphs) ? o.morphs : [];
    out.push({
      mesh: num(o.mesh, at),
      name: typeof o.name === 'string' ? o.name : `Mesh ${at}`,
      morphs: morphs.map((x, i) => {
        const e = rec(x);
        return {
          name: typeof e.name === 'string' ? e.name : `morph ${i}`,
          index: num(e.index, i),
          maxDelta: num(e.max_delta ?? e.maxDelta ?? e.max, 0),
          edited: e.edited === true,
        };
      }),
    });
  });
  return out;
}

const TONGUE_STATE: Record<string, string> = { absent: 'No tongue', present: 'Present', padded: 'Empty shape', synth: 'Synthesised' };

export function readGenCard(raw: unknown): GenCard | null {
  const s = rec(rec(raw).shapes);
  if (Object.keys(s).length === 0) return null;
  const jaw = rec(s.jaw);
  const look = rec(s.look);
  const used = typeof s.profile_used === 'string' ? s.profile_used : '';
  const bone = jaw.driver === 'bone';
  const n = (v: unknown, d: number, unit = ''): string => (typeof v === 'number' && Number.isFinite(v) ? `${v.toFixed(d)}${unit}` : '-');
  const morphs = Array.isArray(look.morphs) ? look.morphs.length : typeof look.morphs === 'number' ? look.morphs : 0;
  const warn = Array.isArray(s.warnings) && typeof s.warnings[0] === 'string' ? s.warnings[0] : '';
  const reason = typeof jaw.reason === 'string' && jaw.reason ? jaw.reason : warn;
  return {
    rows: [
      ['Driver', used === 'hybrid' || bone ? 'Jaw bone' : 'Full shape'],
      ['Angle', bone ? n(jaw.angle_degrees, 1) : '-'],
      ['Fit', typeof jaw.r2 === 'number' ? n(jaw.r2 * 100, 0, ' %') : '-'],
      ['Arc error', typeof jaw.arc_error_percent === 'number' ? n(jaw.arc_error_percent, 2, ' %') : '-'],
      ['Tongue', TONGUE_STATE[typeof s.tongue === 'string' ? s.tongue : ''] ?? '-'],
      ['Eye look', morphs > 0 ? `${morphs}` : '-'],
      ['Neck', typeof rec(s.fit).neck_vertices === 'number' && (rec(s.fit).neck_vertices as number) > 0 ? String(rec(s.fit).neck_vertices) : '-'],
      ['Turned', Array.isArray(jaw.rotated) && jaw.rotated.length > 0 ? String(jaw.rotated.length) : '-'],
      ['Seal', n(rec(jaw.coupled_check).seal_gap_mm_hybrid, 2, ' mm')],
      ['Plain', n(rec(jaw.coupled_check).seal_gap_mm_naive, 2, ' mm')],
    ],
    reason,
  };
}

export function readExpressions(raw: unknown): ExprRec[] {
  const r = rec(raw);
  const list = Array.isArray(r.expressions) ? r.expressions : Array.isArray(raw) ? raw : [];
  return list.map((x) => {
    const e = rec(x);
    const morphs = Array.isArray(e.morphs) ? e.morphs : [];
    return {
      name: typeof e.name === 'string' ? e.name : '',
      kind: typeof e.kind === 'string' ? e.kind : 'custom',
      preset: typeof e.preset === 'string' ? e.preset : undefined,
      binary: e.binary === true,
      morphs: morphs.map((m) => {
        const o = rec(m);
        return { mesh: num(o.mesh, 0), name: typeof o.name === 'string' ? o.name : '', weight: num(o.weight, 1) };
      }).filter((m) => m.name !== ''),
      rest: Object.fromEntries(['joints', 'overrideBlink', 'overrideLookAt', 'overrideMouth'].filter((k) => e[k] !== undefined && e[k] !== null).map((k) => [k, e[k]])),
    };
  }).filter((e) => e.name !== '');
}

const fixed = (v: unknown, d = 3): string => (typeof v === 'number' && Number.isFinite(v) ? String(Math.round(v * 10 ** d) / 10 ** d) : '');
const percent = (v: unknown): string => (typeof v === 'number' && Number.isFinite(v) ? `${Math.round(v * 1000) / 10}%` : '');

export function readQa(raw: unknown): QaCard {
  const r = rec(raw);
  const checks = rec(r.checks);
  const fit = rec(r.fit);
  const lids = Array.isArray(checks.lid_closure) ? checks.lid_closure.map(rec) : [];
  const lid = (side: string): string => fixed(lids.find((l) => l.side === side)?.gap_closed_iod);
  const summary: Array<[string, string]> = [
    ['Shapes', fixed(r.count, 0)],
    ['Flagged', fixed(r.warned, 0)],
    ['Lip seal gap', fixed(rec(checks.lip_seal).gap_with_mouth_close_iod)],
    ['Fit error', fixed(fit.rms_iod)],
    ['Lid gap left', lid('Left')],
    ['Lid gap right', lid('Right')],
  ];
  const rows: QaRow[] = [];
  for (const item of Array.isArray(r.shapes) ? r.shapes : []) {
    const o = rec(item);
    if (typeof o.name !== 'string') continue;
    const leak = typeof o.leakage === 'number' ? o.leakage : 0;
    const sym = typeof o.symmetry_error === 'number' ? o.symmetry_error : 0;
    const folds = typeof o.interpenetration === 'number' ? o.interpenetration : 0;
    const empty = o.empty === true;
    const values: Array<[string, string]> = [];
    if (empty) values.push(['Empty', '']);
    if (leak > 0.1) values.push(['Leakage', percent(leak)]);
    if (sym > 0.05) values.push(['Symmetry', percent(sym)]);
    if (folds > 0) values.push(['Folds', String(folds)]);
    rows.push({ name: o.name, flagged: values.length > 0, values });
  }
  rows.sort((a, b) => Number(b.flagged) - Number(a.flagged));
  return { summary, rows };
}
