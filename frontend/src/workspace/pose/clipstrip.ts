import type * as THREE from 'three';
import type { ShellDeps } from '../../shell/deps';
import { nativeDialogs } from '../../shell/file-dialog';
import { q, setClass, setDisabled, setHidden, setText, setTitle } from '../../ui/dom';
import { onLanguage, t, tn } from '../../ui/i18n';
import type { JointInfo } from '../types';
import type { Viewport } from '../viewport';
import { poseIcon } from './icons';
import { LibraryMenu, type LibraryClip } from './library';
import { Player } from './player';

const SPEEDS = [0.25, 0.5, 0.75, 1, 1.25, 1.5, 2];
const SCRUB = 1000;
const DEFAULT_FPS = 30;

interface ListedClip { index: number; name: string; source: string; fps: number; duration: number; tracks: number }
interface ImportResult { clips?: Array<{ name?: string }>; mapped?: number; unmapped?: string[] }

async function pickClipPath(): Promise<string | null> {
  const core = await import('@tauri-apps/api/core');
  const chosen = await core.invoke<string | null>('plugin:dialog|open', { options: { multiple: false, directory: false, filters: [{ name: 'Animation', extensions: ['fbx', 'bvh', 'amc', 'glb', 'gltf'] }] } });
  return typeof chosen === 'string' ? chosen : null;
}

const message = (err: unknown): string => (err instanceof Error ? err.message : String(err));

export class ClipStrip {
  readonly player = new Player();
  onSync: (() => void) | null = null;
  private readonly root: HTMLElement;
  private readonly play: HTMLButtonElement;
  private readonly stop: HTMLButtonElement;
  private readonly clip: HTMLSelectElement;
  private readonly scrub: HTMLInputElement;
  private readonly frame: HTMLElement;
  private readonly speed: HTMLSelectElement;
  private readonly loop: HTMLButtonElement;
  private readonly rom: HTMLButtonElement;
  private readonly imp: HTMLButtonElement;
  private readonly lib: HTMLButtonElement;
  private names = '';
  private joints = 0;
  private busy = false;
  private scrubbing = false;
  private snapshot = '';

  constructor(main: HTMLElement, private readonly viewport: Viewport, private readonly canvas: HTMLCanvasElement, private readonly deps: ShellDeps) {
    this.root = document.createElement('div');
    this.root.className = 'frg-ws-clips';
    this.root.setAttribute('role', 'group');
    this.root.innerHTML =
      `<button type="button" class="frg-ws-act is-icon" data-act="play"><span class="frg-ws-ic" data-i="play">${poseIcon('play')}</span><span class="frg-ws-ic" data-i="pause" hidden>${poseIcon('pause')}</span></button>` +
      `<button type="button" class="frg-ws-act is-icon" data-act="stop">${poseIcon('stop')}</button>` +
      '<select class="cv-input frg-ws-clip" aria-label="Clip"></select>' +
      `<input type="range" class="frg-ws-scrub" min="0" max="${SCRUB}" step="1" value="0" aria-label="Timeline">` +
      '<span class="frg-ws-frame"></span>' +
      '<select class="cv-input frg-ws-speed" aria-label="Speed"></select>' +
      `<button type="button" class="frg-ws-toggle is-icon" data-act="loop" aria-pressed="true">${poseIcon('loop')}</button>` +
      `<button type="button" class="frg-ws-act" data-act="rom">${poseIcon('rom')}<span></span></button>` +
      `<button type="button" class="frg-ws-act" data-act="import">${poseIcon('clips')}<span></span></button>` +
      `<button type="button" class="frg-ws-act" data-act="library" aria-haspopup="menu" aria-expanded="false">${poseIcon('library')}<span></span></button>`;
    main.appendChild(this.root);
    this.play = q(this.root, '[data-act="play"]');
    this.stop = q(this.root, '[data-act="stop"]');
    this.clip = q(this.root, '.frg-ws-clip');
    this.scrub = q(this.root, '.frg-ws-scrub');
    this.frame = q(this.root, '.frg-ws-frame');
    this.speed = q(this.root, '.frg-ws-speed');
    this.loop = q(this.root, '[data-act="loop"]');
    this.rom = q(this.root, '[data-act="rom"]');
    this.imp = q(this.root, '[data-act="import"]');
    this.lib = q(this.root, '[data-act="library"]');
    for (const s of SPEEDS) this.speed.add(new Option(`${s}x`, String(s)));
    this.speed.value = '1';
    this.clip.add(new Option('', '-1'));

    this.player.bind((pos) => this.viewport.setLive(pos), () => { this.paint(); this.onSync?.(); });
    this.viewport.onModel = (root, clips, joints) => this.attach(root, clips, joints);
    this.viewport.onFrame = () => this.player.tick();

    this.play.addEventListener('click', () => this.player.toggle());
    this.stop.addEventListener('click', () => { this.player.stop(); this.viewport.redraw(); });
    this.clip.addEventListener('change', () => { this.player.select(Number(this.clip.value), true); this.viewport.redraw(); });
    this.speed.addEventListener('change', () => this.player.setSpeed(Number(this.speed.value) || 1));
    this.loop.addEventListener('click', () => this.player.setLoop(!this.player.state.loop));
    this.scrub.addEventListener('pointerdown', () => { this.scrubbing = true; });
    this.scrub.addEventListener('pointerup', () => { this.scrubbing = false; });
    this.scrub.addEventListener('input', () => {
      this.player.pause();
      this.player.seek((Number(this.scrub.value) / SCRUB) * this.player.duration);
      this.viewport.redraw();
    });
    this.rom.addEventListener('click', () => { void this.addRom(); });
    this.imp.addEventListener('click', () => { void this.importClip(); });
    new LibraryMenu(this.lib, (c) => { void this.importLibrary(c); });

    canvas.tabIndex = 0;
    canvas.addEventListener('pointerdown', () => canvas.focus({ preventScroll: true }));
    canvas.addEventListener('keydown', (e) => this.onKey(e));

    this.paintLabels();
    this.paint();
    onLanguage(() => { this.paintLabels(); this.snapshot = ''; this.paint(); });
  }

