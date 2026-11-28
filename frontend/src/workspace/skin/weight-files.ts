import './layers.css';
import { pickFiles, storeFile } from '../retarget/store';
import { exportFolder,nativeDialogs, pickOpen, pickSave } from '../../shell/file-dialog';
import { writeOrAsk } from '../../shell/file-commands';
import { q, setClass, setDisabled, setText, setTitle, setValue } from '../../ui/dom';
import { onLanguage, t, tn } from '../../ui/i18n';
import type { SkinController } from './controller';
import { applyLabels, opt, row } from './labels';

const FORMATS: Array<[string, string]> = [['formrig', 'FormRig weights'], ['gltf', 'glTF with weights'], ['maya_xml', 'Maya XML'], ['maya_json', 'Maya JSON']];
const KEEP: Array<[string, string]> = [['evaluated', 'Composite only'], ['all', 'Every layer']];
const IN_FORMATS: Array<[string, string]> = [['auto', 'Automatic'], ['formrig', 'FormRig weights'], ['maya_xml', 'Maya XML'], ['maya_json', 'Maya JSON']];
const MATCHES: Array<[string, string]> = [['auto', 'Automatic'], ['index', 'Vertex number'], ['position', 'Position'], ['uv', 'UV']];
const JOINTS: Array<[string, string]> = [['names', 'Name, path, namespace'], ['name', 'Name only'], ['order', 'Joint order']];
const MISSING: Array<[string, string]> = [['error', 'Stop and report'], ['drop', 'Drop them'], ['fold_to_parent', 'Fold into the parent']];
const TARGETS: Array<[string, string]> = [['active', 'Active layer or base'], ['base', 'Base weights'], ['new_layer', 'New layer']];
const LAYERS_IN: Array<[string, string]> = [['restore', 'Bring them back'], ['ignore', 'Ignore them']];
const JOINT_ORDER: Record<string, string[]> = { names: ['name', 'path', 'namespace'], name: ['name'], order: ['order'] };

const sel = (id: string, label: string, items: Array<[string, string]>): string =>
  row(label, `<select class="cv-input frg-ws-sel" data-native data-wf="${id}" aria-label="${label}">${items.map(([v, l]) => opt(v, l)).join('')}</select>`);
const head = (label: string): string => `<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="${label}"></span></div>`;

interface Import {
  matched: number;
  unmatched: number;
  vertexMatch: string;
  influencesMatched: number;
  missing: string[];
  folded: number;
  layers: number;
  blend: boolean;
  firstUnmatched: number[];
  warnings: string[];
}

const rec = (v: unknown): Record<string, unknown> => (v && typeof v === 'object' && !Array.isArray(v) ? (v as Record<string, unknown>) : {});
const num = (v: unknown): number => (typeof v === 'number' && Number.isFinite(v) ? v : 0);
const strs = (v: unknown): string[] => (Array.isArray(v) ? v.map((x) => (typeof x === 'string' ? x : typeof x === 'number' ? String(x) : '')).filter(Boolean) : []);

function readImport(raw: unknown): Import {
  const r = rec(rec(raw).import);
  return {
    matched: num(r.matched),
    unmatched: num(r.unmatched),
    vertexMatch: typeof r.vertex_match === 'string' ? r.vertex_match : '',
    influencesMatched: num(r.influences_matched),
    missing: strs(r.influences_missing),
    folded: num(r.influences_folded),
    layers: num(r.layers_restored),
    blend: r.blend_mask === true,
    firstUnmatched: (Array.isArray(r.unmatched_vertices) ? r.unmatched_vertices : []).filter((x): x is number => typeof x === 'number'),
    warnings: strs(r.warnings).concat(strs(rec(raw).warnings)),
  };
}

const MATCH_LABEL: Record<string, string> = { index: 'Vertex number', position: 'Position', uv: 'UV' };

export class WeightFiles {
  private readonly nodes = new Map<string, HTMLInputElement | HTMLSelectElement>();
  private readonly acts = new Map<string, HTMLButtonElement>();
  private readonly norm: HTMLButtonElement;
  private readonly exportNote: HTMLElement;
  private readonly card: HTMLElement;
  private readonly cells: HTMLElement[];
  private readonly note: HTMLElement;
  private file = '';
  private normalize = true;
  private result: Import | null = null;
  private error = '';
  private saved = '';
  private meshKey = '';

