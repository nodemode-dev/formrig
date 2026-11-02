import { q, setClass, setDisabled, setText, setTitle, setValue } from '../ui/dom';
import { icon } from '../ui/icons';
import { onLanguage, t } from '../ui/i18n';
import { DEFAULT_TEMPLATE, type RigController, type Stage } from './rig';
import type { RigTemplate } from './types';

const KINDS = ['humanoid', 'quadruped', 'bird', 'multileg', 'tentacle', 'prop', 'mechanical'];
const KIND_LABEL: Record<string, string> = { humanoid: 'Humanoid', quadruped: 'Quadruped', bird: 'Bird', multileg: 'Multi-leg', tentacle: 'Tentacle', prop: 'Prop', mechanical: 'Mechanical' };
const STEPS = ['Check', 'Markers', 'Skeleton', 'Bind'] as const;
const STEP_STAGE: Record<(typeof STEPS)[number], number> = { Check: 0, Markers: 1, Skeleton: 2, Bind: 3 };
const STAGE_INDEX: Record<Stage, number> = { none: 0, markers: 1, skeleton: 2, bound: 3 };
const FIELDS = [
  { id: 'spine', label: 'Spine', min: 1, max: 64 },
  { id: 'neck', label: 'Neck', min: 1, max: 4 },
  { id: 'tail', label: 'Tail', min: 0, max: 32 },
] as const;

export interface StripHooks {
  onCheck(): void;
  onBind(): void;
}

export class RigStrip {
  private readonly kind: HTMLSelectElement;
  private readonly fingers: HTMLSelectElement;
  private readonly face: HTMLButtonElement;
  private readonly nums = new Map<string, HTMLInputElement>();
  private readonly steps = new Map<string, HTMLButtonElement>();
  private readonly guess: HTMLButtonElement;
  private readonly build: HTMLButtonElement;
  private faceOn = false;

  constructor(private readonly host: HTMLElement, private readonly rig: RigController, private readonly hooks: StripHooks) {
    const root = host;
    const steps = STEPS.map((s, i) => `<button type="button" class="frg-ws-step" data-step="${s}"><span class="frg-ws-step-n">${i + 1}</span><span class="frg-ws-step-l"></span></button>`).join('<span class="frg-ws-step-bar"></span>');
    const nums = FIELDS.map((f) => `<label class="frg-ws-field"><span class="frg-ws-field-l" data-l="${f.id}"></span><input type="number" class="cv-input frg-ws-num" data-num="${f.id}" min="${f.min}" max="${f.max}" step="1"></label>`).join('');
    root.insertAdjacentHTML('beforeend',
      `<div class="frg-ws-strip-row frg-ws-strip-steps">${steps}<span class="frg-ws-strip-gap"></span>` +
      `<button type="button" class="frg-ws-act" data-act="guess">${icon('markers', 14)}<span></span></button>` +
      `<button type="button" class="frg-ws-act is-primary" data-act="build">${icon('skeleton', 14)}<span></span></button></div>` +
      '<div class="frg-ws-strip-row frg-ws-strip-tpl">' +
      '<label class="frg-ws-field"><span class="frg-ws-field-l" data-l="kind"></span><select class="cv-input frg-ws-kind" aria-label="Template"></select></label>' +
      '<label class="frg-ws-field"><span class="frg-ws-field-l" data-l="fingers"></span><select class="cv-input frg-ws-fingers" aria-label="Fingers"></select></label>' +
      `${nums}<button type="button" class="frg-ws-toggle" data-act="face" aria-pressed="false"><span></span></button></div>`);
    this.kind = q(root, '.frg-ws-kind');
    this.fingers = q(root, '.frg-ws-fingers');
    this.face = q(root, '[data-act="face"]');
    this.guess = q(root, '[data-act="guess"]');
    this.build = q(root, '[data-act="build"]');
    root.querySelectorAll<HTMLInputElement>('[data-num]').forEach((n) => this.nums.set(n.dataset.num ?? '', n));
    root.querySelectorAll<HTMLButtonElement>('[data-step]').forEach((b) => this.steps.set(b.dataset.step ?? '', b));
    for (const k of KINDS) this.kind.add(new Option('', k));
    for (const n of [0, 1, 3, 5]) this.fingers.add(new Option('', String(n)));

    const commit = (): void => { if (this.rig.hasMesh) void this.rig.template(this.read()); };
    this.kind.addEventListener('change', () => { this.syncNums(this.kind.value); commit(); });
    this.fingers.addEventListener('change', commit);
    for (const n of this.nums.values()) n.addEventListener('change', commit);
    this.face.addEventListener('click', () => { this.faceOn = !this.faceOn; this.paintFace(); commit(); });
    this.guess.addEventListener('click', () => { void this.rig.guess(false, this.read()); });
    this.build.addEventListener('click', () => { void this.rig.build(); });
    root.addEventListener('click', (e) => {
      const b = (e.target as HTMLElement).closest<HTMLButtonElement>('[data-step]');
      if (!b || b.disabled) return;
      if (b.dataset.step === 'Check') this.hooks.onCheck();
      else if (b.dataset.step === 'Markers') this.rig.setMode(this.rig.mode === 'markers' ? 'view' : 'markers');
      else if (b.dataset.step === 'Skeleton') this.rig.setMode(this.rig.mode === 'skeleton' ? 'view' : 'skeleton');
      else if (b.dataset.step === 'Bind') this.hooks.onBind();
    });

    this.write(DEFAULT_TEMPLATE);
    this.paintLabels();
    this.paint();
    onLanguage(() => { this.paintLabels(); this.paint(); });
    rig.onChange(() => this.paint());
  }

