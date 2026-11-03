import './layers.css';
import { el, patchList, q, setClass, setDisabled, setText, setTitle, setValue } from '../../ui/dom';
import { promptName } from '../../ui/dialogs';
import { icon } from '../../ui/icons';
import { onLanguage, t, tn } from '../../ui/i18n';
import type { SkinController } from './controller';
import { applyLabels } from './labels';
import { BASE_LAYER, CHANNELS, CHANNEL_LABEL, type LayerRow, type MeshLayers, type PaintChannel } from './layers';
import { previewMask } from './mask-preview';

const MODE_LABEL: Record<string, string> = { over: 'Over' };

interface Entry { index: number; name: string; row: LayerRow | null }

const act = (id: string, label: string): string => `<button type="button" class="frg-ws-mini" data-lact="${id}" data-t="${label}"></button>`;

export class LayersPanel {
  private readonly meshSel: HTMLSelectElement;
  private readonly list: HTMLElement;
  private readonly acts = new Map<string, HTMLButtonElement>();
  private readonly chan = new Map<PaintChannel, HTMLButtonElement>();
  private readonly opacity: HTMLInputElement;
  private readonly opacityOut: HTMLElement;
  private readonly modeSel: HTMLSelectElement;
  private readonly status: HTMLElement;
  private readonly blendNote: HTMLElement;
  private readonly preview: HTMLButtonElement;
  private readonly previewNote: HTMLElement;
  private mesh = -1;
  private meshKey = '';

  constructor(root: HTMLElement, private readonly ctl: SkinController) {
    root.insertAdjacentHTML('beforeend',
      '<div class="frg-ws-lay">' +
      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="Layers"></span><select class="cv-input frg-ws-sel frg-ws-lay-mesh" data-native data-lmesh aria-label="Mesh"></select></div>' +
      `<div class="frg-ws-seg frg-ws-lay-chan">${CHANNELS.map((c) => `<button type="button" class="frg-ws-segbtn" data-chan="${c}" data-t="${CHANNEL_LABEL[c]}"></button>`).join('')}</div>` +
      '<div class="frg-ws-list frg-ws-lay-list" role="listbox"></div>' +
      `<div class="frg-ws-actions frg-ws-lay-acts">${act('add', 'Add layer')}${act('rename', 'Rename')}${act('duplicate', 'Duplicate')}${act('delete', 'Delete')}${act('up', 'Move up')}${act('down', 'Move down')}${act('merge', 'Merge down')}${act('flatten', 'Flatten')}</div>` +
      '<div class="frg-ws-block frg-ws-lay-set">' +
      '<label class="frg-ws-kv frg-ws-rng"><span class="frg-ws-k" data-t="Opacity"></span><input type="range" class="frg-ws-range" data-lopacity min="0" max="1" step="0.01"><span class="frg-ws-item-meta frg-ws-out" data-lout></span></label>' +
      '<label class="frg-ws-kv"><span class="frg-ws-k" data-t="Blend mode"></span><select class="cv-input frg-ws-sel" data-native data-lmode aria-label="Blend mode"></select></label>' +
      `<div class="frg-ws-actions">${act('maskInvert', 'Invert mask')}${act('maskClear', 'Clear mask')}${act('maskApply', 'Apply mask')}${act('maskSel', 'Mask from selection')}</div>` +
      '</div>' +
      '<div class="frg-ws-note frg-ws-lay-status"></div>' +
      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="Blend mask"></span></div>' +
      '<div class="frg-ws-block frg-ws-lay-blend">' +
      '<div class="frg-ws-kv"><span class="frg-ws-k" data-t="Preview with the blend mask"></span><button type="button" class="frg-ws-toggle" data-lpreview aria-pressed="false"><span></span></button></div>' +
      `<div class="frg-ws-actions">${act('blendSmooth', 'Smooth mask')}${act('blendClear', 'Clear blend mask')}</div>` +
      '<div class="frg-ws-note frg-ws-lay-blendnote"></div>' +
      '<div class="frg-ws-note frg-ws-lay-previewnote"></div>' +
      '</div>' +
      '</div>');
    this.meshSel = q(root, '[data-lmesh]');
    this.list = q(root, '.frg-ws-lay-list');
    root.querySelectorAll<HTMLButtonElement>('[data-lact]').forEach((b) => this.acts.set(b.dataset.lact ?? '', b));
    root.querySelectorAll<HTMLButtonElement>('[data-chan]').forEach((b) => this.chan.set(b.dataset.chan as PaintChannel, b));
    this.opacity = q(root, '[data-lopacity]');
    this.opacityOut = q(root, '[data-lout]');
    this.modeSel = q(root, '[data-lmode]');
    this.status = q(root, '.frg-ws-lay-status');
    this.blendNote = q(root, '.frg-ws-lay-blendnote');
    this.preview = q(root, '[data-lpreview]');
    this.previewNote = q(root, '.frg-ws-lay-previewnote');

    this.meshSel.addEventListener('change', () => { this.mesh = Number(this.meshSel.value); this.paint(); });
    this.list.addEventListener('click', (e) => this.onList(e));
    for (const [id, b] of this.acts) b.addEventListener('click', () => { void this.run(id); });
    for (const [id, b] of this.chan) b.addEventListener('click', () => ctl.setChannel(id));
    this.opacity.addEventListener('input', () => setText(this.opacityOut, `${Math.round(Number(this.opacity.value) * 100)} %`));
    this.opacity.addEventListener('change', () => { const l = this.current(); if (l) void this.set({ layer: l.index, opacity: Number(this.opacity.value) }); });
    this.modeSel.addEventListener('change', () => { const l = this.current(); if (l) void this.set({ layer: l.index, mode: this.modeSel.value }); });
    this.preview.addEventListener('click', () => { previewMask.set(!previewMask.on); this.paint(); });
    previewMask.onChange(() => this.paint());

    ctl.onChange(() => this.paint());
    onLanguage(() => { applyLabels(root); this.meshKey = ''; this.paint(); });
    applyLabels(root);
    this.paint();
  }