  constructor(root: HTMLElement, private readonly ctl: SkinController) {
    root.insertAdjacentHTML('beforeend',
      head('Weight files') +
      '<div class="frg-ws-block frg-ws-wf">' +
      sel('mesh', 'Mesh', []) +
      '</div>' +
      head('Export weights') +
      '<div class="frg-ws-block frg-ws-wf">' +
      sel('outFormat', 'Format', FORMATS) + sel('outLayers', 'Layers', KEEP) +
      row('Influences per vertex', '<input type="number" class="cv-input frg-ws-num" data-wf="maxInfluences" min="1" max="8" step="1">') +
      row('Decimals', '<input type="number" class="cv-input frg-ws-num" data-wf="precision" min="1" max="9" step="1" aria-label="Decimals">') +
      row('Skip weights below', '<input type="number" class="cv-input frg-ws-num" data-wf="weightTolerance" min="0" max="1" step="0.001" aria-label="Skip weights below">') +
      '<div class="frg-ws-actions"><button type="button" class="frg-ws-act is-primary" data-wfact="export"><span data-t="Export weights"></span></button></div>' +
      '<div class="frg-ws-note frg-ws-wf-note" data-wf-out></div>' +
      '</div>' +
      head('Import weights') +
      '<div class="frg-ws-block frg-ws-wf">' +
      row('File', '<input type="text" class="cv-input frg-ws-text frg-ws-wf-file" data-wf="file" spellcheck="false" autocomplete="off" aria-label="File">') +
      '<div class="frg-ws-actions"><button type="button" class="frg-ws-mini" data-wfact="choose"><span data-t="Choose"></span></button></div>' +
      sel('inFormat', 'Format', IN_FORMATS) + sel('vertexMatch', 'Match vertices by', MATCHES) +
      row('Match distance','<input type="number" class="cv-input frg-ws-num" data-wf="tolerance" min="0.00001" max="0.1" step="0.0005">') +
      sel('jointMatch', 'Match joints by', JOINTS) + sel('missing', 'Joints not found', MISSING) +
      sel('target', 'Weights go to', TARGETS) + sel('fileLayers', 'Layers in the file', LAYERS_IN) +
      '<div class="frg-ws-kv"><span class="frg-ws-k" data-t="Normalise"></span><button type="button" class="frg-ws-toggle" data-wfnorm aria-pressed="true"><span></span></button></div>' +
      '<div class="frg-ws-actions"><button type="button" class="frg-ws-act is-primary" data-wfact="import"><span data-t="Import weights"></span></button></div>' +
      '<div class="frg-ws-wt-card frg-ws-wf-card">' +
      ['Vertices matched', 'Vertices not matched', 'Matched by', 'Joints matched', 'Joints not found', 'Layers brought back'].map((k) => `<div class="frg-ws-kv"><span class="frg-ws-k" data-t="${k}"></span><span class="frg-ws-v"></span></div>`).join('') +
      '</div>' +
      '<div class="frg-ws-note frg-ws-wf-note" data-wf-in></div>' +
      '</div>');
    root.querySelectorAll<HTMLInputElement | HTMLSelectElement>('[data-wf]').forEach((n) => this.nodes.set(n.dataset.wf ?? '', n));
    root.querySelectorAll<HTMLButtonElement>('[data-wfact]').forEach((n) => this.acts.set(n.dataset.wfact ?? '', n));
    this.norm = q(root, '[data-wfnorm]');
    this.exportNote = q(root, '[data-wf-out]');
    this.note = q(root, '[data-wf-in]');
    this.card = q(root, '.frg-ws-wf-card');
    this.cells = Array.from(this.card.querySelectorAll<HTMLElement>('.frg-ws-v'));
    (this.nodes.get('maxInfluences') as HTMLInputElement).value = '4';
    (this.nodes.get('tolerance') as HTMLInputElement).value = '0.001';
    (this.nodes.get('weightTolerance') as HTMLInputElement).value = '0';

    this.nodes.get('file')?.addEventListener('input', () => { this.file = (this.nodes.get('file') as HTMLInputElement).value.trim(); this.paint(); });
    for (const [id, n] of this.nodes) if (id !== 'file') n.addEventListener('change', () => this.paint());
    this.norm.addEventListener('click', () => { this.normalize = !this.normalize; this.paint(); });
    this.acts.get('export')?.addEventListener('click', () => { void this.doExport(); });
    this.acts.get('import')?.addEventListener('click', () => { void this.doImport(); });
    this.acts.get('choose')?.addEventListener('click', () => { void this.choose(); });

    ctl.onChange(() => this.paint());
    const exact = this.nodes.get('precision') as HTMLInputElement;
    onLanguage(() => { applyLabels(root); exact.placeholder = t('Exact'); this.meshKey = ''; this.paint(); });
    applyLabels(root);
    exact.placeholder = t('Exact');
    this.paint();
  }

