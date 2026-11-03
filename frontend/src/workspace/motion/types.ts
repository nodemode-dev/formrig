export interface SpringJoint { joint: string; hitRadius: number; stiffness: number; gravityPower: number; gravityDir: number[]; dragForce: number }

export interface SpringChain { name: string; center: string | null; colliderGroups: string[]; joints: SpringJoint[] }

export type ColliderShape =
  | { kind: 'sphere'; offset: number[]; radius: number }
  | { kind: 'capsule'; offset: number[]; tail: number[]; radius: number };

export interface Collider { name: string; joint: string; shape: ColliderShape }

export interface SpringGrid { name: string; chains: string[]; links: number; loop: boolean }

export interface Jiggle { name: string; joint: string; preset: string }

export interface SpringState { colliders: Collider[]; groups: Array<{ name: string; colliders: string[] }>; springs: SpringChain[]; grids: SpringGrid[]; jiggle: Jiggle[] }

export const EMPTY_STATE: SpringState = { colliders: [], groups: [], springs: [], grids: [], jiggle: [] };

export interface ColumnFit { name: string; percent: number; flagged: boolean }

export interface GridFit { grid: string; columns: ColumnFit[]; warning: string }

export interface Budget { ok: boolean; over: string[]; transforms: number; colliders: number }

export const JIGGLE_PRESETS: Array<[string, string]> = [['breast', 'Chest'], ['belly', 'Belly'], ['cheek', 'Cheek'], ['custom', 'Custom']];

const named = (v: unknown): Array<[string, Record<string, unknown>]> => {
  if (Array.isArray(v)) return v.map((x): [string, Record<string, unknown>] => { const o = rec(x); return [str(o.name), o]; }).filter(([n]) => n);
  return Object.entries(rec(v)).map(([k, x]): [string, Record<string, unknown>] => { const o = rec(x); return [str(o.name) || k, o]; });
};

export function readGrids(raw: unknown): SpringGrid[] {
  return named(raw).map(([name, o]) => ({
    name,
    chains: arr(o.chains).map(str).filter(Boolean),
    links: typeof o.links === 'number' ? o.links : arr(o.links).length,
    loop: o.loop === true,
  }));
}

export function readGridWarnings(raw: unknown): string[] {
  const r = rec(raw);
  const own = rec(r.spring).gridWarnings;
  const src = rec(rec(r.source).spring).gridWarnings;
  return arr(Array.isArray(own) ? own : src).filter((x): x is string => typeof x === 'string' && x !== '');
}

export function readJiggle(raw: unknown): Jiggle[] {
  return named(raw).map(([name, o]) => ({ name, joint: str(o.joint), preset: str(o.preset) }));
}

export function readFit(raw: unknown, grid: string): GridFit {
  const r = rec(raw);
  const src = Array.isArray(r.columns) ? r.columns : arr(r.chains);
  return {
    grid,
    columns: src.map((c) => { const o = rec(c); return { name: str(o.name ?? o.chain), percent: num(o.rms_percent), flagged: o.flagged === true }; }).filter((c) => c.name),
    warning: str(r.warning),
  };
}

export function readBudget(raw: unknown): Budget | null {
  const b = rec(rec(raw).budget);
  if (Object.keys(b).length === 0) return null;
  return {
    ok: b.ok !== false,
    over: arr(b.over_budget).map((x) => (typeof x === 'string' ? x : str(rec(x).name))).filter(Boolean),
    transforms: num(b.transforms_per_component),
    colliders: num(b.global_colliders),
  };
}

export interface StepJoint { index: number; name: string; local: number[] }

export interface PartInfo { mesh: number; meshName: string; component: number; kind: string; vertices: number }

export const PARAMS = ['stiffness', 'dragForce', 'gravityPower', 'hitRadius'] as const;
export type ParamId = (typeof PARAMS)[number];

export interface ParamSpec { id: ParamId; label: string; min: number; max: number; step: number; digits: number }

