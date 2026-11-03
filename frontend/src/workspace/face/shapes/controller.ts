import { EngineError } from '../../../engine/service';
import type { ShellDeps } from '../../../shell/deps';
import { t } from '../../../ui/i18n';
import type { RigController } from '../../rig';
import { ShapePreview, keyOf } from './preview';
import { readExpressions, readGenCard, readMorphs, readQa, type Brush, type ExprRec, type GenCard, type MorphMeshRec, type QaCard, type Sel } from './types';

const BRUSH_KEY = 'formrig.face.sculpt';

const DEFAULT_BRUSH: Brush = { kind: 'grab', radius: 40, strength: 0.5, falloff: 'smooth', mirror: true };

const message = (err: unknown): string => (err instanceof Error ? err.message : String(err));

function loadBrush(): Brush {
  try {
    const raw = localStorage.getItem(BRUSH_KEY);
    if (!raw) return { ...DEFAULT_BRUSH };
    return { ...DEFAULT_BRUSH, ...(JSON.parse(raw) as Partial<Brush>) };
  } catch { return { ...DEFAULT_BRUSH }; }
}

export interface GenerateOptions { set: string; profile: string; replace: boolean; tongue: string; look: string; lookDegrees: number; jawMax: number; rotate: boolean }

export class ShapesController {
  readonly preview = new ShapePreview();
  meshes: MorphMeshRec[] = [];
  expressions: ExprRec[] = [];
  mesh = -1;
  selected: string | null = null;
  expr: string | null = null;
  qa: QaCard | null = null;
  working = 0;
  note = '';
  commands = new Set<string>();
  genKeys = new Set<string>();
  jawKeys = new Set<string>();
  card: GenCard | null = null;
  sculpting = false;
  brush: Brush = loadBrush();
  rev = 0;
  private ticket = 0;
  private readonly listeners = new Set<() => void>();
  private sculptHook: ((on: boolean) => void) | null = null;
  private sculptSync: (() => void) | null = null;

  private hadMesh = false;

  constructor(readonly deps: ShellDeps, private readonly rig: RigController) {
    rig.onChange(() => {
      if (rig.hasMesh === this.hadMesh) return;
      this.hadMesh = rig.hasMesh;
      void this.refresh();
    });
    void deps.engine.catalogue().then((c) => {
      this.commands = new Set(c.commands.map((x) => x.id));
      const gen = c.commands.find((x) => x.id === 'face.shapes.generate')?.inputSchema.properties;
      this.genKeys = new Set(Object.keys(gen ?? {}));
      this.jawKeys = new Set(Object.keys(gen?.jaw?.properties ?? {}));
      this.emit();
    }).catch(() => undefined);
    deps.engine.onEngineChanged(() => { void this.refresh(); });
    void this.refresh();
  }

  onChange(cb: () => void): void { this.listeners.add(cb); }

  emit(): void { for (const cb of this.listeners) cb(); }

  has(name: string): boolean { return this.commands.has(name); }

  get busy(): boolean { return this.working > 0; }

  get current(): MorphMeshRec | undefined { return this.meshes.find((m) => m.mesh === this.mesh); }

  get sel(): Sel | null { return this.selected !== null && this.mesh >= 0 ? { mesh: this.mesh, name: this.selected } : null; }

  bindSculpt(hook: (on: boolean) => void, sync: () => void): void { this.sculptHook = hook; this.sculptSync = sync; }

