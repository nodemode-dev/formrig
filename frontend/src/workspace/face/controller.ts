import { serviceUrl } from '../../engine/service';
import type { ShellDeps } from '../../shell/deps';
import { t, tn } from '../../ui/i18n';
import type { RigController } from '../rig';
import type { DocSummary, Vec3 } from '../types';
import { askAddonLicense } from './addon-dialog';
import { EMPTY_FACE, INTERIOR, LANDMARK_NAMES, readAddon, readFace, readParts, TIERS, type AddonInfo, type FaceInfo, type FaceLandmark, type FacePart, type LookType, type Stylized, type Tier } from './types';

const TIER_KEY = 'formrig.face.tier';
const MIRROR_KEY = 'formrig.face.mirror';
const STYLIZED_KEY = 'formrig.face.stylized';
const ADDON_ID = 'mediapipe';
const FALLBACK_ADDON: AddonInfo = { id: ADDON_ID, name: 'MediaPipe Face Landmarker', license: 'Apache-2.0', licenseUrl: 'https://www.apache.org/licenses/LICENSE-2.0', sizeMb: null, installed: false, available: true, message: '' };

export const MOUTH_POINTS = ['mouth_l', 'mouth_r', 'lip_lower_mid'] as const;

const message = (err: unknown): string => (err instanceof Error ? err.message : String(err));
const sleep = (ms: number): Promise<void> => new Promise((r) => setTimeout(r, ms));

function load(key: string): string | null {
  try { return localStorage.getItem(key); } catch { return null; }
}

function save(key: string, value: string): void {
  try { localStorage.setItem(key, value); } catch { return; }
}

export class FaceController {
  summary: DocSummary | null = null;
  info: FaceInfo = { ...EMPTY_FACE, parts: [], landmarks: new Map(), joints: [] };
  available: boolean | null = null;
  tier: Tier = 'standard';
  mirror = true;
  working = 0;
  note = '';
  addonNote = '';
  progress: number | null = null;
  lookAtOn = false;
  lookType: LookType = 'bone';
  stylized: Stylized = 'auto';
  mouthPrompt = false;
  placing: string | null = null;
  keys = new Map<string, Set<string>>();
  active: string | null = null;
  frameHook: (() => void) | null = null;
  private ticket = 0;
  private readonly listeners = new Set<() => void>();

  constructor(private readonly deps: ShellDeps, readonly rig: RigController) {
    const tier = load(TIER_KEY);
    if (tier && (TIERS as readonly string[]).includes(tier)) this.tier = tier as Tier;
    this.mirror = load(MIRROR_KEY) !== '0';
    const sty = load(STYLIZED_KEY);
    if (sty === 'off' || sty === 'force') this.stylized = sty;
  }

  onChange(cb: () => void): void { this.listeners.add(cb); }

  emit(): void { for (const cb of this.listeners) cb(); }

  get hasMesh(): boolean { return this.rig.hasMesh; }

  get hasSkeleton(): boolean { return (this.summary?.skeleton?.joints.length ?? 0) > 0; }

  get built(): boolean { return this.info.joints.length > 0; }

  get editing(): boolean { return this.rig.mode === 'face'; }

  get hasSkin(): boolean { return this.info.parts.some((p) => p.role === 'skin'); }

  meshName(i: number): string { return this.summary?.meshes[i]?.name ?? `${t('Mesh')} ${i}`; }

  setTier(tier: Tier): void {
    if (tier === this.tier) return;
    this.tier = tier;
    save(TIER_KEY, tier);
    this.emit();
  }

  supports(command: string, key: string): boolean { return this.keys.get(command)?.has(key) === true; }

  setStylized(value: Stylized): void {
    if (value === this.stylized) return;
    this.stylized = value;
    save(STYLIZED_KEY, value);
    this.emit();
  }

  async setLookType(type: LookType): Promise<void> {
    if (type === this.lookType) return;
    this.lookType = type;
    this.emit();
    if (this.info.target) await this.setLookAt(this.info.target);
  }

  get mouthManual(): boolean { return this.mouthPrompt || this.info.mouth?.needsManual === true; }

  mouthPlaced(name: string): boolean { return this.info.landmarks.get(name)?.source === 'user'; }

  armMouth(name: string | null): void {
    this.placing = name === this.placing ? null : name;
    if (this.placing && !this.editing) this.setEditing(true);
    this.emit();
  }

  nextMouth(): string | null { return MOUTH_POINTS.find((n) => !this.mouthPlaced(n)) ?? null; }

