import { q, setClass, setDisabled, setHidden, setText, setTitle, setValue } from '../ui/dom';
import { icon } from '../ui/icons';
import { onLanguage, t } from '../ui/i18n';
import { DEFAULT_TEMPLATE, type RigController, type Stage } from './rig';
import { KIND_KEYS, specOf, templateFor, type ToggleId } from './limbs/kinds';
import type { RigTemplate } from './types';

const KINDS = KIND_KEYS;
const KIND_LABEL: Record<string, string> = { humanoid: 'Humanoid', quadruped: 'Quadruped', bird: 'Bird', multileg: 'Multi-leg', tentacle: 'Tentacle', prop: 'Prop', mechanical: 'Mechanical' };
const STEPS = ['Check', 'Markers', 'Skeleton', 'Bind', 'Controls'] as const;
const STEP_STAGE: Record<(typeof STEPS)[number], number> = { Check: 0, Markers: 1, Skeleton: 2, Bind: 3, Controls: 4 };
const STAGE_INDEX: Record<Stage, number> = { none: 0, markers: 1, skeleton: 2, bound: 3 };
const FIELDS = [
  { id: 'spine', label: 'Spine', min: 1, max: 64 },
  { id: 'neck', label: 'Neck', min: 1, max: 4 },
  { id: 'legs', label: 'Leg pairs', min: 0, max: 8 },
  { id: 'segments', label: 'Segments', min: 0, max: 64 },
  { id: 'tail', label: 'Tail', min: 0, max: 32 },
] as const;
const TOGGLES: Array<{ id: ToggleId; label: string }> = [
  { id: 'face', label: 'Face' },
  { id: 'digitigrade', label: 'Digitigrade' },
  { id: 'ears', label: 'Ears' },
  { id: 'jaw', label: 'Jaw' },
];

export interface StripHooks {
  onCheck(): void;
  onBind(): void;
  onControls(): void;
}

export class RigStrip {
  private readonly kind: HTMLSelectElement;
  private readonly fingers: HTMLSelectElement;
  private readonly toggles = new Map<ToggleId, HTMLButtonElement>();
  private readonly on = new Map<ToggleId, boolean>();
  private readonly nums = new Map<string, HTMLInputElement>();
  private readonly steps = new Map<string, HTMLButtonElement>();
  private readonly guess: HTMLButtonElement;
  private readonly build: HTMLButtonElement;
  private readonly parts: HTMLElement;
  private curKind = 'humanoid';
  private docKey = '';