  private value(id: string): string {
    return (this.nodes.get(id) as HTMLInputElement | HTMLSelectElement).value;
  }

  private mesh(): number {
    const skinned = this.ctl.skinnedMeshes();
    const picked = Number(this.value('mesh'));
    return skinned.includes(picked) ? picked : skinned[0] ?? -1;
  }

  private async choose(): Promise<void> {
    try {
      let path: string | null;
      if (nativeDialogs()) path = await pickOpen('weights');
      else {
        const [file] = await pickFiles(false, '.json,.xml');
        path = file ? (await storeFile(file, 'weights')).path : null;
      }
      if (path) { this.file = path; setValue(this.nodes.get('file') as HTMLInputElement, path); this.paint(); }
    } catch (err) {
      this.ctl.notify(err instanceof Error ? err.message : String(err));
    }
  }

  private async doExport(): Promise<void> {
    const mesh = this.mesh();
    if (mesh < 0) return;
    const format = this.value('outFormat');
    const gltf = format === 'gltf';
    const maya = format === 'maya_xml' || format === 'maya_json';
    const meshName = this.ctl.summary?.meshes[mesh]?.name || `mesh${mesh + 1}`;
    const base = `${(this.ctl.summary?.name || 'weights').replace(/[\\/:*?"<>|]/g, '_')}_${meshName.replace(/[\\/:*?"<>|]/g, '_')}`;
    const ext = gltf ? '.glb' : format === 'maya_xml' ? '.xml' : format === 'maya_json' ? '.json' : '.frweights.json';
    const kind = gltf ? 'glb' : format === 'maya_xml' ? 'mayaxml' : format === 'maya_json' ? 'mayajson' : 'weights';
    let path: string | null = null;
    try {
      if (nativeDialogs()) path = await pickSave(kind, null, `${base}${ext}`);
      else {
        const folder = await exportFolder();
        path = folder ? `${folder}${base}${ext}` : null;
      }
    } catch (err) {
      this.ctl.notify(err instanceof Error ? err.message : String(err));
      return;
    }
    if (!path) { if (!nativeDialogs()) this.ctl.notify(t('The export folder is not known yet')); return; }
    const args: Record<string, unknown> = { mesh, format, file: path };
    if (gltf) args.max_influences = Math.min(8, Math.max(1, Math.round(Number(this.value('maxInfluences')) || 4)));
    else if (maya) {
      const digits = Math.round(Number(this.value('precision')));
      if (this.value('precision') !== '' && Number.isFinite(digits)) args.precision = Math.min(9, Math.max(1, digits));
      const floor = Number(this.value('weightTolerance'));
      if (Number.isFinite(floor) && floor > 0) args.weight_tolerance = Math.min(1, floor);
    } else args.layers = this.value('outLayers');
    type Written = { file?: string; bytes?: number };
    let r: { value?: Written; error?: string };
    if (nativeDialogs()) r = await this.ctl.attempt<Written>('Exporting weights', 'weights.export', { ...args, overwrite: true });
    else {
      try {
        const value = await writeOrAsk((overwrite) => this.ctl.ask<Written>('weights.export', { ...args, overwrite }), path, false);
        if (!value) return;
        r = { value };
      } catch (err) { r = { error: err instanceof Error ? err.message : String(err) }; }
    }
    this.saved = r.error ? r.error : `${t('Saved')}: ${r.value?.file ?? path}${r.value?.bytes ? ` · ${(r.value.bytes / 1048576).toFixed(2)} MB` : ''}`;
    this.paint();
  }