  async refresh(): Promise<void> {
    const mine = ++this.ticket;
    let meshes: MorphMeshRec[] = [];
    let expressions: ExprRec[] = [];
    if (this.rig.hasMesh) {
      try {
        const raw = await this.deps.engine.call<unknown>('morph.list');
        meshes = readMorphs(raw);
      } catch (err) {
        const gone = err instanceof EngineError && err.code === 'no_mesh';
        try {
          if (gone) throw err;
          const raw = await this.deps.engine.call<{ morphs?: unknown }>('drive.state');
          meshes = readMorphs({ meshes: raw.morphs });
        } catch { meshes = []; }
      }
      try {
        expressions = readExpressions(await this.deps.engine.call<unknown>('face.expressions'));
      } catch { expressions = []; }
    }
    if (mine !== this.ticket) return;
    meshes = meshes.filter((m) => m.morphs.length > 0);
    this.meshes = meshes;
    this.expressions = expressions;
    if (!meshes.some((m) => m.mesh === this.mesh)) {
      const best = meshes.reduce<MorphMeshRec | null>((a, m) => (!a || m.morphs.length > a.morphs.length ? m : a), null);
      this.mesh = best ? best.mesh : -1;
    }
    if (this.selected !== null && !this.current?.morphs.some((m) => m.name === this.selected)) this.selected = null;
    if (this.expr !== null && !expressions.some((e) => e.name === this.expr)) this.expr = null;
    this.preview.setCatalog(meshes, expressions);
    this.rev++;
    if (this.sculpting && this.selected === null) this.setSculpt(false);
    this.sculptSync?.();
    this.emit();
  }

  private async run<T>(label: string, fn: () => Promise<T>): Promise<T | undefined> {
    const end = this.deps.status.working(label);
    this.working++;
    this.emit();
    try { return await fn(); } catch (err) {
      this.note = message(err);
      this.deps.toast(message(err), 'error');
      this.deps.status.setHint(message(err), true);
      return undefined;
    } finally {
      this.working--;
      end();
      this.emit();
    }
  }

  setMesh(mesh: number): void {
    if (mesh === this.mesh) return;
    this.mesh = mesh;
    this.selected = null;
    if (this.sculpting) this.setSculpt(false);
    this.sculptSync?.();
    this.emit();
  }

  select(name: string | null): void {
    if (name === this.selected) return;
    this.selected = name;
    if (this.sculpting && name === null) this.setSculpt(false);
    this.sculptSync?.();
    this.emit();
  }

  selectExpr(name: string | null): void {
    this.expr = name === this.expr ? null : name;
    this.emit();
  }

  setWeight(mesh: number, name: string, value: number): void {
    this.preview.set(mesh, name, value);
  }

  weightOf(mesh: number, name: string): number {
    return this.preview.weights.get(keyOf(mesh, name)) ?? 0;
  }

  setBrush(patch: Partial<Brush>): void {
    this.brush = { ...this.brush, ...patch };
    this.saveBrush();
    this.sculptSync?.();
    this.emit();
  }

  private saveBrush(): void {
    try { localStorage.setItem(BRUSH_KEY, JSON.stringify(this.brush)); } catch { return; }
  }

  setSculpt(on: boolean): void {
    const sel = this.sel;
    if (on && !sel) return;
    if (on === this.sculpting) return;
    this.sculpting = on;
    if (on && sel && this.weightOf(sel.mesh, sel.name) < 0.999) this.preview.set(sel.mesh, sel.name, 1);
    this.sculptHook?.(on);
    this.emit();
  }

  async generate(o: GenerateOptions): Promise<void> {
    const r = await this.run('Generate shapes', async () => {
      const args: Record<string, unknown> = { set: o.set, profile: o.profile };
      if (o.replace) args.replace = true;
      const g = this.genKeys;
      if (o.tongue !== 'auto' && g.has('tongue')) args.tongue = o.tongue;
      if (o.look === 'morph' && g.has('look')) { args.look = 'morph'; if (g.has('look_degrees')) args.look_degrees = o.lookDegrees; }
      if (o.profile === 'hybrid' && g.has('jaw')) args.jaw = { max_degrees: o.jawMax, ...(!o.rotate && this.jawKeys.has('rotate_coupled') ? { rotate_coupled: false } : {}) };
      return this.deps.engine.call<unknown>('face.shapes.generate', args);
    });
    if (r !== undefined) this.card = readGenCard(r);
    this.note = r === undefined ? this.note : `${t('Shapes generated')}${summaryOf(r)}`;
    this.emit();
  }

  private async edit(label: string, name: string, args: object, done: string): Promise<boolean> {
    const ok = await this.run(label, async () => { await this.deps.engine.call(name, args); return true; });
    if (ok) this.note = t(done);
    this.emit();
    return ok === true;
  }

