import { el, patchList, q, setClass, setDisabled, setStyleVar, setText, setTitle } from '../../ui/dom';
import { onLanguage, t } from '../../ui/i18n';
import type { Player } from '../pose/player';
import type { AudioSync } from './audio-sync';
import { lipIcon } from './icons';
import { trackFor, type Cue, type Track } from './types';

const INSET = 8;

interface Seg { i: number; cue: Cue }

export class CueLane {
  private readonly root: HTMLElement;
  private readonly mute: HTMLButtonElement;
  private readonly track: HTMLElement;
  private readonly cues: HTMLElement;
  private readonly head: HTMLElement;
  private readonly note: HTMLElement;
  private readonly src: HTMLElement;
  private tracks: Track[] = [];
  private key = '';
  private width = 0;
  private x = -1;

  constructor(strip: HTMLElement, private readonly player: Player, private readonly audio: AudioSync) {
    this.root = el(
      '<div class="frg-lip-lane" role="group">' +
      `<button type="button" class="frg-ws-toggle is-icon frg-lip-mute" aria-pressed="false">${lipIcon('volume')}${lipIcon('mute')}</button>` +
      '<div class="frg-lip-track"><div class="frg-lip-cues"></div><div class="frg-lip-head"></div><span class="frg-lip-note"></span></div>' +
      '<span class="frg-lip-src"></span></div>');
    strip.after(this.root);
    this.mute = q(this.root, '.frg-lip-mute');
    this.track = q(this.root, '.frg-lip-track');
    this.cues = q(this.root, '.frg-lip-cues');
    this.head = q(this.root, '.frg-lip-head');
    this.note = q(this.root, '.frg-lip-note');
    this.src = q(this.root, '.frg-lip-src');
    this.mute.addEventListener('click', () => this.audio.setMuted(!this.audio.muted));
    this.audio.onChange(() => this.paintMute());
    const scrub = strip.querySelector<HTMLElement>('.frg-ws-scrub');
    const place = (): void => {
      const a = strip.getBoundingClientRect();
      const s = scrub ? scrub.getBoundingClientRect() : a;
      setStyleVar(this.root, '--lip-l', `${Math.round(s.left - a.left + INSET)}px`);
      setStyleVar(this.root, '--lip-r', `${Math.round(a.right - s.right + INSET)}px`);
      this.width = Math.max(0, s.width - INSET * 2);
      this.x = -1;
      this.tick();
    };
    new ResizeObserver(place).observe(strip);
    place();
    this.paintLabels();
    onLanguage(() => this.paintLabels());
  }

  private paintLabels(): void {
    this.key = '';
    this.paintMute();
    this.refresh();
  }

  private paintMute(): void {
    const on = this.audio.muted;
    setClass(this.mute, 'is-on', on);
    this.mute.setAttribute('aria-pressed', on ? 'true' : 'false');
    setTitle(this.mute, on ? t('Unmute audio') : t('Mute audio'));
    setDisabled(this.mute, false);
  }

  setTracks(tracks: Track[]): void {
    this.tracks = tracks;
    this.refresh();
  }

  private current(): Track | null {
    return this.player.active ? trackFor(this.tracks, this.player.index) : null;
  }

  refresh(): void {
    const track = this.current();
    const dur = this.player.duration;
    const key = track ? `${this.player.index}|${track.offset}|${track.source}|${track.cues.length}|${dur.toFixed(3)}|${track.audio}` : `none|${this.player.active}`;
    if (key === this.key) { this.tick(); return; }
    this.key = key;
    const segs: Seg[] = track && dur > 0 ? track.cues.map((cue, i) => ({ i, cue })) : [];
    patchList(this.cues, segs, {
      key: (s) => String(s.i),
      create: () => el('<span class="frg-lip-cue"></span>'),
      update: (node, s) => {
        const start = Math.min(1, Math.max(0, s.cue.start / dur));
        const end = Math.min(1, Math.max(start, s.cue.end / dur));
        setStyleVar(node, '--s', start.toFixed(5));
        setStyleVar(node, '--w', (end - start).toFixed(5));
        if (node.dataset.v !== s.cue.value) { node.dataset.v = s.cue.value; setText(node, s.cue.value); }
      },
    });
    setText(this.note, track ? '' : this.player.active ? t('No lip sync on this clip') : t('Select a clip'));
    setText(this.src, track ? sourceLabel(track.source) : '');
    this.tick();
  }

  tick(): void {
    const dur = this.player.duration;
    const frac = dur > 0 ? Math.min(1, Math.max(0, this.player.state.time / dur)) : 0;
    const x = Math.round(frac * this.width * 2) / 2;
    if (x === this.x) return;
    this.x = x;
    this.head.style.transform = `translateX(${x}px)`;
  }
}

export function sourceLabel(source: string): string {
  return source === 'rhubarb' ? 'Rhubarb' : source === 'audio2face' ? 'Audio2Face-3D' : source === 'basic' ? t('Basic') : source;
}