  private syncNums(kind: string): void {
    const human = kind === 'humanoid';
    setDisabled(this.fingers, !human);
    setDisabled(this.face, !human);
    const tail = this.nums.get('tail');
    if (tail && kind !== 'humanoid' && tail.value === '0' && (kind === 'quadruped' || kind === 'bird')) tail.value = kind === 'bird' ? '3' : '4';
  }

  read(): RigTemplate {
    const num = (id: string, fallback: number): number => {
      const v = Number(this.nums.get(id)?.value);
      return Number.isFinite(v) ? Math.round(v) : fallback;
    };
    const kind = this.kind.value || 'humanoid';
    return {
      kind,
      fingers: Number(this.fingers.value || '5'),
      spine: Math.min(64, Math.max(1, num('spine', 3))),
      neck: Math.min(4, Math.max(1, num('neck', 1))),
      tail: Math.min(32, Math.max(0, num('tail', 0))),
      face: kind === 'humanoid' && this.faceOn,
    };
  }

  private write(tpl: RigTemplate): void {
    setValue(this.kind, tpl.kind);
    setValue(this.fingers, String(tpl.fingers));
    for (const f of FIELDS) { const n = this.nums.get(f.id); if (n) setValue(n, String(tpl[f.id])); }
    this.faceOn = tpl.face;
    this.syncNums(tpl.kind);
    this.paintFace();
  }

  private paintFace(): void {
    setClass(this.face, 'is-on', this.faceOn);
    this.face.setAttribute('aria-pressed', this.faceOn ? 'true' : 'false');
  }

  private paintLabels(): void {
    for (const o of Array.from(this.kind.options)) if (o.textContent !== t(KIND_LABEL[o.value] ?? o.value)) o.textContent = t(KIND_LABEL[o.value] ?? o.value);
    for (const o of Array.from(this.fingers.options)) if (o.textContent !== (o.value === '0' ? t('None') : o.value)) o.textContent = o.value === '0' ? t('None') : o.value;
    const names: Record<string, string> = { kind: 'Template', fingers: 'Fingers', spine: 'Spine', neck: 'Neck', tail: 'Tail' };
    for (const id of Object.keys(names)) setText(this.host.querySelector(`[data-l="${id}"]`), t(names[id] ?? id));
    setText(q(this.face, 'span'), t('Face'));
    setText(q(this.guess, 'span:not(.icon)'), t('Guess markers'));
    setText(q(this.build, 'span:not(.icon)'), t('Build skeleton'));
    for (const [id, b] of this.steps) setText(q(b, '.frg-ws-step-l'), t(id));
  }

  paint(): void {
    const rig = this.rig;
    if (rig.state?.template && !this.host.contains(document.activeElement)) this.write(rig.state.template);
    const at = STAGE_INDEX[rig.stage];
    for (const [id, b] of this.steps) {
      const idx = STEP_STAGE[id as (typeof STEPS)[number]];
      setClass(b, 'is-current', idx === at);
      setClass(b, 'is-done', idx < at);
      setClass(b, 'is-mode', (id === 'Markers' && rig.mode === 'markers') || (id === 'Skeleton' && rig.mode === 'skeleton') || (id === 'Bind' && rig.mode === 'paint'));
      setDisabled(b, id === 'Bind' ? !rig.hasMesh || at < STAGE_INDEX.skeleton : id !== 'Check' && !rig.hasMesh);
      setTitle(b, id === 'Bind' && at < STAGE_INDEX.skeleton ? t('Build a skeleton first') : '');
    }
    const lock = !rig.hasMesh || rig.busy;
    setDisabled(this.guess, lock);
    setDisabled(this.build, lock || rig.stage === 'none');
    setDisabled(this.kind, lock);
    for (const n of this.nums.values()) setDisabled(n, lock);
    if (lock) { setDisabled(this.fingers, true); setDisabled(this.face, true); } else this.syncNums(this.kind.value);
  }
}
