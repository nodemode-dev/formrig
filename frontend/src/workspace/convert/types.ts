export const TARGETS = ['formrig', 'mixamo', 'ue5', 'unity', 'vrm', 'cc5'] as const;
export type Target = (typeof TARGETS)[number];

export const TARGET_LABEL: Record<Target, string> = {
  formrig: 'FormRig',
  mixamo: 'Mixamo',
  ue5: 'Unreal 5 Mannequin',
  unity: 'Unity Humanoid',
  vrm: 'VRM',
  cc5: 'Character Creator 5',
};

const CONVENTION_LABEL: Record<string, string> = {
  mixamo: 'Mixamo',
  ue5: 'Unreal 5 Mannequin',
  unreal: 'Unreal 5 Mannequin',
  unity: 'Unity Humanoid',
  vrm: 'VRM',
  humanik: 'HumanIK',
  cc: 'CC / AccuRIG',
  cc5: 'Character Creator 5',
  vroid: 'VRoid',
  accurig: 'CC / AccuRIG',
  rigify: 'Rigify',
  arp: 'Auto-Rig Pro',
  auto_rig_pro: 'Auto-Rig Pro',
  bvh: 'CMU / BVH',
  cmu: 'CMU / BVH',
  formrig: 'FormRig',
};

export interface MapEntry { canonical: string; confidence: number | null }

export interface Detection {
  found: boolean;
  convention: string;
  label: string;
  rows: Array<{ index: number; name: string }>;
  extras: Set<string>;
  confidence: number | null;
  map: Map<string, MapEntry>;
  unmapped: string[];
  canonical: string[];
  table: TableStatus;
}

export type TableStatus = 'verified' | 'verified_core' | 'recalled' | 'read_from_file' | '';

export const TABLE_LABEL: Record<string, string> = {
  verified: 'Checked against the vendor',
  verified_core: 'Core names checked, the rest recalled',
  recalled: 'Recalled, not checked',
  read_from_file: 'Read from the file',
};

type Rec = Record<string, unknown>;

const rec = (v: unknown): Rec => (v && typeof v === 'object' && !Array.isArray(v) ? (v as Rec) : {});
const arr = (v: unknown): unknown[] => (Array.isArray(v) ? v : []);
const str = (v: unknown): string => (typeof v === 'string' ? v : '');
const num = (v: unknown): number | null => (typeof v === 'number' && Number.isFinite(v) ? (v > 1 ? v / 100 : v) : null);

export function conventionLabel(id: string): string {
  return CONVENTION_LABEL[id.toLowerCase()] ?? id;
}

const SIDED = ['Shoulder', 'UpperArm', 'LowerArm', 'Hand', 'UpperLeg', 'LowerLeg', 'Foot', 'Toes', 'Eye'];
const FINGERS = ['Thumb', 'Index', 'Middle', 'Ring', 'Little'];
const STAGES = ['Metacarpal', 'Proximal', 'Intermediate', 'Distal'];

export function defaultCanonical(): string[] {
  const out = ['hips', 'spine', 'chest', 'upperChest', 'neck', 'head', 'jaw'];
  for (const side of ['left', 'right']) {
    for (const s of SIDED) out.push(`${side}${s}`);
    for (const f of FINGERS) for (const st of STAGES) if (!(st === 'Metacarpal' && f !== 'Thumb')) out.push(`${side}${f}${st}`);
  }
  return out;
}

function entryOf(v: unknown): MapEntry | null {
  if (typeof v === 'string') return v ? { canonical: v, confidence: null } : null;
  const r = rec(v);
  const canonical = str(r.canonical) || str(r.slot) || str(r.to);
  return canonical ? { canonical, confidence: num(r.confidence) } : null;
}

function readMap(raw: unknown): Map<string, MapEntry> {
  const out = new Map<string, MapEntry>();
  if (Array.isArray(raw)) {
    for (const item of raw) {
      const r = rec(item);
      const joint = str(r.joint) || str(r.name) || str(r.from);
      const e = entryOf(item);
      if (joint && e) out.set(joint, e);
    }
    return out;
  }
  for (const [joint, v] of Object.entries(rec(raw))) {
    const e = entryOf(v);
    if (e) out.set(joint, e);
  }
  return out;
}

function readTable(r: Rec): TableStatus {
  const cr = rec(r.convention);
  for (const v of [r.status, r.convention_status, r.table_status, cr.status, cr.table_status]) {
    if (typeof v === 'string' && (v === 'verified' || v === 'verified_core' || v === 'recalled' || v === 'read_from_file')) return v;
  }
  return '';
}

export function readDetection(raw: unknown): Detection {
  const r = rec(raw);
  const c = r.convention;
  const cr = rec(c);
  const convention = (typeof c === 'string' ? c : str(cr.id) || str(cr.name) || str(cr.convention)).trim();
  const found = convention !== '' && !/^(none|unknown)$/i.test(convention);
  const canon = arr(r.canonical ?? r.canonicals ?? r.canonical_names).filter((x): x is string => typeof x === 'string');
  const unmapped = arr(r.unmapped).map((x) => (typeof x === 'string' ? x : str(rec(x).joint) || str(rec(x).name))).filter((x) => x !== '');
  const rows = [...arr(r.joints), ...arr(r.unmapped)]
    .map((x) => ({ index: Number(rec(x).index), name: str(rec(x).joint) }))
    .filter((x) => Number.isInteger(x.index) && x.name !== '')
    .sort((a, b) => a.index - b.index);
  const extras = new Set(arr(r.unmapped).filter((x) => rec(x).kind === 'known_extra').map((x) => str(rec(x).joint)));
  return {
    found,
    convention,
    label: str(r.label),
    rows,
    extras,
    confidence: num(r.confidence) ?? num(cr.confidence),
    map: readMap(r.map ?? r.mapping ?? r.joints),
    unmapped,
    canonical: canon.length ? canon : defaultCanonical(),
    table: readTable(r),
  };
}