  async placeMouth(name: string, p: Vec3): Promise<void> {
    const done = await this.run('Place mouth', async () => {
      await this.deps.engine.call('face.landmark.set', { name, p, mirror: false });
      await this.fetchState();
      return true;
    });
    if (!done) return;
    this.placing = this.nextMouth();
    if (this.placing) { this.emit(); return; }
    await this.run('Find landmarks', async () => {
      const args: Record<string, unknown> = { method: 'geometric' };
      if (this.supports('face.landmarks', 'min_confidence')) args.min_confidence = 0;
      if (this.stylized !== 'auto' && this.supports('face.landmarks', 'stylized')) args.stylized = this.stylized;
      const r = await this.deps.engine.call<unknown>('face.landmarks', args);
      const next = readFace(r);
      if (next.landmarks.size) this.apply({ ...next, parts: next.parts.length ? next.parts : this.info.parts });
      await this.fetchState();
      this.mouthPrompt = false;
      this.note = `${tn(this.info.landmarks.size, '{n} landmark', '{n} landmarks')} · ${t('Mouth set by hand')}`;
      return true;
    });
  }

  setMirror(on: boolean): void {
    this.mirror = on;
    save(MIRROR_KEY, on ? '1' : '0');
    this.emit();
  }

  setEditing(on: boolean): void {
    if (on === this.editing) return;
    this.rig.setMode(on ? 'face' : 'view');
  }

  setActive(name: string | null): void {
    if (name === this.active) return;
    this.active = name;
    this.emit();
  }

  setSummary(s: DocSummary | null): void {
    this.summary = s;
    void this.fetchState();
    if (s) void this.loadAddonNote();
    this.emit();
  }

  private async loadAddonNote(): Promise<void> {
    const info = await this.addonInfo();
    const note = info?.installed ? info.note ?? '' : '';
    if (note === this.addonNote) return;
    this.addonNote = note;
    this.emit();
  }

  private async detect(): Promise<boolean> {
    if (this.available === true) return true;
    try {
      const cat = await this.deps.engine.catalogue();
      this.available = cat.commands.some((c) => c.id === 'face.state');
      for (const c of cat.commands) if (c.id === 'face.lookat' || c.id === 'face.landmarks' || c.id === 'face.build') this.keys.set(c.id, new Set(Object.keys(c.inputSchema.properties ?? {})));
    } catch { this.available = false; }
    return this.available;
  }

  private reset(): void {
    this.info = { ...EMPTY_FACE, parts: [], landmarks: new Map(), joints: [] };
    this.lookAtOn = false;
    this.mouthPrompt = false;
    this.placing = null;
  }

  private latest: Promise<void> = Promise.resolve();

  async fetchState(): Promise<void> {
    const p = this.load();
    this.latest = p;
    await p;
    await this.latest;
  }

  private async load(): Promise<void> {
    const mine = ++this.ticket;
    if (!this.summary || !this.hasMesh) {
      this.reset();
      this.emit();
      return;
    }
    if (!(await this.detect())) {
      if (mine !== this.ticket) return;
      this.reset();
      this.emit();
      return;
    }
    try {
      const r = await this.deps.engine.call<unknown>('face.state');
      if (mine !== this.ticket) return;
      this.apply(readFace(r));
    } catch {
      if (mine !== this.ticket) return;
      this.reset();
    }
    this.emit();
  }

  private apply(next: FaceInfo): void {
    const old = new Map(this.info.parts.map((p) => [`${p.mesh}:${p.component ?? 'x'}`, p]));
    next.parts = next.parts.map((p) => {
      const o = old.get(`${p.mesh}:${p.component ?? 'x'}`);
      return o ? { ...p, name: p.name ?? o.name, vertices: p.vertices ?? o.vertices } : p;
    });
    next.mouth ??= this.info.mouth;
    this.info = next;
    this.lookAtOn = next.target !== null;
    if (next.lookType) this.lookType = next.lookType;
    if (this.active && !next.landmarks.has(this.active)) this.active = null;
  }