  private onKey(e: KeyboardEvent): void {
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    if (e.code === 'Space') {
      if (!this.player.active) return;
      e.preventDefault();
      this.player.toggle();
      this.viewport.redraw();
    } else if ((e.key === 'ArrowLeft' || e.key === 'ArrowRight') && this.player.active && !this.player.state.playing) {
      e.preventDefault();
      const fps = this.fps();
      this.player.seek(this.player.state.time + (e.key === 'ArrowRight' ? 1 : -1) / fps);
      this.viewport.redraw();
    }
  }

  private fps(): number {
    return this.player.meta[this.player.index]?.fps || DEFAULT_FPS;
  }

  private attach(root: THREE.Object3D | null, clips: THREE.AnimationClip[], joints: JointInfo[]): void {
    this.joints = joints.length;
    this.player.meta = clips.map((c) => ({ fps: DEFAULT_FPS, frames: Math.round(c.duration * DEFAULT_FPS) }));
    this.player.attach(root, clips, joints);
    void this.loadMeta(clips.length);
  }

  private async loadMeta(count: number): Promise<void> {
    if (!count) return;
    try {
      const list = await this.deps.engine.call<{ clips?: ListedClip[] }>('anim.list');
      const rows = list.clips ?? [];
      if (rows.length !== this.player.clips.length) return;
      this.player.meta = rows.map((r) => {
        const fps = r.fps > 0 ? r.fps : DEFAULT_FPS;
        return { fps, frames: Math.round(r.duration * fps) };
      });
      this.snapshot = '';
      this.paint();
    } catch { return; }
  }

  private paintLabels(): void {
    setText(q(this.rom, 'span:not(.icon)'), t('Range of motion'));
    setText(q(this.imp, 'span:not(.icon)'), t('Import clip'));
    setText(q(this.lib, 'span:not(.icon)'), t('Library'));
    setTitle(this.stop, t('Stop'));
    setTitle(this.loop, t('Loop'));
    setTitle(this.scrub, t('Timeline'));
    setTitle(this.rom, t('Add a generated range of motion clip'));
    setTitle(this.imp, t('Import an FBX or BVH animation'));
    setTitle(this.lib, t('Bundled animation clips'));
    this.names = '';
  }

  private syncOptions(): void {
    const clips = this.player.clips;
    const key = `${clips.map((c) => c.name).join('\n')}|${t('Rest pose')}`;
    if (key === this.names) return;
    this.names = key;
    const want = clips.length + 1;
    while (this.clip.options.length > want) this.clip.remove(this.clip.options.length - 1);
    while (this.clip.options.length < want) this.clip.add(new Option('', ''));
    const first = this.clip.options[0];
    if (first) { first.value = '-1'; first.textContent = t('Rest pose'); }
    clips.forEach((c, i) => {
      const o = this.clip.options[i + 1];
      if (!o) return;
      o.value = String(i);
      o.textContent = c.name;
    });
  }

