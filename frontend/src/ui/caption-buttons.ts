import { q, setHidden, setTitle } from './dom';
import { icon } from './icons';

export const wantsCustomTitleBar = (): boolean => document.documentElement.classList.contains('has-own-titlebar');

export const wantsOverlayTitleBar = (): boolean => document.documentElement.classList.contains('has-overlay-titlebar');

type Win = ReturnType<typeof import('@tauri-apps/api/window').getCurrentWindow>;
type Edge = 'North' | 'South' | 'East' | 'West' | 'NorthEast' | 'NorthWest' | 'SouthEast' | 'SouthWest';
const EDGES: Edge[] = ['North', 'South', 'East', 'West', 'NorthEast', 'NorthWest', 'SouthEast', 'SouthWest'];

export class CaptionButtons {
  private readonly box = document.createElement('div');
  private win: Promise<Win> | null = null;
  private readonly on = wantsCustomTitleBar();
  private maximized = false;

  constructor(private readonly header: HTMLElement) {
    this.box.className = 'cv-caption';
    this.box.hidden = !this.on;
    this.box.innerHTML =
      `<button class="cv-caption-btn" type="button" data-cap="min" title="Minimize" aria-label="Minimize">${icon('capMin', 16)}</button>` +
      `<button class="cv-caption-btn" type="button" data-cap="max" title="Maximize" aria-label="Maximize"><span class="cv-cap-ic" data-ic="max">${icon('capMax', 16)}</span><span class="cv-cap-ic" data-ic="restore" hidden>${icon('capRestore', 16)}</span></button>` +
      `<button class="cv-caption-btn is-close" type="button" data-cap="close" title="Close" aria-label="Close">${icon('close', 16)}</button>`;
    header.append(this.box);
    if (wantsOverlayTitleBar()) {
      for (const n of [header, ...header.querySelectorAll('.cv-tb-doc, .cv-tb-app, .cv-zoom, .cv-title-tools')]) n.setAttribute('data-tauri-drag-region', '');
    }
    if (!this.on) return;
    const edges = document.createElement('div');
    edges.className = 'cv-edges';
    edges.setAttribute('aria-hidden', 'true');
    edges.innerHTML = EDGES.map((e) => `<div class="cv-edge" data-edge="${e}"></div>`).join('');
    document.body.append(edges);
    edges.addEventListener('pointerdown', (e) => {
      const edge = e.target instanceof HTMLElement ? (e.target.dataset.edge as Edge | undefined) : undefined;
      if (edge && e.button === 0 && !this.maximized) { e.preventDefault(); void this.use((w) => w.startResizeDragging(edge)); }
    });
    this.box.addEventListener('click', (e) => {
      const b = e.target instanceof Element ? e.target.closest<HTMLElement>('[data-cap]') : null;
      if (b) void this.act(b.dataset.cap ?? '');
    });
    header.addEventListener('pointerdown', (e) => { if (e.button === 0 && this.empty(e) && e.detail === 1) void this.use((w) => w.startDragging()); });
    header.addEventListener('dblclick', (e) => { if (this.empty(e)) void this.act('max'); });
    window.addEventListener('resize', () => { void this.look(); });
    void this.look();
  }

  get active(): boolean { return this.on; }

  private empty(e: Event): boolean {
    const t = e.target;
    return t === this.header || (t instanceof HTMLElement && (t.classList.contains('cv-menubar') || t.classList.contains('cv-zoom') || t.classList.contains('cv-tb-doc') || t.classList.contains('cv-tb-app')));
  }

  private async use<T>(run: (w: Win) => Promise<T>): Promise<T | undefined> {
    try {
      this.win ??= import('@tauri-apps/api/window').then((m) => m.getCurrentWindow());
      return await run(await this.win);
    } catch { return undefined; }
  }

  private async act(what: string): Promise<void> {
    if (what === 'min') await this.use((w) => w.minimize());
    else if (what === 'max') { await this.use((w) => w.toggleMaximize()); await this.look(); }
    else if (what === 'close') await this.use((w) => w.close());
  }

  private async look(): Promise<void> {
    const now = !!(await this.use((w) => w.isMaximized()));
    if (now === this.maximized && this.box.dataset.shown) return;
    this.maximized = now;
    this.box.dataset.shown = '1';
    document.documentElement.classList.toggle('is-maximized', now);
    const b = q<HTMLElement>(this.box, '[data-cap="max"]');
    setHidden(q<HTMLElement>(b, '[data-ic="max"]'), now);
    setHidden(q<HTMLElement>(b, '[data-ic="restore"]'), !now);
    setTitle(b, now ? 'Restore' : 'Maximize');
    b.setAttribute('aria-label', now ? 'Restore' : 'Maximize');
  }
}
