import { patchList, q, setClass, setDisabled, setHidden, setText, setTitle, setValue, el } from '../../ui/dom';
import { onLanguage, t } from '../../ui/i18n';
import { applyLabels, row } from '../skin/labels';
import type { LipsyncController } from './controller';
import { lipIcon } from './icons';
import { sourceLabel } from './lane';
import { METHODS, METHOD_LABEL, seconds, type Method, type Track } from './types';

const NUMS = [
  { id: 'fps', label: 'Frame rate', min: 5, max: 120, step: 1 },
  { id: 'smoothing', label: 'Smoothing', min: 0, max: 0.5, step: 0.01 },
] as const;

export class LipsyncPane {
  private readonly root: HTMLElement;
  private readonly pick: HTMLButtonElement;
  private readonly name: HTMLElement;
  private readonly dur: HTMLElement;
  private readonly text: HTMLTextAreaElement;
  private readonly methods = new Map<Method, HTMLButtonElement>();
  private readonly info: HTMLElement;
  private readonly install: HTMLButtonElement;
  private readonly remove: HTMLButtonElement;
  private readonly nums = new Map<string, HTMLInputElement>();
  private readonly gen: HTMLButtonElement;
  private readonly prog: HTMLElement;
  private readonly status: HTMLElement;
  private readonly list: HTMLElement;
  private readonly listNote: HTMLElement;
  private readonly count: HTMLElement;
  private lastIndex = -2;

  constructor(host: HTMLElement, private readonly ctl: LipsyncController) {
    this.root = el(
      '<div class="frg-lip">' +
      '<div class="frg-ws-head frg-lip-title"><span class="frg-ws-head-l" data-t="Lip sync"></span></div>' +
      '<div class="frg-ws-block frg-lip-file"><div class="frg-lip-filerow">' +
      `<button type="button" class="frg-ws-act" data-act="audio">${lipIcon('audio')}<span data-t="Import audio"></span></button>` +
      '<span class="frg-ws-item-meta frg-lip-dur"></span></div><div class="frg-lip-name"></div></div>' +
      '<textarea class="cv-input frg-lip-text" rows="3" spellcheck="false"></textarea>' +
      `<div class="frg-ws-seg frg-lip-methods">${METHODS.map((m) => `<button type="button" class="frg-ws-segbtn" data-method="${m}"></button>`).join('')}</div>` +
      '<div class="frg-lip-info"><div class="frg-lip-info-text"></div><div class="frg-lip-info-acts">' +
      '<button type="button" class="frg-ws-mini" data-act="install"></button>' +
      '<button type="button" class="frg-ws-mini" data-act="remove" data-t="Remove"></button></div></div>' +
      `<div class="frg-ws-block frg-lip-set">${NUMS.map((n) => row(n.label, `<input type="number" class="cv-input frg-ws-num" data-num="${n.id}" min="${n.min}" max="${n.max}" step="${n.step}">`)).join('')}</div>` +
      `<button type="button" class="frg-ws-act is-primary frg-lip-gen" data-act="generate">${lipIcon('mouth')}<span data-t="Generate lip sync"></span></button>` +
      '<div class="frg-ws-prog"></div>' +
      '<div class="frg-lip-status"></div>' +
      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="Lip sync clips"></span><span class="frg-ws-item-meta" data-count></span></div>' +
      '<div class="frg-lip-listwrap"><div class="frg-ws-list frg-lip-tracks"></div><div class="frg-ws-note frg-lip-listnote"></div></div>' +
      '</div>');
    host.appendChild(this.root);
    this.pick = q(this.root, '[data-act="audio"]');
    this.name = q(this.root, '.frg-lip-name');
    this.dur = q(this.root, '.frg-lip-dur');
    this.text = q(this.root, '.frg-lip-text');
    this.root.querySelectorAll<HTMLButtonElement>('[data-method]').forEach((b) => this.methods.set(b.dataset.method as Method, b));
    this.info = q(this.root, '.frg-lip-info-text');
    this.install = q(this.root, '[data-act="install"]');
    this.remove = q(this.root, '[data-act="remove"]');
    this.root.querySelectorAll<HTMLInputElement>('[data-num]').forEach((n) => this.nums.set(n.dataset.num ?? '', n));
    this.gen = q(this.root, '[data-act="generate"]');
    this.prog = q(this.root, '.frg-ws-prog');
    this.status = q(this.root, '.frg-lip-status');
    this.list = q(this.root, '.frg-lip-tracks');
    this.listNote = q(this.root, '.frg-lip-listnote');
    this.count = q(this.root, '[data-count]');

    this.pick.addEventListener('click', () => ctl.chooseAudio());
    this.text.addEventListener('input', () => ctl.setText(this.text.value));
    for (const [m, b] of this.methods) b.addEventListener('click', () => ctl.setMethod(m));
    this.install.addEventListener('click', () => { void ctl.install(); });
    this.remove.addEventListener('click', () => { void ctl.remove(); });
    for (const [id, n] of this.nums) n.addEventListener('change', () => ctl.setNumber(id as 'fps' | 'smoothing', n.valueAsNumber));
    this.gen.addEventListener('click', () => { void ctl.generate(); });
    this.list.addEventListener('click', (e) => {
      const node = (e.target as HTMLElement).closest<HTMLElement>('.frg-ws-item');
      if (node?.dataset.key !== undefined) ctl.playTrack(Number(node.dataset.key));
    });

    ctl.onChange(() => this.paint());
    onLanguage(() => { this.paintLabels(); this.paint(); });
    this.paintLabels();
    this.paint();
  }

