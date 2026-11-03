import { el, patchList, q, setClass, setDisabled, setHidden, setStyleVar, setText, setTitle, setValue } from '../../ui/dom';
import { icon } from '../../ui/icons';
import { onLanguage, t, tn } from '../../ui/i18n';
import { paintParts } from '../face/licence-parts';
import { applyLabels } from '../skin/labels';
import type { AiController } from './controller';
import type { ModelInfo } from './types';

const FOLD_KEY = 'formrig.ai.fold';

function loadFold(): boolean {
  try { return localStorage.getItem(FOLD_KEY) !== '0'; } catch { return true; }
}

function saveFold(open: boolean): void {
  try { localStorage.setItem(FOLD_KEY, open ? '1' : '0'); } catch { return; }
}

const KIND_LABEL: Record<string, string> = { local: 'Local', cloud: 'Cloud', byo: 'Own' };

export class AiPane {
  private readonly body: HTMLElement;
  private readonly chev: HTMLElement;
  private readonly fold: HTMLButtonElement;
  private readonly chip: HTMLButtonElement;
  private readonly why: HTMLElement;
  private readonly models: HTMLElement;
  private readonly modelsNote: HTMLElement;
  private readonly kv: Record<string, HTMLElement> = {};
  private readonly probe: HTMLElement;
  private readonly notes: HTMLElement;
  private readonly opts: HTMLElement;
  private readonly offer: HTMLElement;
  private readonly bar: HTMLElement;
  private readonly stage: HTMLElement;
  private readonly install: HTMLButtonElement;
  private readonly run: HTMLButtonElement;
  private readonly remove: HTMLButtonElement;
  private readonly cancel: HTMLButtonElement;
  private readonly key: HTMLButtonElement;
  private readonly cands: HTMLElement;
  private readonly candsNote: HTMLElement;
  private readonly from: HTMLSelectElement;
  private readonly cmp: HTMLButtonElement;
  private readonly regions: HTMLElement;
  private readonly regionsNote: HTMLElement;
  private readonly amount: HTMLInputElement;
  private readonly amountVal: HTMLElement;
  private readonly blend: HTMLButtonElement;
  private readonly scores: HTMLElement;
  private readonly status: HTMLElement;
  private readonly recipes: HTMLElement;
  private readonly recipesNote: HTMLElement;
  private readonly recipeDesc: HTMLElement;
  private readonly recipeKv: Record<string, HTMLElement> = {};
  private readonly recipeCopy: HTMLButtonElement;
  private readonly recipeBuilds: HTMLElement;
  private readonly recipeParts: HTMLElement;
  private readonly recipeNotes: HTMLElement;
  private chevState = '';
  private open = loadFold();