  private async doImport(): Promise<void> {
    const mesh = this.mesh();
    if (mesh < 0 || !this.file) return;
    const args: Record<string, unknown> = {
      file: this.file, mesh, format: this.value('inFormat'), vertex_match: this.value('vertexMatch'), normalize: this.normalize,
      joint_match: JOINT_ORDER[this.value('jointMatch')] ?? JOINT_ORDER.names, missing_influence: this.value('missing'), target: this.value('target'), layers: this.value('fileLayers'),
    };
    const tol = Number(this.value('tolerance'));
    if (Number.isFinite(tol) && tol > 0) args.position_tolerance = Math.min(0.1, tol);
    const r = await this.ctl.attempt<unknown>('Importing weights', 'weights.import', args);
    this.error = r.error ?? '';
    this.result = r.error ? null : readImport(r.value);
    this.paint();
  }

  private paint(): void {
    const c = this.ctl;
    if (!c.painting) return;
    const idle = !c.bound || c.busy || !c.has('weights.import');
    const skinned = c.skinnedMeshes();
    const mk = `${skinned.join(',')}|${(c.summary?.meshes ?? []).map((m) => m.name).join('|')}`;
    const meshSel = this.nodes.get('mesh') as HTMLSelectElement;
    if (mk !== this.meshKey) {
      this.meshKey = mk;
      meshSel.textContent = '';
      for (const i of skinned) meshSel.add(new Option(c.summary?.meshes[i]?.name || `${t('Mesh')} ${i + 1}`, String(i)));
    }
    const outFormat = this.value('outFormat');
    const gltf = outFormat === 'gltf';
    const outMaya = outFormat === 'maya_xml' || outFormat === 'maya_json';
    const maya = /^maya/.test(this.value('inFormat')) || /\.xml$/i.test(this.file);
    const spatial = this.value('vertexMatch') !== 'index';
    const fr = !maya && this.value('inFormat') !== 'maya_json';
    for (const [id, n] of this.nodes) {
      const off = idle || (id === 'outLayers' && (gltf || outMaya)) || (id === 'maxInfluences' && !gltf) || ((id === 'precision' || id === 'weightTolerance') && !outMaya) || (id === 'tolerance' && !spatial) || (id === 'fileLayers' && !fr) || (id === 'mesh' && skinned.length < 2);
      setDisabled(n, off);
    }
    setClass(this.norm, 'is-on', this.normalize);
    this.norm.setAttribute('aria-pressed', this.normalize ? 'true' : 'false');
    setText(q(this.norm, 'span'), this.normalize ? t('On') : t('Off'));
    setDisabled(this.norm, idle);
    setDisabled(this.acts.get('export') as HTMLButtonElement, idle || skinned.length === 0 || !c.has('weights.export'));
    setDisabled(this.acts.get('import') as HTMLButtonElement, idle || !this.file || skinned.length === 0);
    const choose = this.acts.get('choose') as HTMLButtonElement;
    setDisabled(choose, idle);
    setTitle(choose, '');
    setText(this.exportNote, this.saved);
    const r = this.result;
    const v = (i: number, s: string): void => setText(this.cells[i] ?? null, s);
    v(0, r ? tn(r.matched, '{n} vertex', '{n} vertices') : '-');
    v(1, r ? String(r.unmatched) : '-');
    v(2, r ? t(MATCH_LABEL[r.vertexMatch] ?? r.vertexMatch) : '-');
    v(3, r ? String(r.influencesMatched + r.folded) : '-');
    v(4, r ? String(r.missing.length) : '-');
    v(5, r ? String(r.layers) : '-');
    const lines: string[] = [];
    if (this.error) lines.push(this.error);
    else if (r) {
      if (r.unmatched) lines.push(`${t('First not matched')}: ${r.firstUnmatched.slice(0, 6).join(', ')}`);
      if (r.missing.length) lines.push(`${t('Not found')}: ${r.missing.slice(0, 3).join(', ')}${r.missing.length > 3 ? ` +${r.missing.length - 3}` : ''}`);
      if (r.blend) lines.push(t('The blend mask came back too'));
      lines.push(...r.warnings.slice(0, 2));
    }
    setText(this.note, lines.join('\n'));
    setClass(this.note, 'is-error', !!this.error);
  }
}
