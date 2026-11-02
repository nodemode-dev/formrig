import type { Player } from '../pose/player';
import { fetchAudio } from './api';
import { trackFor, type Track } from './types';

const SEEK = 0.25;
const HOLD = 0.01;
const TRIM = 0.12;
const GAIN = 2;
const MAX_LEAD = 0.12;
const SETTLE_MS = 350;
const KEY = 'formrig.lipsync.audio';

interface Saved { muted: boolean; volume: number }

function load(): Saved {
  try {
    const raw = JSON.parse(localStorage.getItem(KEY) ?? '{}') as Partial<Saved>;
    return { muted: raw.muted === true, volume: typeof raw.volume === 'number' ? Math.min(1, Math.max(0, raw.volume)) : 1 };
  } catch { return { muted: false, volume: 1 }; }
}

export class AudioSync {
  readonly el: HTMLAudioElement;
  private tracks: Track[] = [];
  private path = '';
  private ready = false;
  private startedAt = 0;
  private starting = false;
  private lead = 0.05;
  private wanted = '';
  private readonly urls = new Map<string, Promise<string | null>>();
  private readonly listeners = new Set<() => void>();
  private saved = load();

  constructor(private readonly player: Player, host: HTMLElement) {
    this.el = document.createElement('audio');
    this.el.preload = 'auto';
    this.el.hidden = true;
    this.el.className = 'frg-lip-audio';
    this.el.muted = this.saved.muted;
    this.el.volume = this.saved.volume;
    host.appendChild(this.el);
    this.el.addEventListener('loadedmetadata', () => { this.ready = true; this.update(); this.emit(); });
    this.el.addEventListener('error', () => { this.ready = false; this.emit(); });
    this.el.addEventListener('ended', () => this.update());
    this.el.addEventListener('playing', () => {
      if (!this.starting) return;
      this.starting = false;
      this.lead = this.lead * 0.5 + Math.min(MAX_LEAD, (performance.now() - this.startedAt) / 1000) * 0.5;
    });
    document.addEventListener('visibilitychange', () => { if (document.hidden) this.el.pause(); else this.update(); });
  }

  get muted(): boolean { return this.saved.muted; }

  get volume(): number { return this.saved.volume; }

  get loaded(): boolean { return this.ready; }

  onChange(cb: () => void): void { this.listeners.add(cb); }

  private emit(): void { for (const cb of this.listeners) cb(); }

  private persist(): void {
    try { localStorage.setItem(KEY, JSON.stringify(this.saved)); } catch { return; }
  }

  setMuted(on: boolean): void {
    this.saved = { ...this.saved, muted: on };
    this.el.muted = on;
    this.persist();
    this.emit();
  }

  setVolume(v: number): void {
    this.saved = { ...this.saved, volume: Math.min(1, Math.max(0, v)) };
    this.el.volume = this.saved.volume;
    this.persist();
    this.emit();
  }

  setTracks(tracks: Track[]): void {
    this.tracks = tracks;
    this.update();
  }

  remember(path: string, blob: Blob): void {
    this.urls.set(path, Promise.resolve(URL.createObjectURL(blob)));
  }

  private resolve(path: string): Promise<string | null> {
    let hit = this.urls.get(path);
    if (!hit) {
      hit = fetchAudio(path).then((b) => URL.createObjectURL(b), () => null);
      this.urls.set(path, hit);
      void hit.then((u) => { if (u === null && this.urls.get(path) === hit) this.urls.delete(path); });
    }
    return hit;
  }

  private open(path: string): void {
    if (path === this.wanted) return;
    this.wanted = path;
    this.ready = false;
    this.el.pause();
    void this.resolve(path).then((url) => {
      if (this.wanted !== path || !url) return;
      this.path = path;
      this.el.src = url;
      this.el.load();
    });
  }

  active(): Track | null {
    return this.player.active ? trackFor(this.tracks, this.player.index) : null;
  }

  update(): void {
    const track = this.active();
    const a = this.el;
    if (!track || !track.audio) {
      if (!a.paused) a.pause();
      return;
    }
    this.open(track.audio);
    if (!this.ready || this.path !== track.audio) return;
    const s = this.player.state;
    const want = s.time - track.offset;
    const len = Number.isFinite(a.duration) ? a.duration : Infinity;
    const run = s.playing && want >= 0 && want < len && !document.hidden;
    if (run) {
      if (a.paused) {
        a.playbackRate = s.speed;
        a.currentTime = Math.min(want + this.lead * s.speed, Number.isFinite(len) ? len : want + this.lead);
        this.startedAt = performance.now();
        this.starting = true;
        void a.play().catch(() => undefined);
      } else if (performance.now() - this.startedAt <= SETTLE_MS) {
        a.playbackRate = s.speed;
      } else {
        const err = a.currentTime - want;
        if (Math.abs(err) > SEEK) {
          a.playbackRate = s.speed;
          a.currentTime = want;
          this.startedAt = performance.now();
        } else {
          const rate = Math.abs(err) < HOLD ? s.speed : s.speed * (1 - Math.min(TRIM, Math.max(-TRIM, err * GAIN)));
          if (a.playbackRate !== rate) a.playbackRate = rate;
        }
      }
      return;
    }
    if (a.playbackRate !== s.speed) a.playbackRate = s.speed;
    this.starting = false;
    if (!a.paused) a.pause();
    const rest = Math.min(Math.max(0, want), Number.isFinite(len) ? len : 0);
    if (Math.abs(a.currentTime - rest) > 0.01) a.currentTime = rest;
  }
}