  constructor(host: HTMLElement, private readonly ctl: AiController, private readonly actions: { openPrefs: () => void; showSkin: () => void }) {
    host.insertAdjacentHTML('beforeend',
      '<div class="frg-ai">' +
      '<div class="frg-ai-head"><button type="button" class="frg-ai-fold" aria-expanded="false"><span class="frg-ai-chev"></span><span data-t="AI rigging"></span></button>' +
      '<button type="button" class="frg-ai-chip" data-act="prefs"></button></div>' +
      '<div class="frg-ai-body" hidden>' +
      '<div class="frg-ai-why"></div>' +
      '<div class="frg-ai-wrap frg-ai-wrap-models"><div class="frg-ws-list frg-ai-models"></div><div class="frg-ws-note frg-ai-overlay frg-ai-models-note"></div></div>' +
      '<div class="frg-ws-block frg-ai-detail">' +
      '<div class="frg-ws-kv"><span class="frg-ws-k" data-t="Kind"></span><span class="frg-ws-v" data-v="kind">-</span></div>' +
      '<div class="frg-ws-kv"><span class="frg-ws-k" data-t="Task"></span><span class="frg-ws-v" data-v="task">-</span></div>' +
      '<div class="frg-ws-kv"><span class="frg-ws-k" data-t="Licence"></span><span class="frg-ws-v" data-v="licence">-</span></div>' +
      '<div class="frg-ws-kv"><span class="frg-ws-k" data-t="Download size"></span><span class="frg-ws-v" data-v="size">-</span></div>' +
      '<div class="frg-ai-probe"></div>' +
      '<div class="frg-ai-notes"></div>' +
      '</div>' +
      '<div class="frg-ai-opts"></div>' +
      '<div class="frg-ai-offer" hidden><div class="frg-ai-offer-text" data-t="This model cannot run here. You can use a cloud model or the geometric bind instead."></div>' +
      '<div class="frg-ws-pair"><button type="button" class="frg-ws-act" data-act="cloud"><span data-t="Use a cloud model"></span></button><button type="button" class="frg-ws-act" data-act="geometric"><span data-t="Geometric bind"></span></button></div></div>' +
      '<div class="frg-ai-actions">' +
      '<button type="button" class="frg-ws-act is-primary" data-act="install"><span data-t="Install"></span></button>' +
      '<button type="button" class="frg-ws-act is-primary" data-act="run"><span data-t="Run"></span></button>' +
      '<button type="button" class="frg-ws-act" data-act="key"><span data-t="Add key"></span></button>' +
      '<button type="button" class="frg-ws-act" data-act="remove"><span data-t="Remove"></span></button>' +
      '<button type="button" class="frg-ws-act" data-act="cancel"><span data-t="Cancel"></span></button></div>' +
      '<div class="frg-ai-bar" role="progressbar" aria-valuemin="0" aria-valuemax="100"><div class="frg-ai-fill"></div></div>' +
      '<div class="frg-ai-stage"></div>' +
      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="Models you set up yourself"></span></div>' +
      '<div class="frg-ai-wrap frg-ai-wrap-recipes"><div class="frg-ws-list frg-ai-recipes"></div><div class="frg-ws-note frg-ai-overlay frg-ai-recipes-note"></div></div>' +
      '<div class="frg-ws-block frg-ai-recipe">' +
      '<div class="frg-ai-recipe-desc"></div>' +
      '<div class="frg-ws-kv"><span class="frg-ws-k" data-t="Task"></span><span class="frg-ws-v" data-r="task">-</span></div>' +
      '<div class="frg-ws-kv"><span class="frg-ws-k" data-t="Download size"></span><span class="frg-ws-v" data-r="size">-</span></div>' +
      '<div class="frg-ws-kv"><span class="frg-ws-k" data-t="Python"></span><span class="frg-ws-v" data-r="python">-</span></div>' +
      '<div class="frg-ai-line"><code class="frg-ai-code" data-r="line"></code><button type="button" class="frg-ws-mini frg-ai-copy" data-act="copyline" aria-label="Copy install line">' + icon('copy', 12) + '</button></div>' +
      '<div class="frg-ai-recipe-builds"></div>' +
      '<div class="frg-lic-parts frg-ai-recipe-parts"></div>' +
      '<div class="frg-ai-recipe-notes frg-ai-notes"></div>' +
      '</div>' +
      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="Candidates"></span></div>' +
      '<div class="frg-ai-wrap frg-ai-wrap-cands"><div class="frg-ws-list frg-ai-cands"></div><div class="frg-ws-note frg-ai-overlay frg-ai-cands-note"></div></div>' +
      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="Compare and blend"></span><span class="frg-ws-item-meta frg-ai-scores"></span></div>' +
      '<div class="frg-ws-pair"><select class="cv-input frg-ws-sel frg-ai-from" data-native aria-label="Compare with"></select>' +
      '<button type="button" class="frg-ws-act" data-act="compare"><span data-t="Compare"></span></button></div>' +
      '<div class="frg-ai-wrap frg-ai-wrap-regions"><div class="frg-ws-list frg-ai-regions"></div><div class="frg-ws-note frg-ai-overlay frg-ai-regions-note"></div></div>' +
      '<label class="frg-ws-kv frg-ws-rng"><span class="frg-ws-k" data-t="Amount"></span><input type="range" class="frg-ws-range frg-ai-amount" min="0" max="1" step="0.05" aria-label="Amount"><span class="frg-ws-item-meta frg-ai-amount-val"></span></label>' +
      '<button type="button" class="frg-ws-act is-primary frg-ws-wide" data-act="blend"><span data-t="Blend selected regions"></span></button>' +
      '<div class="frg-ai-status"></div>' +
      '</div></div>');
    this.body = q(host, '.frg-ai-body');
    this.chev = q(host, '.frg-ai-chev');
    this.fold = q(host, '.frg-ai-fold');
    this.chip = q(host, '.frg-ai-chip');
    this.why = q(host, '.frg-ai-why');
    this.models = q(host, '.frg-ai-models');
    this.modelsNote = q(host, '.frg-ai-models-note');
    for (const k of ['kind', 'task', 'licence', 'size']) this.kv[k] = q(host, `[data-v="${k}"]`);
    this.probe = q(host, '.frg-ai-probe');
    this.notes = q(host, '.frg-ai-notes');
    this.opts = q(host, '.frg-ai-opts');
    this.offer = q(host, '.frg-ai-offer');
    this.bar = q(host, '.frg-ai-bar');
    this.stage = q(host, '.frg-ai-stage');
    this.install = q(host, '[data-act="install"]');
    this.run = q(host, '[data-act="run"]');
    this.remove = q(host, '[data-act="remove"]');
    this.cancel = q(host, '[data-act="cancel"]');
    this.key = q(host, '[data-act="key"]');
    this.cands = q(host, '.frg-ai-cands');
    this.candsNote = q(host, '.frg-ai-cands-note');
    this.from = q(host, '.frg-ai-from');
    this.cmp = q(host, '[data-act="compare"]');
    this.regions = q(host, '.frg-ai-regions');
    this.regionsNote = q(host, '.frg-ai-regions-note');
    this.amount = q(host, '.frg-ai-amount');
    this.amountVal = q(host, '.frg-ai-amount-val');
    this.blend = q(host, '[data-act="blend"]');
    this.scores = q(host, '.frg-ai-scores');
    this.status = q(host, '.frg-ai-status');
    this.recipes = q(host, '.frg-ai-recipes');
    this.recipesNote = q(host, '.frg-ai-recipes-note');
    this.recipeDesc = q(host, '.frg-ai-recipe-desc');
    for (const k of ['task', 'size', 'python', 'line']) this.recipeKv[k] = q(host, `[data-r="${k}"]`);
    this.recipeCopy = q(host, '[data-act="copyline"]');
    this.recipeBuilds = q(host, '.frg-ai-recipe-builds');
    this.recipeParts = q(host, '.frg-ai-recipe-parts');
    this.recipeNotes = q(host, '.frg-ai-recipe-notes');
    this.recipes.addEventListener('click', (e) => {
      const id = (e.target as HTMLElement).closest<HTMLElement>('.frg-ws-item')?.dataset.key;
      if (id) ctl.pickRecipe(id);
    });
    this.recipeCopy.addEventListener('click', () => { const r = ctl.currentRecipe; if (r) void ctl.copyInstallLine(r); });

    this.fold.addEventListener('click', () => { this.open = !this.open; saveFold(this.open); this.paint(); });
    this.chip.addEventListener('click', () => actions.openPrefs());
    this.models.addEventListener('click', (e) => {
      const id = (e.target as HTMLElement).closest<HTMLElement>('.frg-ws-item')?.dataset.key;
      if (id) ctl.select(id);
    });
    this.opts.addEventListener('change', (e) => {
      const node = (e.target as HTMLElement).closest<HTMLElement>('.frg-ai-opt');
      const spec = ctl.specs.find((s) => s.name === node?.dataset.key);
      const target = e.target as HTMLInputElement | HTMLSelectElement;
      if (!spec) return;
      if (spec.kind === 'bool') ctl.setOption(spec, (target as HTMLInputElement).checked);
      else if (spec.kind === 'number') {
        const v = Number(target.value);
        if (Number.isFinite(v)) ctl.setOption(spec, Math.min(spec.max ?? v, Math.max(spec.min ?? v, spec.integer ? Math.round(v) : v)));
      } else ctl.setOption(spec, target.value);
    });
    this.install.addEventListener('click', () => { const m = ctl.current; if (m) void ctl.install(m); });
    this.run.addEventListener('click', () => { const m = ctl.current; if (m) void ctl.run(m); });
    this.remove.addEventListener('click', () => { const m = ctl.current; if (m) void ctl.remove(m); });
    this.cancel.addEventListener('click', () => { void ctl.cancel(); });
    this.key.addEventListener('click', () => actions.openPrefs());
    q(host, '[data-act="cloud"]').addEventListener('click', () => { const m = ctl.models.find((x) => x.kind === 'cloud'); if (m) ctl.select(m.id); });
    q(host, '[data-act="geometric"]').addEventListener('click', () => { ctl.setFrom('geometric'); actions.showSkin(); });
    this.cands.addEventListener('click', (e) => {
      const b = (e.target as HTMLElement).closest<HTMLButtonElement>('[data-do]');
      const index = Number((e.target as HTMLElement).closest<HTMLElement>('.frg-ws-item')?.dataset.key);
      const c = ctl.candidates.find((x) => x.index === index);
      if (!b || !c) return;
      if (b.dataset.do === 'apply') void ctl.applyCandidate(c);
      else if (b.dataset.do === 'remove') void ctl.removeCandidate(c);
      else { ctl.setFrom(c.index); void ctl.runCompare(); }
    });
    this.from.addEventListener('change', () => ctl.setFrom(this.from.value === 'geometric' ? 'geometric' : Number(this.from.value)));
    this.cmp.addEventListener('click', () => { void ctl.runCompare(); });
    this.regions.addEventListener('change', (e) => {
      const name = (e.target as HTMLElement).closest<HTMLElement>('.frg-ws-item')?.dataset.key;
      if (name !== undefined) ctl.toggleRegion(name);
    });
    this.amount.addEventListener('input', () => ctl.setAmount(Number(this.amount.value)));
    this.blend.addEventListener('click', () => { void ctl.blend(); });
    ctl.onChange(() => this.paint());
    onLanguage(() => { applyLabels(host); this.paint(); });
    applyLabels(host);
    this.paint();
  }

