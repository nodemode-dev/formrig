export type ReturnStatus = 'new' | 'inspected' | 'applied' | 'dismissed';

export interface Returned {
  manifest: string;
  file: string;
  app: string;
  send: string;
  doc: string;
  sent: number;
  status: ReturnStatus;
}

export interface ReturnReport {
  linedUp: boolean;
  reason: string;
  file: string;
  format: string;
  sameDocument: boolean | null;
  weightsChangedHere: boolean;
  scale: number | null;
  mirrored: boolean;
  verticesReturned: number;
  verticesOriginal: number;
  verticesMatched: number;
  matchedBy: string;
  split: boolean;
  compared: number;
  edited: number;
  editedTotal: number;
  alsoEditedHere: number;
  twinsFollowing: number;
  overLimit: number;
  histogram: number[];
  jointsOriginal: number;
  jointsReturned: number;
  renamed: number;
  added: string[];
  removed: string[];
  touched: Array<{ joint: string; rows: number }>;
  shapesMatched: number;
  shapesChanged: Array<{ name: string; vertices: number; maxDelta: number }>;
  shapesAdded: string[];
  shapesRemoved: string[];
  warnings: string[];
}

type Rec = Record<string, unknown>;

const rec = (v: unknown): Rec => (v && typeof v === 'object' && !Array.isArray(v) ? (v as Rec) : {});
const num = (v: unknown, d = 0): number => (typeof v === 'number' && Number.isFinite(v) ? v : d);
const str = (v: unknown, d = ''): string => (typeof v === 'string' ? v : d);
const list = (v: unknown): unknown[] => (Array.isArray(v) ? v : []);
const names = (v: unknown): string[] => list(v).map((x) => (typeof x === 'string' ? x : str(rec(x).name) || str(rec(x).joint))).filter(Boolean);

const STATUSES: ReturnStatus[] = ['new', 'inspected', 'applied', 'dismissed'];
const BINS = ['1e-4..1e-3', '1e-3..1e-2', '1e-2..1e-1', '1e-1..1'];

export function readReturns(raw: unknown): Returned[] {
  const out: Returned[] = [];
  for (const item of list(raw)) {
    const r = rec(item);
    const manifest = str(r.manifest);
    if (!manifest) continue;
    const status = str(r.status) as ReturnStatus;
    out.push({
      manifest,
      file: str(r.file),
      app: str(r.app),
      send: str(r.send),
      doc: str(r.doc),
      sent: num(r.sent),
      status: STATUSES.includes(status) ? status : 'new',
    });
  }
  return out;
}

export function readReport(raw: unknown): ReturnReport {
  const r = rec(raw);
  const id = rec(r.identity);
  const sim = rec(r.similarity);
  const jt = rec(r.joints);
  const vx = rec(r.vertices);
  const rows = rec(r.rows);
  const sh = rec(r.shapes);
  const hist = rec(rows.histogram);
  return {
    linedUp: r.lined_up !== false,
    reason: str(r.reason),
    file: str(r.file),
    format: str(r.format),
    sameDocument: typeof id.same_document === 'boolean' ? id.same_document : null,
    weightsChangedHere: id.weights_changed_here === true,
    scale: typeof sim.scale === 'number' && Number.isFinite(sim.scale) ? sim.scale : null,
    mirrored: sim.mirrored === true,
    verticesReturned: num(vx.returned),
    verticesOriginal: num(vx.original),
    verticesMatched: num(vx.matched),
    matchedBy: str(vx.by),
    split: vx.split === true,
    compared: num(rows.compared),
    edited: num(rows.edited),
    editedTotal: num(rows.edited_total, num(rows.edited)),
    alsoEditedHere: num(rows.also_edited_here),
    twinsFollowing: num(rows.twins_following),
    overLimit: num(rows.over_limit_skipped),
    histogram: BINS.map((b) => num(hist[b])),
    jointsOriginal: num(jt.original),
    jointsReturned: num(jt.returned),
    renamed: list(jt.renamed).length,
    added: names(jt.added),
    removed: names(jt.removed),
    touched: list(r.joints_touched).map((x) => ({ joint: str(rec(x).joint), rows: num(rec(x).rows) })).filter((x) => x.joint !== ''),
    shapesMatched: num(sh.matched),
    shapesChanged: list(sh.changed).map((x) => ({ name: str(rec(x).name), vertices: num(rec(x).vertices), maxDelta: num(rec(x).max_delta) })),
    shapesAdded: names(sh.added),
    shapesRemoved: names(sh.removed),
    warnings: list(r.warnings).filter((x): x is string => typeof x === 'string'),
  };
}