  private async run<T>(label: string, fn: () => Promise<T>): Promise<T | undefined> {
    const end = this.deps.status.working(label);
    this.working++;
    this.note = '';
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

  async findParts(): Promise<void> {
    await this.run('Find face parts', async () => {
      const r = await this.deps.engine.call<unknown>('face.parts');
      const parts = readParts(r);
      if (parts.length) this.info = { ...this.info, parts };
      await this.fetchState();
      this.note = this.hasSkin ? t('Face parts found') : t('No face skin found');
      return true;
    });
  }

  async setRole(part: FacePart, role: string): Promise<void> {
    const args: Record<string, unknown> = { mesh: part.mesh, role };
    if (part.component !== null) args.component = part.component;
    this.info = { ...this.info, parts: this.info.parts.map((p) => (p === part ? { ...p, role, auto: false } : p)) };
    this.emit();
    await this.run('Set face part', async () => {
      await this.deps.engine.call('face.part.set', args);
      await this.fetchState();
      return true;
    });
  }

  async geometric(): Promise<void> {
    await this.run('Find landmarks', async () => {
      if (!this.info.parts.length) await this.deps.engine.call('face.parts');
      const args: Record<string, unknown> = { method: 'geometric' };
      if (this.stylized !== 'auto' && this.supports('face.landmarks', 'stylized')) args.stylized = this.stylized;
      let r: unknown;
      try { r = await this.deps.engine.call<unknown>('face.landmarks', args); } catch (err) {
        if (!/mouth_manual/.test(`${(err as { code?: string }).code ?? ''} ${message(err)}`)) throw err;
        this.mouthPrompt = true;
        this.placing = this.nextMouth();
        this.note = t('The mouth was not found. Place both mouth corners and the lower lip on the model.');
        return true;
      }
      this.mouthPrompt = false;
      this.placing = null;
      const next = readFace(r);
      if (next.landmarks.size) this.apply({ ...next, parts: next.parts.length ? next.parts : this.info.parts });
      else if (next.mouth) this.info = { ...this.info, mouth: next.mouth };
      await this.fetchState();
      this.note = tn(this.info.landmarks.size, '{n} landmark', '{n} landmarks');
      return true;
    });
  }

  private async post(path: string, body: object): Promise<Response> {
    return fetch(serviceUrl(path), { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) });
  }

  private async addonInfo(): Promise<AddonInfo | null> {
    try {
      const r = await fetch(serviceUrl('/api/addons/'), { cache: 'no-store' });
      if (!r.ok) return null;
      const body = (await r.json()) as unknown;
      const list = Array.isArray(body) ? body : body && typeof body === 'object' && Array.isArray((body as { items?: unknown }).items) ? (body as { items: unknown[] }).items : [];
      for (const raw of list) {
        const a = readAddon(raw);
        if (a && a.id === ADDON_ID) return { ...FALLBACK_ADDON, ...a, license: a.license || FALLBACK_ADDON.license, licenseUrl: a.licenseUrl || FALLBACK_ADDON.licenseUrl };
      }
    } catch { return null; }
    return null;
  }

  private async installAddon(): Promise<boolean> {
    const r = await this.post(`/api/addons/${ADDON_ID}/install`, { accept_license: true });
    if (!r.ok) throw new Error(await errorText(r));
    this.progress = 0;
    this.emit();
    for (let i = 0; i < 1800; i++) {
      await sleep(i < 4 ? 400 : 1000);
      let p: Record<string, unknown> = {};
      try {
        const pr = await fetch(serviceUrl(`/api/addons/${ADDON_ID}/progress`), { cache: 'no-store' });
        if (pr.ok) p = (await pr.json()) as Record<string, unknown>;
      } catch { continue; }
      const state = String(p.state ?? p.status ?? '').toLowerCase();
      const raw = Number(p.progress ?? p.fraction ?? p.percent);
      if (Number.isFinite(raw)) this.progress = Math.min(1, Math.max(0, raw > 1 ? raw / 100 : raw));
      const msg = typeof p.message === 'string' ? p.message : typeof p.detail === 'string' ? p.detail : '';
      this.note = msg ? msg : `${t('Installing')} ${Math.round((this.progress ?? 0) * 100)}%`;
      this.emit();
      if (p.error || state === 'error' || state === 'failed') throw new Error(typeof p.error === 'string' ? p.error : msg || t('Install failed'));
      if (p.done === true || state === 'installed' || state === 'done' || state === 'complete' || state === 'ready') return true;
    }
    throw new Error(t('Install timed out'));
  }

  async ai(): Promise<void> {
    if (!this.hasMesh) return;
    await this.run('AI landmarks', async () => {
      const attempt = async (): Promise<'ok' | 'addon'> => {
        const r = await this.post('/api/face/landmarks/ai', {});
        if (r.status === 409) return 'addon';
        if (!r.ok) throw new Error(await errorText(r));
        return 'ok';
      };
      const known = await this.addonInfo();
      let res: 'ok' | 'addon' = known && !known.installed ? 'addon' : await attempt();
      if (res === 'addon') {
        const info = known ?? FALLBACK_ADDON;
        if (!info.available) throw new Error(info.message || t('This add-on is not available on this platform'));
        if (!(await askAddonLicense(info))) { this.note = t('Install cancelled'); return false; }
        try { await this.installAddon(); } finally { this.progress = null; this.emit(); }
        res = await attempt();
        if (res === 'addon') throw new Error(t('The add-on did not install'));
      }
      await this.fetchState();
      this.note = `${tn(this.info.landmarks.size, '{n} landmark', '{n} landmarks')} · ${t('AI')}`;
      return true;
    });
  }