export const PARAM_SPECS: ParamSpec[] = [
  { id: 'stiffness', label: 'Stiffness', min: 0, max: 4, step: 0.05, digits: 2 },
  { id: 'dragForce', label: 'Drag', min: 0, max: 1, step: 0.01, digits: 2 },
  { id: 'gravityPower', label: 'Gravity', min: 0, max: 2, step: 0.01, digits: 2 },
  { id: 'hitRadius', label: 'Hit radius', min: 0, max: 0.15, step: 0.002, digits: 3 },
];

type Rec = Record<string, unknown>;

const rec = (v: unknown): Rec => (v && typeof v === 'object' && !Array.isArray(v) ? (v as Rec) : {});
const arr = (v: unknown): unknown[] => (Array.isArray(v) ? v : []);
const num = (v: unknown, d = 0): number => (typeof v === 'number' && Number.isFinite(v) ? v : d);
const str = (v: unknown): string => (typeof v === 'string' ? v : '');
const vec = (v: unknown, n = 3): number[] => {
  const a = arr(v).map((x) => num(x));
  while (a.length < n) a.push(0);
  return a.slice(0, n);
};

function shapeOf(raw: unknown): ColliderShape {
  const s = rec(raw);
  const cap = rec(s.capsule);
  if (Object.keys(cap).length) return { kind: 'capsule', offset: vec(cap.offset), tail: vec(cap.tail), radius: num(cap.radius, 0.05) };
  const sph = rec(s.sphere);
  return { kind: 'sphere', offset: vec(sph.offset), radius: num(sph.radius, 0.05) };
}

export function readState(raw: unknown): SpringState {
  const top = rec(raw);
  const r = Object.keys(rec(top.spring)).length ? rec(top.spring) : Object.keys(rec(top.state)).length ? rec(top.state) : top;
  return {
    grids: readGrids(r.grids),
    jiggle: readJiggle(r.jiggle),
    colliders: arr(r.colliders).map((c) => { const o = rec(c); return { name: str(o.name), joint: str(o.joint), shape: shapeOf(o.shape) }; }).filter((c) => c.name),
    groups: arr(r.colliderGroups).map((g) => { const o = rec(g); return { name: str(o.name), colliders: arr(o.colliders).map(str) }; }),
    springs: arr(r.springs).map((s) => {
      const o = rec(s);
      return {
        name: str(o.name),
        center: str(o.center) || null,
        colliderGroups: arr(o.colliderGroups).map(str),
        joints: arr(o.joints).map((j) => {
          const p = rec(j);
          return { joint: str(p.joint), hitRadius: num(p.hitRadius), stiffness: num(p.stiffness, 1), gravityPower: num(p.gravityPower), gravityDir: vec(p.gravityDir), dragForce: num(p.dragForce, 0.4) };
        }).filter((j) => j.joint),
      };
    }).filter((s) => s.name),
  };
}

export function readStep(raw: unknown, names: string[]): StepJoint[] {
  const top = rec(raw);
  const list = arr(top.joints ?? top.locals ?? top.spring_joints);
  const out: StepJoint[] = [];
  for (const entry of list) {
    const o = rec(entry);
    const local = arr(o.local ?? o.matrix ?? o.m).map((x) => num(x));
    if (local.length < 16) continue;
    let index = typeof o.index === 'number' ? o.index : -1;
    const name = str(o.joint ?? o.name);
    if (index < 0 && name) index = names.indexOf(name);
    if (index < 0) continue;
    out.push({ index, name: name || (names[index] ?? ''), local });
  }
  return out;
}

export function chainValue(c: SpringChain, id: ParamId): number {
  if (!c.joints.length) return 0;
  return c.joints.reduce((a, j) => a + j[id], 0) / c.joints.length;
}

export function readParts(raw: unknown): PartInfo[] {
  const r = rec(raw);
  return arr(r.parts).map((p) => {
    const o = rec(p);
    return { mesh: num(o.mesh_index, 0), meshName: str(o.mesh), component: num(o.component), kind: str(o.kind), vertices: num(o.vertices) };
  });
}