  private meshIndex(): number {
    const skinned = this.ctl.skinnedMeshes();
    return skinned.includes(this.mesh) ? this.mesh : skinned[0] ?? -1;
  }

  private state(): MeshLayers | null {
    const m = this.meshIndex();
    return m < 0 ? null : this.ctl.layersOf(m);
  }

  private current(): LayerRow | null {
    const s = this.state();
    if (!s || s.active < 0) return null;
    return s.layers.find((l) => l.index === s.active) ?? null;
  }

  private onList(e: MouseEvent): void {
    const node = (e.target as HTMLElement).closest<HTMLElement>('.frg-ws-lay-row');
    const s = this.state();
    if (!node?.dataset.key || !s || this.ctl.busy) return;
    const index = Number(node.dataset.key);
    if ((e.target as HTMLElement).closest('.frg-ws-lay-eye')) {
      const row = s.layers.find((l) => l.index === index);
      if (row) void this.set({ layer: index, enabled: !row.enabled });
      return;
    }
    if (index !== s.active) void this.ctl.layerCall('Selecting the layer', 'layers.select', { mesh: s.mesh, layer: index });
  }

  private set(patch: Record<string, unknown>): Promise<boolean> {
    const s = this.state();
    return s ? this.ctl.layerCall('Changing the layer', 'layers.set', { mesh: s.mesh, ...patch }) : Promise.resolve(false);
  }

  private async run(id: string): Promise<void> {
    const s = this.state();
    if (!s) return;
    const l = this.current();
    const mesh = s.mesh;
    const call = (label: string, name: string, args: object): Promise<boolean> => this.ctl.layerCall(label, name, { mesh, ...args });
    switch (id) {
      case 'add': await call('Adding a layer', 'layers.create', { name: `${t('Layer')} ${s.layers.length + 1}` }); break;
      case 'rename': {
        if (!l) break;
        const name = await promptName(t('Rename layer'), l.name, t('Rename'));
        if (name && name !== l.name) await this.set({ layer: l.index, name });
        break;
      }
      case 'duplicate': if (l) await call('Duplicating the layer', 'layers.duplicate', { layer: l.index }); break;
      case 'delete': if (l) await call('Deleting the layer', 'layers.delete', { layer: l.index }); break;
      case 'up': if (l) await call('Moving the layer', 'layers.reorder', { layer: l.index, to: l.index + 1 }); break;
      case 'down': if (l) await call('Moving the layer', 'layers.reorder', { layer: l.index, to: l.index - 1 }); break;
      case 'merge': if (l) await call('Merging down', 'layers.merge_down', { layer: l.index }); break;
      case 'flatten': await call('Flattening the layers', 'layers.flatten', {}); break;
      case 'maskInvert': if (l) await call('Inverting the mask', 'layers.mask', { layer: l.index, op: 'invert' }); break;
      case 'maskClear': if (l) await call('Clearing the mask', 'layers.mask', { layer: l.index, op: 'clear' }); break;
      case 'maskApply': if (l) await call('Applying the mask', 'layers.convert_mask', { layer: l.index }); break;
      case 'maskSel': if (l) await this.fromSelection(mesh, l.index); break;
      case 'blendSmooth': await this.ctl.blendAction('smooth'); break;
      case 'blendClear': await this.ctl.blendAction('clear'); break;
      default: break;
    }
  }

  private async fromSelection(mesh: number, layer: number): Promise<void> {
    const sel = this.ctl.ops.selection?.get(mesh);
    if (!sel?.size) { this.ctl.notify(t('Select vertices on this mesh first')); return; }
    await this.ctl.layerCall('Masking the selection', 'layers.mask', { mesh, layer, op: 'from_selection', indices: Array.from(sel).sort((a, b) => a - b) });
  }

  private entries(s: MeshLayers | null): Entry[] {
    const top = s ? [...s.layers].sort((a, b) => b.index - a.index).map((row): Entry => ({ index: row.index, name: row.name, row })) : [];
    return [...top, { index: BASE_LAYER, name: t('Base weights'), row: null }];
  }