  async moveLandmark(name: string, p: Vec3): Promise<void> {
    const prev = this.info.landmarks.get(name);
    const lm: FaceLandmark = { p, confidence: 1, source: 'user' };
    const landmarks = new Map(this.info.landmarks);
    landmarks.set(name, lm);
    this.info = { ...this.info, landmarks };
    this.emit();
    const done = await this.run('Move landmark', async () => {
      await this.deps.engine.call('face.landmark.set', { name, p, mirror: this.mirror });
      return true;
    });
    if (!done && prev) {
      const back = new Map(this.info.landmarks);
      back.set(name, prev);
      this.info = { ...this.info, landmarks: back };
      this.emit();
    }
    await this.fetchState();
  }

  async build(): Promise<void> {
    await this.run('Build face', async () => {
      const args: Record<string, unknown> = { tier: this.tier };
      if (this.stylized !== 'auto' && this.supports('face.build', 'stylized')) args.stylized = this.stylized;
      if (this.mouthPlaced('mouth_l') && this.supports('face.build', 'min_confidence')) args.min_confidence = 0;
      try { await this.deps.engine.call('face.build', args); } catch (err) {
        if (!/mouth_manual/.test(`${(err as { code?: string }).code ?? ''} ${message(err)}`)) throw err;
        this.mouthPrompt = true;
        this.placing = this.nextMouth();
        this.note = t('The mouth was not found. Place both mouth corners and the lower lip on the model.');
        this.emit();
        return false;
      }
      await this.fetchState();
      this.note = tn(this.info.joints.length, '{n} face joint', '{n} face joints');
      return true;
    });
  }

  async remove(): Promise<void> {
    await this.run('Remove face', async () => {
      await this.deps.engine.call('face.remove');
      await this.fetchState();
      this.note = t('Face rig removed');
      return true;
    });
  }

  defaultTarget(): Vec3 {
    const lm = this.info.landmarks;
    const l = lm.get('eye_l_center')?.p ?? lm.get('eye_l_inner')?.p;
    const r = lm.get('eye_r_center')?.p ?? lm.get('eye_r_inner')?.p;
    const base = l && r ? [(l[0] + r[0]) / 2, (l[1] + r[1]) / 2, (l[2] + r[2]) / 2] : lm.get('nose_tip')?.p ?? [0, 1.6, 0];
    const top = lm.get('head_top')?.p;
    const chin = lm.get('chin')?.p;
    const head = top && chin ? Math.abs(top[1] - chin[1]) : 0.23;
    return [base[0] ?? 0, base[1] ?? 0, (base[2] ?? 0) + Math.max(0.3, head * 1.5)];
  }

  async setLookAt(target: Vec3 | null): Promise<void> {
    const prev = this.info;
    this.info = { ...this.info, target };
    this.lookAtOn = target !== null;
    this.emit();
    const ok = await this.run('Look-at target', async () => {
      const args: Record<string, unknown> = { target };
      if (this.supports('face.lookat', 'type')) args.type = this.lookType;
      await this.deps.engine.call('face.lookat', args);
      return true;
    });
    if (!ok) {
      this.info = prev;
      this.lookAtOn = prev.target !== null;
      this.emit();
    }
  }

  async toggleLookAt(): Promise<void> {
    if (this.info.target) { await this.setLookAt(null); return; }
    this.setEditing(true);
    await this.setLookAt(this.defaultTarget());
  }

  placed(): number { return this.info.landmarks.size; }

  total(): number { return LANDMARK_NAMES.length; }

  isInterior(name: string): boolean { return INTERIOR.test(name); }

  sources(): string {
    const n: Record<string, number> = {};
    for (const l of this.info.landmarks.values()) n[l.source] = (n[l.source] ?? 0) + 1;
    return Object.entries(n).map(([k, v]) => `${v} ${t(SOURCE_LABEL[k] ?? k)}`).join(' · ');
  }
}

export const SOURCE_LABEL: Record<string, string> = { geometric: 'geometric', mediapipe: 'AI', user: 'edited', template: 'template' };

async function errorText(r: Response): Promise<string> {
  try {
    const text = await r.text();
    const body = JSON.parse(text) as { detail?: unknown; message?: unknown };
    if (typeof body.detail === 'string') return body.detail;
    if (typeof body.message === 'string') return body.message;
    return text || r.statusText;
  } catch { return r.statusText || `http_${r.status}`; }
}