  private modelStatus(m: ModelInfo): string {
    const job = this.ctl.job;
    if (job && job.model === m.id && job.state === 'running') return `${Math.round(job.fraction * 100)}%`;
    if (m.kind === 'cloud') return m.needsKey && !m.keySet ? t('Needs a key') : t('Ready');
    if (this.ctl.unavailable(m)) return t('Not available');
    if (!m.installed) return t('Not installed');
    return t('Ready');
  }

  private whyText(): string {
    const c = this.ctl;
    if (!c.localOnly) return '';
    return t('Local only is on: cloud models and downloads are blocked. Turn it off in Preferences to use them.');
  }

  private paint(): void {
    const c = this.ctl;
    if (this.chevState !== (this.open ? 'open' : 'closed')) {
      this.chevState = this.open ? 'open' : 'closed';
      this.chev.innerHTML = icon(this.open ? 'chevronDown' : 'chevronRight', 12);
    }
    this.fold.setAttribute('aria-expanded', this.open ? 'true' : 'false');
    setHidden(this.body, !this.open);
    setText(this.chip, c.localOnly ? t('Local only') : t('Network allowed'));
    setClass(this.chip, 'is-on', c.localOnly);
    setTitle(this.chip, t('Open Preferences'));
    setText(this.why, this.whyText());

    patchList(this.models, c.models, {
      key: (m) => m.id,
      create: () => el('<div class="frg-ws-item frg-ai-row" role="option"><span class="frg-ws-item-main"></span><span class="frg-ai-kind"></span><span class="frg-ws-item-meta"></span></div>'),
      update: (node, m) => {
        setText(q(node, '.frg-ws-item-main'), m.name);
        setText(q(node, '.frg-ai-kind'), t(KIND_LABEL[m.kind] ?? m.kind));
        const meta = q(node, '.frg-ws-item-meta');
        setText(meta, this.modelStatus(m));
        const bad = c.unavailable(m) || c.blocked(m);
        setClass(meta, 'is-warn', bad);
        setClass(node, 'is-selected', m.id === c.selected);
        node.setAttribute('aria-selected', m.id === c.selected ? 'true' : 'false');
      },
    });
    setHidden(this.modelsNote, c.models.length > 0);
    setText(this.modelsNote, c.hostReady === false ? t('The model host is not available') : c.hostReady === null ? t('Looking for models') : t('No models listed'));

    const m = c.current;
    const busy = c.working > 0 || c.running;
    setText(this.kv.kind, m ? t(KIND_LABEL[m.kind] ?? m.kind) : '-');
    setText(this.kv.task, m ? m.task || '-' : '-');
    const lic = m ? (m.weights.find((w) => w.licence)?.licence || m.codeLicence || '-') : '-';
    setText(this.kv.licence, lic);
    setText(this.kv.size, m && m.kind !== 'cloud' && m.sizeMb > 0 ? `${Math.round(m.sizeMb)} MB` : '-');
    const unavailable = !!m && c.unavailable(m);
    const gate = !!m && c.blocked(m);
    setText(this.probe, !m ? '' : m.kind === 'cloud' ? (gate ? t('Sends the mesh to the vendor. Blocked while Local only is on.') : t('Sends the mesh to the vendor.')) : gate && !unavailable ? t('Needs a download. Blocked while Local only is on.') : !m.probe ? '' : unavailable ? `${t('Not available')}: ${m.probe.reasons.join(' · ') || m.message}` : `${t('Available')} · ${m.probe.device ?? ''}${m.probe.vramGb ? ` · ${m.probe.vramGb} GB` : ''}`);
    setClass(this.probe, 'is-warn', unavailable || gate);
    patchList(this.notes, m?.notes ?? [], {
      key: (n) => `${n.severity}|${n.text}`,
      create: () => el('<div class="frg-lic-note"><strong></strong><span></span></div>'),
      update: (node, n) => {
        node.dataset.severity = n.severity;
        setText(q(node, 'strong'), t(n.severity === 'conflict' ? 'Licence conflict' : n.severity === 'warn' ? 'Warning' : 'Note'));
        setText(q(node, 'span'), n.text);
        setTitle(node, n.source);
      },
    });
    patchList(this.opts, c.specs, {
      key: (s) => s.name,
      create: () => el('<label class="frg-ws-kv frg-ai-opt"><span class="frg-ws-k"></span><select class="cv-input frg-ws-sel" data-native data-k="enum"></select><input type="checkbox" data-k="bool"><input type="number" class="cv-input" data-k="number"></label>'),
      update: (node, s) => {
        setText(q(node, '.frg-ws-k'), t(s.label));
        setTitle(node, s.help);
        const sel = q<HTMLSelectElement>(node, '[data-k="enum"]');
        const box = q<HTMLInputElement>(node, '[data-k="bool"]');
        const num = q<HTMLInputElement>(node, '[data-k="number"]');
        setHidden(sel, s.kind !== 'enum');
        setHidden(box, s.kind !== 'bool');
        setHidden(num, s.kind !== 'number');
        const v = c.option(s);
        if (s.kind === 'enum') {
          const key = s.choices.join(',');
          if (sel.dataset.opts !== key) {
            sel.dataset.opts = key;
            sel.replaceChildren(...s.choices.map((x) => { const o = document.createElement('option'); o.value = x; o.textContent = x; return o; }));
          }
          setValue(sel, String(v ?? s.choices[0] ?? ''));
          setDisabled(sel, busy);
        } else if (s.kind === 'bool') {
          if (box.checked !== (v === true)) box.checked = v === true;
          box.disabled = busy;
        } else {
          if (s.min !== null) num.min = String(s.min);
          if (s.max !== null) num.max = String(s.max);
          num.step = s.integer ? '1' : 'any';
          setValue(num, String(v ?? ''));
          setDisabled(num, busy);
        }
      },
    });
    setHidden(this.offer, !unavailable);

    const blocked = gate;
    const needsInstall = !!m && !m.installed && m.needsConsent;
    setHidden(this.install, !m || !needsInstall);
    setHidden(this.run, !m || needsInstall);
    setHidden(this.key, !m || !m.needsKey || m.keySet);
    setHidden(this.remove, !m || !m.needsConsent || !m.installed);
    setHidden(this.cancel, !c.running);
    setDisabled(this.install, busy || blocked || unavailable);
    setDisabled(this.run, busy || !m || !c.hasMesh || unavailable || blocked || (!!m && m.needsKey && !m.keySet));
    setDisabled(this.remove, busy);
    setTitle(this.install, blocked ? t('Local only is on') : unavailable ? `${t('Not available')}${m?.probe?.reasons.length ? `: ${m.probe.reasons.join(' · ')}` : ''}` : '');
    setTitle(this.run, !c.hasMesh ? t('Import a character first') : blocked ? t('Local only is on') : '');

    const job = c.job;
    const live = !!job && (job.state === 'running' || job.state === 'queued');
    setStyleVar(this.bar, '--p', String(live || job?.state === 'done' ? job?.fraction ?? 0 : 0));
    this.bar.setAttribute('aria-valuenow', String(Math.round((job?.fraction ?? 0) * 100)));
    setClass(this.bar, 'is-run', live);
    setText(this.stage, job ? (job.state === 'error' ? job.error ?? t('Failed') : job.state === 'cancelled' ? t('Cancelled') : job.stage || (job.state === 'done' ? t('Done') : '')) : '');
    setClass(this.stage, 'is-warn', job?.state === 'error');
    setTitle(this.stage, job?.state === 'error' ? job.error ?? '' : '');

    patchList(this.cands, c.candidates, {
      key: (x) => String(x.index),
      create: () => el(`<div class="frg-ws-item frg-ai-cand"><span class="frg-ws-item-main"></span><span class="frg-ws-item-meta"></span><button type="button" class="frg-ws-mini" data-do="apply"></button><button type="button" class="frg-ws-mini" data-do="compare"></button><button type="button" class="frg-ws-mini" data-do="remove" aria-label="Remove">${icon('close', 12)}</button></div>`),
      update: (node, x) => {
        setText(q(node, '.frg-ws-item-main'), `${x.source}${x.label ? ` · ${x.label}` : ''}`);
        const names = c.summary?.meshes ?? [];
        setText(q(node, '.frg-ws-item-meta'), `${tn(x.joints, '{n} joint', '{n} joints')}${x.skin.length > 1 ? ` · ${tn(x.skin.length, 'skin on {n} mesh', 'skin on {n} meshes')}` : x.weights ? ` · ${t('skin')}` : ''}`);
        setTitle(node, x.skin.length > 1 ? x.skin.map((s) => `${names[s.mesh]?.name || `${t('Mesh')} ${s.mesh + 1}`}: ${tn(s.rows, '{n} weight row', '{n} weight rows')}`).join('\n') : '');
        const a = q<HTMLButtonElement>(node, '[data-do="apply"]');
        setText(a, t('Apply'));
        setDisabled(a, busy);
        const k = q<HTMLButtonElement>(node, '[data-do="compare"]');
        setText(k, t('Compare'));
        setDisabled(k, busy || !c.can.compare || !c.hasSkeleton);
        setDisabled(q<HTMLButtonElement>(node, '[data-do="remove"]'), busy);
      },
    });
    setHidden(this.candsNote, c.candidates.length > 0);
    setText(this.candsNote, c.can.apply ? t('Results of a model run appear here') : t('Candidates are not in this engine build'));

    this.paintRecipes();
    this.paintFrom();
    setDisabled(this.cmp, busy || !c.can.compare || !c.hasSkeleton);
    setText(this.scores, !c.compare ? '' : [c.compare.overall !== null ? `${c.compare.overall.toFixed(1)}%` : '', c.compare.scoreA !== null && c.compare.scoreB !== null ? `${Math.round(c.compare.scoreA)} / ${Math.round(c.compare.scoreB)}` : ''].filter(Boolean).join(' · '));

    const names = c.compare && c.compare.rows.length ? c.compare.rows.map((r) => r.group) : c.limbs;
    const diff = new Map((c.compare?.rows ?? []).map((r) => [r.group, r]));
    patchList(this.regions, names, {
      key: (n) => n,
      create: () => el('<label class="frg-ws-item frg-ai-region"><input type="checkbox"><span class="frg-ws-item-main"></span><span class="frg-ws-item-meta"></span></label>'),
      update: (node, n) => {
        setText(q(node, '.frg-ws-item-main'), n);
        const d = diff.get(n);
        setText(q(node, '.frg-ws-item-meta'), d ? `${(d.maxDiff * 100).toFixed(1)}% · ${d.agree.toFixed(0)}%` : '');
        const box = q<HTMLInputElement>(node, 'input');
        box.checked = c.regions.has(n);
        box.disabled = busy;
        setClass(node, 'is-diff', !!d && d.maxDiff > 0.25);
      },
    });
    setTitle(this.regions, t('Largest weight difference · dominant joint agreement'));
    setHidden(this.regionsNote, names.length > 0);
    setText(this.regionsNote, c.hasSkeleton ? t('No limbs found') : t('This document has no skeleton'));
    setValue(this.amount, String(c.amount));
    setText(this.amountVal, `${Math.round(c.amount * 100)}%`);
    setDisabled(this.amount, busy);
    setDisabled(this.blend, busy || !c.can.blend || !c.hasSkeleton || c.regions.size === 0);
    setText(this.status, c.note || (c.can.blend ? '' : t('Blend is not in this engine build')));
  }