  scale(factor: number): Promise<boolean> {
    const s = this.sel;
    return s ? this.edit('Scale shape', 'morph.scale', { mesh: s.mesh, name: s.name, factor }, 'Shape scaled') : Promise.resolve(false);
  }

  smooth(iterations: number): Promise<boolean> {
    const s = this.sel;
    return s ? this.edit('Smooth shape', 'morph.smooth', { mesh: s.mesh, name: s.name, iterations }, 'Shape smoothed') : Promise.resolve(false);
  }

  mirror(from: 'left' | 'right', to?: string): Promise<boolean> {
    const s = this.sel;
    if (!s) return Promise.resolve(false);
    const args: Record<string, unknown> = { mesh: s.mesh, name: s.name, from };
    if (to) args.to = to;
    return this.edit('Mirror shape', 'morph.mirror', args, 'Shape mirrored');
  }

  async reset(): Promise<boolean> {
    const s = this.sel;
    return s ? this.edit('Reset shape', 'morph.reset', { mesh: s.mesh, name: s.name }, 'Shape reset') : false;
  }

  async rename(to: string): Promise<boolean> {
    const s = this.sel;
    if (!s) return false;
    const ok = await this.edit('Rename shape', 'morph.rename', { mesh: s.mesh, name: s.name, to }, 'Shape renamed');
    if (ok) { this.preview.rename(s.mesh, s.name, to); this.selected = to; }
    return ok;
  }

  async duplicate(to: string): Promise<boolean> {
    const s = this.sel;
    return s ? this.edit('Duplicate shape', 'morph.duplicate', { mesh: s.mesh, name: s.name, to }, 'Shape duplicated') : false;
  }

  async remove(): Promise<boolean> {
    const s = this.sel;
    if (!s) return false;
    this.preview.set(s.mesh, s.name, 0);
    const ok = await this.edit('Remove shape', 'morph.remove', { mesh: s.mesh, name: s.name }, 'Shape removed');
    if (ok) this.selected = null;
    return ok;
  }

  async saveExpression(e: ExprRec): Promise<boolean> {
    const base = this.expressions.find((x) => x.name === e.name);
    const body: Record<string, unknown> = { ...(base ?? e).rest, name: e.name, kind: base?.kind ?? e.kind, morphs: e.morphs, binary: e.binary };
    if (base?.preset) body.preset = base.preset;
    return this.edit('Save expression', 'face.expression.set', body, 'Expression saved');
  }

  removeExpression(name: string): Promise<boolean> {
    return this.edit('Remove expression', 'face.expression.remove', { name }, 'Expression removed');
  }

  bakeExpression(expression: string, name: string): Promise<boolean> {
    return this.edit('Bake expression', 'morph.from_expression', { expression, name }, 'Expression baked into a shape');
  }

  async runQa(): Promise<void> {
    const r = await this.run('Check shapes', () => this.deps.engine.call<unknown>('face.qa'));
    if (r !== undefined) { this.qa = readQa(r); this.note = t('Check finished'); }
    this.emit();
  }

  async commitStroke(args: object): Promise<boolean> {
    return (await this.run('Sculpt', async () => { await this.deps.engine.call('morph.stroke', args); return true; })) === true;
  }
}

const countOf = (v: unknown): number => (Array.isArray(v) ? v.length : typeof v === 'number' ? v : 0);

function summaryOf(r: unknown): string {
  const o = (r && typeof r === 'object' ? (r as Record<string, unknown>).shapes : null) as Record<string, unknown> | null;
  if (!o || typeof o !== 'object') return '';
  const parts = [`${countOf(o.added)} ${t('added')}`];
  if (countOf(o.replaced) > 0) parts.push(`${countOf(o.replaced)} ${t('replaced')}`);
  if (countOf(o.skipped) > 0) parts.push(`${countOf(o.skipped)} ${t('kept')}`);
  if (typeof o.seconds === 'number') parts.push(`${o.seconds.toFixed(1)} s`);
  return ` · ${parts.join(' · ')}`;
}
