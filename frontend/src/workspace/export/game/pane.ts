import { q, setClass, setDisabled, setText, setValue } from '../../../ui/dom';
import { onLanguage, t } from '../../../ui/i18n';
import { applyLabels, opt, row } from '../../skin/labels';
import type { GameExportController } from './controller';
import { sizeText } from './types';
import './game.css';

const toggle = (id: string, label: string): string => `<button type="button" class="frg-ws-toggle frg-ws-onoff" data-act="${id}" aria-pressed="false" aria-label="${label}"></button>`;

const KEYS = ['Joints', 'Influences', 'Morph targets', 'Size'];

export class GameExportPane {
  private readonly clips: HTMLSelectElement;
  private readonly fps: HTMLInputElement;
  private readonly morphs: HTMLButtonElement;
  private readonly pose: HTMLButtonElement;
  private readonly textures: HTMLButtonElement;
  private readonly check: HTMLButtonElement;
  private readonly run: HTMLButtonElement;
  private readonly sum: HTMLElement;
  private readonly note: HTMLElement;
  private readonly status: HTMLElement;

  constructor(host: HTMLElement, private readonly ctl: GameExportController) {
    host.insertAdjacentHTML('beforeend',
      '<div class="frg-gx">' +
      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="Game export"></span></div>' +
      '<div class="frg-ws-block">' +
      row('Clips', `<select class="cv-input frg-ws-dsel" data-native data-sel="clips" aria-label="Clips">${opt('none', 'None')}${opt('all', 'All clips')}</select>`) +
      row('Frame rate', '<input type="number" class="cv-input frg-ws-num" data-in="fps" min="1" max="240" step="1" aria-label="Frame rate">') +
      row('Morph targets', toggle('morphs', 'Morph targets')) +
      row('Keep pose', toggle('pose', 'Keep pose')) +
      row('Textures', toggle('textures', 'Textures')) +
      '</div>' +
      '<div class="frg-gx-line"><button type="button" class="frg-ws-act" data-act="check"><span data-t="Check"></span></button><button type="button" class="frg-ws-act is-primary" data-act="run"><span data-t="Export"></span></button></div>' +
      `<div class="frg-gx-sum">${'<span class="frg-ws-k"></span><span class="frg-ws-v"></span>'.repeat(KEYS.length)}</div>` +
      '<div class="frg-ws-note frg-gx-note"></div>' +
      '<div class="frg-gx-status"></div>' +
      '</div>');
    this.clips = q(host, '[data-sel="clips"]');
    this.fps = q(host, '[data-in="fps"]');
    this.morphs = q(host, '[data-act="morphs"]');
    this.pose = q(host, '[data-act="pose"]');
    this.textures = q(host, '[data-act="textures"]');
    this.check = q(host, '[data-act="check"]');
    this.run = q(host, '[data-act="run"]');
    this.sum = q(host, '.frg-gx-sum');
    this.note = q(host, '.frg-gx-note');
    this.status = q(host, '.frg-gx-status');
    this.wire();
    ctl.onChange(() => this.paint());
    onLanguage(() => { applyLabels(host); this.paint(); });
    applyLabels(host);
    this.paint();
  }

  private wire(): void {
    const c = this.ctl;
    this.clips.addEventListener('change', () => c.set('clips', this.clips.value === 'all' ? 'all' : 'none'));
    this.fps.addEventListener('change', () => c.set('fps', Math.round(Math.min(240, Math.max(1, Number.isFinite(this.fps.valueAsNumber) ? this.fps.valueAsNumber : 30)))));
    this.morphs.addEventListener('click', () => c.set('morphs', !c.options.morphs));
    this.pose.addEventListener('click', () => c.set('keepPose', !c.options.keepPose));
    this.textures.addEventListener('click', () => c.set('textures', !c.options.textures));
    this.check.addEventListener('click', () => { void c.check(); });
    this.run.addEventListener('click', () => { void c.run(); });
  }

  private paint(): void {
    const c = this.ctl;
    const o = c.options;
    const off = !c.ready || c.busy !== '';
    setValue(this.clips, o.clips);
    setValue(this.fps, String(o.fps));
    for (const [b, on] of [[this.morphs, o.morphs], [this.pose, o.keepPose], [this.textures, o.textures]] as Array<[HTMLButtonElement, boolean]>) {
      setClass(b, 'is-on', on);
      setText(b, t(on ? 'On' : 'Off'));
      b.setAttribute('aria-pressed', on ? 'true' : 'false');
      setDisabled(b, off);
    }
    setDisabled(this.clips, off || c.clipCount === 0);
    setDisabled(this.fps, off || o.clips === 'none');
    setDisabled(this.check, off);
    setDisabled(this.run, off);
    const r = c.report;
    const values = r
      ? [`${r.jointsGame} / ${r.jointsSource}`, `${r.influencesBefore} ${t('to')} ${r.influencesAfter}`, r.morphTargets > 0 ? `${r.morphTargets} · ${Math.round(r.morphStored * 100)} %` : '-', sizeText(r.bytes)]
      : ['-', '-', '-', '-'];
    const cells = Array.from(this.sum.children) as HTMLElement[];
    KEYS.forEach((k, i) => { setText(cells[i * 2] ?? null, t(k)); setText(cells[i * 2 + 1] ?? null, values[i]); });
    setText(this.note, r ? r.warnings.join('\n') : '');
    setText(this.status, c.status);
    setClass(this.status, 'is-error', c.failed);
  }
}