  private paintLabels(): void {
    applyLabels(this.root);
    for (const [m, b] of this.methods) setText(b, t(METHOD_LABEL[m]));
    this.text.placeholder = t('Dialogue text (Rhubarb only, optional)');
    this.text.setAttribute('aria-label', t('Dialogue text'));
  }

  private hint(): string {
    const c = this.ctl;
    if (!c.hasDoc) return t('Import a character first');
    if (!c.has('lipsync.apply')) return t('Lip sync commands are not available');
    if (!c.faceReady) return t('Generate the face shapes first');
    if (!c.audio) return t('Import an audio file first');
    if (c.method === 'audio2face') return t('Audio2Face-3D is not available');
    if (c.method === 'rhubarb' && !c.addon?.installed) return t('Download the Rhubarb add-on first');
    return '';
  }

  private infoText(): string {
    const c = this.ctl;
    const a = c.addon;
    if (c.method === 'basic') return t('Always available. The mouth opens and closes with the loudness and tone of the audio.');
    if (c.method === 'rhubarb') {
      if (!a) return t('The Rhubarb add-on is not available in this build');
      const spdx = Array.from(new Set(a.parts.map((p) => p.spdx).filter(Boolean)));
      const base = `${a.name} · ${spdx.length > 1 ? spdx.join(' + ') : a.licenseName}`;
      return a.installed ? `${base} · ${a.ready === false ? t('Installed, not ready') : a.ready === true ? t('Installed and ready') : t('Installed')}${a.ready === false && a.note ? ` · ${a.note}` : ''}` : `${base} · ${a.sizeMb} MB · ${t('Not installed')}`;
    }
    return a?.note ? a.note : t('Not available on this platform');
  }

  paintSelection(): void {
    const index = this.ctl.strip.player.active ? this.ctl.strip.player.index : -1;
    if (index === this.lastIndex) return;
    this.lastIndex = index;
    for (const node of Array.from(this.list.children) as HTMLElement[]) setClass(node, 'is-selected', node.dataset.key === String(index));
  }

  private paint(): void {
    const c = this.ctl;
    const busy = c.busy !== '';
    setText(this.name, c.audio ? c.audio.name : t('No audio selected'));
    setClass(this.name, 'is-empty', !c.audio);
    setText(this.dur, c.audio && c.audio.duration !== null ? seconds(c.audio.duration) : '');
    setDisabled(this.pick, busy);
    if (this.text.value !== c.text && document.activeElement !== this.text) this.text.value = c.text;
    const lockText = c.method !== 'rhubarb' || busy;
    if (this.text.disabled !== lockText) this.text.disabled = lockText;
    for (const [m, b] of this.methods) {
      const on = m === c.method;
      setClass(b, 'is-on', on);
      b.setAttribute('aria-pressed', on ? 'true' : 'false');
      setDisabled(b, busy);
    }
    setText(this.info, this.infoText());
    const a = c.addon;
    setClass(this.install, 'is-hidden', !(a && !a.installed));
    setText(this.install, a && !a.available ? t('Licence page') : t('Download'));
    setClass(this.remove, 'is-hidden', !(a && a.installed));
    setDisabled(this.install, busy);
    setDisabled(this.remove, busy);
    for (const n of NUMS) setValue(this.nums.get(n.id) as HTMLInputElement, String(c[n.id]));
    for (const n of this.nums.values()) setDisabled(n, busy);
    const reason = this.hint();
    setDisabled(this.gen, !c.ready);
    setTitle(this.gen, reason);
    setClass(this.prog, 'is-run', busy);
    const line = c.status || reason;
    setText(this.status, c.busy === 'install' && c.fraction > 0 ? `${line} · ${Math.round(c.fraction * 100)}%` : line);
    setClass(this.status, 'is-error', c.failed);
    this.paintTracks(c.tracks);
    this.lastIndex = -2;
    this.paintSelection();
  }

  private paintTracks(tracks: Track[]): void {
    const c = this.ctl;
    patchList(this.list, tracks, {
      key: (tr) => String(tr.clip),
      create: () => el('<div class="frg-ws-item frg-lip-track-row"><span class="frg-ws-item-main"></span><span class="frg-ws-item-meta"></span></div>'),
      update: (node, tr) => {
        setText(q(node, '.frg-ws-item-main'), c.clipName(tr.clip));
        setText(q(node, '.frg-ws-item-meta'), `${sourceLabel(tr.source)} · ${tr.cues.length}`);
      },
    });
    setText(this.count, tracks.length ? String(tracks.length) : '');
    setHidden(this.listNote, tracks.length > 0);
    setText(this.listNote, t('No lip sync clips yet'));
  }
}