  private paint(): void {
    const p = this.player;
    const s = p.state;
    const index = p.index;
    const dur = p.duration;
    const fps = p.meta[index]?.fps || DEFAULT_FPS;
    const frame = Math.round(s.time * fps);
    const total = Math.round(dur * fps);
    const snap = `${index}|${s.playing}|${s.speed}|${s.loop}|${frame}|${total}|${this.busy}|${this.joints}|${p.clips.length}|${this.scrubbing}`;
    if (snap === this.snapshot) return;
    this.snapshot = snap;
    this.syncOptions();
    const has = p.active;
    if (this.clip.value !== String(index) && document.activeElement !== this.clip) this.clip.value = String(index);
    setDisabled(this.clip, this.busy || p.clips.length === 0);
    setDisabled(this.play, !has || this.busy);
    setDisabled(this.stop, !has);
    setDisabled(this.scrub, !has);
    setDisabled(this.speed, !has);
    setDisabled(this.rom, this.busy || this.joints === 0);
    setDisabled(this.imp, this.busy || this.joints === 0);
    setDisabled(this.lib, this.busy || this.joints === 0);
    setHidden(q(this.play, '[data-i="play"]'), s.playing);
    setHidden(q(this.play, '[data-i="pause"]'), !s.playing);
    setTitle(this.play, s.playing ? t('Pause') : t('Play'));
    setClass(this.loop, 'is-on', s.loop);
    this.loop.setAttribute('aria-pressed', s.loop ? 'true' : 'false');
    const sv = String(s.speed);
    if (this.speed.value !== sv) this.speed.value = sv;
    if (!this.scrubbing && dur > 0) {
      const v = String(Math.round((s.time / dur) * SCRUB));
      if (this.scrub.value !== v) this.scrub.value = v;
    } else if (dur <= 0 && this.scrub.value !== '0') this.scrub.value = '0';
    setText(this.frame, has ? `${frame} / ${total} · ${s.time.toFixed(2)}s` : '0 / 0 · 0.00s');
  }

  private async guard(label: string, run: () => Promise<void>): Promise<void> {
    if (this.busy) return;
    this.busy = true;
    this.paint();
    const end = this.deps.status.working(label);
    try { await run(); } catch (err) { this.deps.toast(message(err), 'error'); } finally {
      end();
      this.busy = false;
      this.paint();
    }
  }

  private async known(): Promise<Set<string>> {
    try {
      const list = await this.deps.engine.call<{ clips?: ListedClip[] }>('anim.list');
      return new Set((list.clips ?? []).map((c) => c.name));
    } catch { return new Set(); }
  }

  private async landed(before: Set<string>): Promise<string | null> {
    const list = await this.deps.engine.call<{ clips?: ListedClip[] }>('anim.list');
    const rows = list.clips ?? [];
    const fresh = rows.filter((r) => !before.has(r.name));
    const pick = fresh[fresh.length - 1] ?? rows[rows.length - 1];
    if (!pick) return null;
    this.player.request(pick.name);
    this.viewport.redraw();
    return pick.name;
  }

  private async addRom(): Promise<void> {
    await this.guard('Range of motion', async () => {
      const before = await this.known();
      await this.deps.engine.call('anim.rom', {});
      await this.landed(before);
    });
  }

  private async runImport(path: string): Promise<void> {
    await this.guard('Importing clip', async () => {
      const before = await this.known();
      const r = await this.deps.engine.call<ImportResult>('anim.import', { path });
      const added = await this.landed(before);
      const unmapped = r.unmapped?.length ?? 0;
      const text = `${t('Clip imported')}${added ? `: ${added}` : ''}`;
      this.deps.toast(unmapped ? `${text} · ${tn(unmapped, '{n} joint not mapped', '{n} joints not mapped')}` : text);
    });
  }

  private async importClip(): Promise<void> {
    if (!nativeDialogs()) {
      const input = document.createElement('input');
      input.type = 'file';
      input.accept = '.fbx,.bvh,.asf,.amc';
      input.multiple = true;
      input.addEventListener('change', () => {
        const files = Array.from(input.files ?? []).sort((a, b) => Number(!a.name.toLowerCase().endsWith('.asf')) - Number(!b.name.toLowerCase().endsWith('.asf')));
        if (files.length === 0) return;
        void this.guard('Importing clip', async () => {
          const before = await this.known();
          let r: ImportResult & { waiting_for?: string } = {};
          for (const file of files) r = await this.deps.engine.upload<ImportResult & { waiting_for?: string }>(file, 'clip');
          if (r.waiting_for) { this.deps.toast(t('Pick the .asf skeleton and the .amc motion together')); return; }
          const added = await this.landed(before);
          const unmapped = r.unmapped?.length ?? 0;
          const text = `${t('Clip imported')}${added ? `: ${added}` : ''}`;
          this.deps.toast(unmapped ? `${text} · ${tn(unmapped, '{n} joint not mapped', '{n} joints not mapped')}` : text);
        });
      }, { once: true });
      input.click();
      return;
    }
    let path: string | null = null;
    try { path = await pickClipPath(); } catch (err) { this.deps.toast(message(err), 'error'); return; }
    if (path) await this.runImport(path);
  }

  private async importLibrary(c: LibraryClip): Promise<void> {
    await this.runImport(c.path);
  }
}