  private paintRecipes(): void {
    const c = this.ctl;
    const cur = c.currentRecipe;
    patchList(this.recipes, c.recipes, {
      key: (r) => r.id,
      create: () => el('<div class="frg-ws-item frg-ai-row" role="option"><span class="frg-ws-item-main"></span><span class="frg-ws-item-meta"></span></div>'),
      update: (node, r) => {
        setText(q(node, '.frg-ws-item-main'), r.name);
        setText(q(node, '.frg-ws-item-meta'), r.placed ? t('Recipe placed') : t('Recipe not placed'));
        setClass(node, 'is-selected', r.id === cur?.id);
        node.setAttribute('aria-selected', r.id === cur?.id ? 'true' : 'false');
      },
    });
    setHidden(this.recipesNote, c.recipes.length > 0);
    setText(this.recipesNote, t('No recipes listed'));
    setText(this.recipeDesc, cur?.description ?? '');
    setText(this.recipeKv.task, cur?.task || '-');
    setText(this.recipeKv.size, cur && cur.downloadMb > 0 ? `${Math.round(cur.downloadMb)} MB` : '-');
    setText(this.recipeKv.python, cur?.python || '-');
    setText(this.recipeKv.line, cur?.installLine ?? '');
    setTitle(this.recipeKv.line, cur?.installLine ?? '');
    setDisabled(this.recipeCopy, !cur?.installLine);
    const builds = cur?.sourceBuilds ?? [];
    setText(this.recipeBuilds, builds.length ? `${t('These packages are only published as source and will be built on your computer')}: ${builds.join(', ')}` : '');
    paintParts(this.recipeParts, cur?.parts ?? []);
    patchList(this.recipeNotes, cur?.notes ?? [], {
      key: (n) => `${n.severity}|${n.text}`,
      create: () => el('<div class="frg-lic-note"><strong></strong><span></span></div>'),
      update: (node, n) => {
        node.dataset.severity = n.severity;
        setText(q(node, 'strong'), t(n.severity === 'conflict' ? 'Licence conflict' : n.severity === 'warn' ? 'Warning' : 'Note'));
        setText(q(node, 'span'), n.text);
        setTitle(node, n.source);
      },
    });
  }

  private paintFrom(): void {
    const c = this.ctl;
    const key = `${t('Geometric bind')}|${t('Candidate')}|${c.candidates.map((x) => `${x.index}:${x.source}`).join(',')}`;
    if (this.from.dataset.opts !== key) {
      this.from.dataset.opts = key;
      const frag = document.createDocumentFragment();
      const g = document.createElement('option');
      g.value = 'geometric';
      g.textContent = t('Geometric bind');
      frag.appendChild(g);
      for (const x of c.candidates) {
        const o = document.createElement('option');
        o.value = String(x.index);
        o.textContent = `${t('Candidate')} ${x.index + 1} · ${x.source}`;
        frag.appendChild(o);
      }
      this.from.replaceChildren(frag);
    }
    setValue(this.from, String(c.from));
  }
}
