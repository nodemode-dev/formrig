import { q, setClass, setDisabled, setText, setValue } from '../../../ui/dom';
import { onLanguage, t } from '../../../ui/i18n';
import { applyLabels, opt, row } from '../../skin/labels';
import type { FaceRigController } from './controller';
import { POSES, POSE_LABEL } from './types';
import './rig.css';

const number = (id: string, label: string, min: number, max: number, step: number): string =>
  row(label, `<input type="number" class="cv-input frg-ws-num" data-in="${id}" min="${min}" max="${max}" step="${step}" aria-label="${label}">`);

const toggle = (id: string, label: string): string => `<button type="button" class="frg-ws-toggle frg-ws-onoff" data-act="${id}" aria-pressed="false" aria-label="${label}"></button>`;

export class FaceRigPane {
  private readonly count: HTMLElement;
  private readonly note: HTMLElement;
  private readonly eyeNote: HTMLElement;
  private readonly status: HTMLElement;
  private readonly pose: HTMLSelectElement;
  private readonly amount: HTMLInputElement;
  private readonly mirror: HTMLButtonElement;
  private readonly replace: HTMLButtonElement;
  private readonly apply: HTMLButtonElement;
  private readonly reset: HTMLButtonElement;
  private readonly seed: HTMLInputElement;
  private readonly seconds: HTMLInputElement;
  private readonly blink: HTMLInputElement;
  private readonly away: HTMLInputElement;
  private readonly name: HTMLInputElement;
  private readonly gen: HTMLButtonElement;

  constructor(host: HTMLElement, private readonly ctl: FaceRigController) {
    host.insertAdjacentHTML('beforeend',
      '<div class="frg-fr">' +
      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="Face controls"></span><span class="frg-ws-item-meta" data-n></span></div>' +
      '<div class="frg-ws-block">' +
      row('Pose', `<select class="cv-input frg-ws-dsel" data-native data-sel="pose" aria-label="Pose">${POSES.map((p) => opt(p, POSE_LABEL[p] ?? p)).join('')}</select>`) +
      number('amount', 'Amount', 0, 4, 0.1) +
      row('Mirror', toggle('mirror', 'Mirror')) +
      row('Replace existing', toggle('replace', 'Replace')) +
      '</div>' +
      '<div class="frg-fr-line"><button type="button" class="frg-ws-act is-primary" data-act="apply"><span data-t="Apply"></span></button><button type="button" class="frg-ws-act" data-act="reset"><span data-t="Reset"></span></button></div>' +
      '<div class="frg-ws-note frg-fr-note" data-note="rig"></div>' +
      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="Eye motion"></span></div>' +
      '<div class="frg-ws-block">' +
      number('seed', 'Seed', 0, 999999, 1) +
      number('seconds', 'Length (s)', 1, 600, 1) +
      number('blink', 'Blink every (s)', 1, 30, 0.1) +
      number('away', 'Look away chance', 0, 1, 0.05) +
      row('Name', '<input type="text" class="cv-input frg-ws-text" data-in="name" spellcheck="false" autocomplete="off" aria-label="Name">') +
      '</div>' +
      '<button type="button" class="frg-ws-act is-primary frg-ws-wide" data-act="gen"><span data-t="Generate"></span></button>' +
      '<div class="frg-ws-note frg-fr-note" data-note="eyes"></div>' +
      '<div class="frg-fr-status"></div>' +
      '</div>');
    this.count = q(host, '[data-n]');
    this.note = q(host, '[data-note="rig"]');
    this.eyeNote = q(host, '[data-note="eyes"]');
    this.status = q(host, '.frg-fr-status');
    this.pose = q(host, '[data-sel="pose"]');
    this.amount = q(host, '[data-in="amount"]');
    this.mirror = q(host, '[data-act="mirror"]');
    this.replace = q(host, '[data-act="replace"]');
    this.apply = q(host, '[data-act="apply"]');
    this.reset = q(host, '[data-act="reset"]');
    this.seed = q(host, '[data-in="seed"]');
    this.seconds = q(host, '[data-in="seconds"]');
    this.blink = q(host, '[data-in="blink"]');
    this.away = q(host, '[data-in="away"]');
    this.name = q(host, '[data-in="name"]');
    this.gen = q(host, '[data-act="gen"]');
    this.wire();
    ctl.onChange(() => this.paint());
    onLanguage(() => { applyLabels(host); this.paint(); });
    applyLabels(host);
    this.paint();
  }

  private wire(): void {
    const c = this.ctl;
    const read = (n: HTMLInputElement, d: number): number => (Number.isFinite(n.valueAsNumber) ? n.valueAsNumber : d);
    this.pose.addEventListener('change', () => c.setRig('pose', this.pose.value));
    this.amount.addEventListener('change', () => c.setRig('amount', Math.min(4, Math.max(0, read(this.amount, 1)))));
    this.mirror.addEventListener('click', () => c.setRig('mirror', !c.rigOptions.mirror));
    this.replace.addEventListener('click', () => c.setRig('replace', !c.rigOptions.replace));
    this.apply.addEventListener('click', () => { void c.apply(); });
    this.reset.addEventListener('click', () => { void c.reset(); });
    this.seed.addEventListener('change', () => c.setEyes('seed', Math.round(Math.min(999999, Math.max(0, read(this.seed, 1))))));
    this.seconds.addEventListener('change', () => c.setEyes('seconds', Math.min(600, Math.max(1, read(this.seconds, 10)))));
    this.blink.addEventListener('change', () => c.setEyes('blinkGap', Math.min(30, Math.max(1, read(this.blink, 4.2)))));
    this.away.addEventListener('change', () => c.setEyes('lookAway', Math.min(1, Math.max(0, read(this.away, 0.25)))));
    this.name.addEventListener('input', () => c.setEyes('name', this.name.value));
    this.gen.addEventListener('click', () => { void c.generate(); });
  }

  private paint(): void {
    const c = this.ctl;
    const busy = c.busy !== '';
    const rigReady = c.ready && c.has('face.rig.set');
    const eyeReady = c.eyesReady && c.has('face.eyes.motion');
    setText(this.count, c.state && c.state.ready ? `${c.state.present} / ${c.state.total}` : '');
    setText(this.note, c.hasMesh && !rigReady ? t('No face controls on this character') : '');
    setText(this.eyeNote, c.hasMesh && !eyeReady ? t('No eyes or lids to drive') : '');
    const o = c.rigOptions;
    setValue(this.pose, o.pose);
    setValue(this.amount, String(o.amount));
    for (const [b, on] of [[this.mirror, o.mirror], [this.replace, o.replace]] as Array<[HTMLButtonElement, boolean]>) {
      setClass(b, 'is-on', on);
      setText(b, t(on ? 'On' : 'Off'));
      b.setAttribute('aria-pressed', on ? 'true' : 'false');
      setDisabled(b, busy || !rigReady);
    }
    setDisabled(this.pose, busy || !rigReady);
    setDisabled(this.amount, busy || !rigReady);
    setDisabled(this.apply, busy || !rigReady);
    setDisabled(this.reset, busy || !rigReady);
    const e = c.eyeOptions;
    setValue(this.seed, String(e.seed));
    setValue(this.seconds, String(e.seconds));
    setValue(this.blink, String(e.blinkGap));
    setValue(this.away, String(e.lookAway));
    setValue(this.name, e.name);
    for (const n of [this.seed, this.seconds, this.blink, this.away, this.name]) setDisabled(n, busy || !eyeReady);
    setDisabled(this.gen, busy || !eyeReady);
    setText(this.status, c.status);
    setClass(this.status, 'is-error', c.failed);
  }
}