  constructor(private readonly host: HTMLElement, private readonly rig: RigController, private readonly hooks: StripHooks) {
    const root = host;
    const steps = STEPS.map((s, i) => `<button type="button" class="frg-ws-step" data-step="${s}"><span class="frg-ws-step-n">${i + 1}</span><span class="frg-ws-step-l"></span></button>`).join('<span class="frg-ws-step-bar"></span>');
    const tog = TOGGLES.map((x) => `<button type="button" class="frg-ws-toggle" data-tog="${x.id}" aria-pressed="false"><span></span></button>`).join('');
    const nums = FIELDS.map((f) => `<label class="frg-ws-field" data-f="${f.id}"><span class="frg-ws-field-l" data-l="${f.id}"></span><input type="number" class="cv-input frg-ws-num" data-num="${f.id}" min="${f.min}" max="${f.max}" step="1"></label>`).join('');
    root.insertAdjacentHTML('beforeend',
      `<div class="frg-ws-strip-row frg-ws-strip-steps">${steps}<span class="frg-ws-strip-gap"></span>` +
      `<button type="button" class="frg-ws-act" data-act="guess">${icon('markers', 14)}<span></span></button>` +
      `<button type="button" class="frg-ws-act is-primary" data-act="build">${icon('skeleton', 14)}<span></span></button></div>` +
      '<div class="frg-ws-strip-row frg-ws-strip-tpl">' +
      '<label class="frg-ws-field"><span class="frg-ws-field-l" data-l="kind"></span><select class="cv-input frg-ws-kind" aria-label="Template"></select></label>' +
      '<div class="frg-ws-tpl-fields">' +
      '<label class="frg-ws-field" data-f="fingers"><span class="frg-ws-field-l" data-l="fingers"></span><select class="cv-input frg-ws-fingers" aria-label="Fingers"></select></label>' +
      `${nums}${tog}<span class="frg-ws-parts" data-parts></span></div></div>`);
    this.kind = q(root, '.frg-ws-kind');
    this.fingers = q(root, '.frg-ws-fingers');
    this.parts = q(root, '[data-parts]');
    root.querySelectorAll<HTMLButtonElement>('[data-tog]').forEach((b) => this.toggles.set(b.dataset.tog as ToggleId, b));
    this.guess = q(root, '[data-act="guess"]');
    this.build = q(root, '[data-act="build"]');
    root.querySelectorAll<HTMLInputElement>('[data-num]').forEach((n) => this.nums.set(n.dataset.num ?? '', n));
    root.querySelectorAll<HTMLButtonElement>('[data-step]').forEach((b) => this.steps.set(b.dataset.step ?? '', b));
    for (const k of KINDS) this.kind.add(new Option('', k));
    for (const n of [0, 1, 3, 5]) this.fingers.add(new Option('', String(n)));

    const commit = (): void => { if (this.rig.hasMesh) void this.rig.template(this.read()); };
    this.kind.addEventListener('change', () => {
      const keep = this.read();
      this.write(templateFor(this.kind.value, { spine: keep.spine }));
      commit();
    });
    this.fingers.addEventListener('change', commit);
    for (const n of this.nums.values()) n.addEventListener('change', commit);
    for (const [id, b] of this.toggles) b.addEventListener('click', () => { this.on.set(id, !this.on.get(id)); this.paintToggles(); commit(); });
    this.guess.addEventListener('click', () => { void this.rig.guess(false, this.read()); });
    this.build.addEventListener('click', () => { void this.rig.build(); });
    root.addEventListener('click', (e) => {
      const b = (e.target as HTMLElement).closest<HTMLButtonElement>('[data-step]');
      if (!b || b.disabled) return;
      if (b.dataset.step === 'Check') this.hooks.onCheck();
      else if (b.dataset.step === 'Markers') this.rig.setMode(this.rig.mode === 'markers' ? 'view' : 'markers');
      else if (b.dataset.step === 'Skeleton') this.rig.setMode(this.rig.mode === 'skeleton' ? 'view' : 'skeleton');
      else if (b.dataset.step === 'Bind') this.hooks.onBind();
      else if (b.dataset.step === 'Controls') this.hooks.onControls();
    });

    this.write(DEFAULT_TEMPLATE);
    this.paintLabels();
    this.paint();
    onLanguage(() => { this.paintLabels(); this.paint(); });
    rig.onChange(() => this.paint());
  }

  private syncKind(kind: string): void {
    this.curKind = kind;
    const spec = specOf(kind);
    const show = new Set<string>(spec.nums.map((n) => n.id));
    if (spec.fingers) show.add('fingers');
    this.host.querySelectorAll<HTMLElement>('[data-f]').forEach((f) => setHidden(f, !show.has(f.dataset.f ?? '')));
    for (const [id, b] of this.toggles) setHidden(b, !spec.toggles.some((x) => x.id === id));
    setHidden(this.parts, !spec.parts);
    for (const n of spec.nums) {
      const input = this.nums.get(n.id);
      if (!input) continue;
      if (input.min !== String(n.min)) input.min = String(n.min);
      if (input.max !== String(n.max)) input.max = String(n.max);
      setText(this.host.querySelector(`[data-l="${n.id}"]`), t(n.label));
    }
  }

  read(): RigTemplate {
    const kind = this.kind.value || 'humanoid';
    const spec = specOf(kind);
    const num = (id: string, fallback: number): number => {
      const v = Number(this.nums.get(id)?.value);
      const f = spec.nums.find((x) => x.id === id) ?? FIELDS.find((x) => x.id === id);
      const raw = Number.isFinite(v) && this.nums.get(id)?.value !== '' ? Math.round(v) : fallback;
      return f ? Math.min(f.max, Math.max(f.min, raw)) : raw;
    };
    const tpl = templateFor(kind);
    const out: RigTemplate = { ...tpl, fingers: spec.fingers ? Number(this.fingers.value || '5') : 0 };
    for (const n of spec.nums) out[n.id] = num(n.id, tpl[n.id] ?? n.min);
    for (const x of spec.toggles) out[x.id] = this.on.get(x.id) === true;
    return out;
  }