  private paint(): void {
    const c = this.ctl;
    if (!c.painting) return;
    const skinned = c.skinnedMeshes();
    const key = `${skinned.join(',')}|${(c.summary?.meshes ?? []).map((m) => m.name).join('|')}`;
    if (key !== this.meshKey) {
      this.meshKey = key;
      this.meshSel.textContent = '';
      for (const i of skinned) this.meshSel.add(new Option(c.summary?.meshes[i]?.name || `${t('Mesh')} ${i + 1}`, String(i)));
    }
    const mi = this.meshIndex();
    setValue(this.meshSel, String(mi));
    setDisabled(this.meshSel, skinned.length < 2);
    const s = this.state();
    const idle = !c.bound || c.busy || !s || !c.has('layers.list');
    const l = this.current();
    const rows = this.entries(s);
    patchList(this.list, rows, {
      key: (r) => String(r.index),
      create: () => el(`<div class="frg-ws-item frg-ws-lay-row" role="option"><span class="frg-ws-dot frg-ws-lay-mark"></span><button type="button" class="frg-ws-lock frg-ws-lay-eye" tabindex="-1" aria-pressed="false">${icon('eye', 12)}${icon('eyeOff', 12)}</button><span class="frg-ws-item-main"></span><span class="frg-ws-item-meta frg-ws-lay-op"></span></div>`),
      update: (node, r) => {
        const on = s !== null && r.index === s.active;
        setClass(node, 'is-selected', on);
        setClass(node, 'is-base', r.row === null);
        setClass(node, 'is-off', r.row !== null && !r.row.enabled);
        setClass(q(node, '.frg-ws-lay-mark'), 'is-on', on);
        node.setAttribute('aria-selected', on ? 'true' : 'false');
        setText(q(node, '.frg-ws-item-main'), r.name);
        const eye = q<HTMLButtonElement>(node, '.frg-ws-lay-eye');
        eye.setAttribute('aria-pressed', r.row && !r.row.enabled ? 'true' : 'false');
        setClass(eye, 'is-void', r.row === null);
        setText(q(node, '.frg-ws-lay-op'), r.row ? [`${Math.round(r.row.opacity * 100)} %`, r.row.hasMask ? t('Mask') : '', r.row.hasBlend ? t('Blend') : ''].filter(Boolean).join(' · ') : '');
      },
    });
    const total = s ? s.layers.length : 0;
    const act = (id: string, off: boolean): void => setDisabled(this.acts.get(id) as HTMLButtonElement, idle || off);
    act('add', false);
    act('rename', !l);
    act('duplicate', !l);
    act('delete', !l);
    act('up', !l || l.index >= total - 1);
    act('down', !l || l.index <= 0);
    act('merge', !l || l.index < 0);
    act('flatten', total === 0);
    act('maskInvert', !l || !l.hasMask);
    act('maskClear', !l || !l.hasMask);
    act('maskApply', !l || !l.hasMask);
    act('maskSel', !l || !(c.ops.selection?.get(s?.mesh ?? -1)?.size));
    act('blendSmooth', !s?.blendPainted);
    act('blendClear', !s?.blendPainted);
    setValue(this.opacity, String(l ? l.opacity : 1));
    setText(this.opacityOut, l ? `${Math.round(l.opacity * 100)} %` : '-');
    setDisabled(this.opacity, idle || !l);
    const modeKey = l?.mode ?? 'over';
    if (this.modeSel.dataset.k !== modeKey) {
      this.modeSel.dataset.k = modeKey;
      this.modeSel.textContent = '';
      this.modeSel.add(new Option(t(MODE_LABEL[modeKey] ?? modeKey), modeKey));
    }
    setDisabled(this.modeSel, true);
    for (const [id, b] of this.chan) {
      const needsLayer = id === 'mask' && !c.maskReady();
      setClass(b, 'is-on', c.channel === id);
      b.setAttribute('aria-pressed', c.channel === id ? 'true' : 'false');
      setDisabled(b, idle || needsLayer);
      setTitle(b, needsLayer ? t('Choose a layer above the base to paint its mask') : '');
    }
    const on = previewMask.on;
    setClass(this.preview, 'is-on', on);
    this.preview.setAttribute('aria-pressed', on ? 'true' : 'false');
    setText(q(this.preview, 'span'), on ? t('On') : t('Off'));
    setDisabled(this.preview, !c.bound);
    setText(this.status, s ? `${tn(s.vertices, '{n} vertex', '{n} vertices')} · ${tn(total, '{n} layer', '{n} layers')}${l ? ` · ${l.coverage === 0 && l.hasMask ? t('No weights painted on this layer yet') : tn(l.coverage, '{n} vertex covered', '{n} vertices covered')}` : ''}` : t('Bind the skin first'));
    setText(this.blendNote, c.channel === 'blend' ? t('Red is dual quaternion, blue is linear blend. The brush value sets the mix.') : s?.blendPainted ? t('This mesh has a painted blend mask') : t('No blend mask painted yet'));
    setText(this.previewNote, !c.bound ? t('The preview needs a bound skin') : on && !previewMask.painted ? t('The mask is empty, so the preview matches linear blend') : '');
  }
}