  private write(tpl: RigTemplate): void {
    setValue(this.kind, tpl.kind);
    setValue(this.fingers, String(tpl.fingers));
    const dflt = templateFor(tpl.kind);
    for (const f of FIELDS) { const n = this.nums.get(f.id); if (n) setValue(n, String(tpl[f.id] ?? dflt[f.id] ?? f.min)); }
    for (const x of TOGGLES) this.on.set(x.id, tpl[x.id] ?? dflt[x.id] ?? false);
    this.syncKind(tpl.kind);
    this.paintToggles();
  }

  private paintToggles(): void {
    for (const [id, b] of this.toggles) {
      const on = this.on.get(id) === true;
      setClass(b, 'is-on', on);
      const v = on ? 'true' : 'false';
      if (b.getAttribute('aria-pressed') !== v) b.setAttribute('aria-pressed', v);
    }
  }

  private paintLabels(): void {
    for (const o of Array.from(this.kind.options)) if (o.textContent !== t(KIND_LABEL[o.value] ?? o.value)) o.textContent = t(KIND_LABEL[o.value] ?? o.value);
    for (const o of Array.from(this.fingers.options)) if (o.textContent !== (o.value === '0' ? t('None') : o.value)) o.textContent = o.value === '0' ? t('None') : o.value;
    const names: Record<string, string> = { kind: 'Template', fingers: 'Fingers', spine: 'Spine', neck: 'Neck', tail: 'Tail', legs: 'Leg pairs', segments: 'Segments' };
    for (const id of Object.keys(names)) setText(this.host.querySelector(`[data-l="${id}"]`), t(names[id] ?? id));
    for (const n of specOf(this.curKind).nums) setText(this.host.querySelector(`[data-l="${n.id}"]`), t(n.label));
    for (const x of TOGGLES) { const b = this.toggles.get(x.id); if (b) setText(q(b, 'span'), t(x.label)); }
    setText(q(this.guess, 'span:not(.icon)'), t('Guess markers'));
    setText(q(this.build, 'span:not(.icon)'), t('Build skeleton'));
    for (const [id, b] of this.steps) setText(q(b, '.frg-ws-step-l'), t(id));
  }

  paint(): void {
    const rig = this.rig;
    const doc = rig.summary ? `${rig.summary.name}|${rig.summary.path ?? ''}|${rig.summary.meshes.map((m) => `${m.name}:${m.vertices}`).join(',')}` : '';
    const fresh = doc !== this.docKey;
    this.docKey = doc;
    if (!this.host.contains(document.activeElement)) {
      if (rig.state?.template) this.write(rig.state.template);
      else if (fresh) this.write(DEFAULT_TEMPLATE);
    }
    const at = STAGE_INDEX[rig.stage];
    for (const [id, b] of this.steps) {
      const idx = STEP_STAGE[id as (typeof STEPS)[number]];
      setClass(b, 'is-current', idx === at);
      setClass(b, 'is-done', idx < at);
      setClass(b, 'is-mode', (id === 'Markers' && rig.mode === 'markers') || (id === 'Skeleton' && rig.mode === 'skeleton') || (id === 'Bind' && rig.mode === 'paint') || (id === 'Controls' && rig.mode === 'pose'));
      setDisabled(b, id === 'Controls' ? !rig.hasMesh || at < STAGE_INDEX.bound : id === 'Bind' ? !rig.hasMesh || at < STAGE_INDEX.skeleton : id !== 'Check' && !rig.hasMesh);
      setTitle(b, id === 'Controls' && at < STAGE_INDEX.bound ? t('Bind the skin first') : id === 'Bind' && at < STAGE_INDEX.skeleton ? t('Build a skeleton first') : '');
    }
    const lock = !rig.hasMesh || rig.busy;
    setDisabled(this.guess, lock);
    setDisabled(this.build, lock || rig.ownStage === 'none');
    setDisabled(this.kind, lock);
    for (const n of this.nums.values()) setDisabled(n, lock);
    setDisabled(this.fingers, lock);
    for (const b of this.toggles.values()) setDisabled(b, lock);
    const n = rig.check?.components.length;
    setText(this.parts, `${t('Components')} ${n === undefined ? '-' : n}`);
  }
}
