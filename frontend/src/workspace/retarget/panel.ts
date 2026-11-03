import { anyDialogOpen } from '../../ui/dialogs';
import { enhanceSelect } from '../../ui/dropdown';
import { el, patchList, q, setClass, setDisabled, setHidden, setText, setTitle, setValue } from '../../ui/dom';
import { onLanguage, t } from '../../ui/i18n';
import { applyLabels } from '../skin/labels';
import type { RetargetController } from './controller';
import { rtIcon } from './icons';
import { CONTACTS, FEET, GROUNDS, HANDS, KINDS, KIND_LABEL, ORIENT_DEFAULT, ORIENT_FIELDS, PELVIS_DEFAULT, PELVIS_FIELDS, POSES, ROOTS, STRIDE_FIELDS, STRIDE_ON, SWITCHES, type ChainRow, type FieldSpec } from './types';

const seg = (attr: string, items: Array<[string, string]>): string =>
  `<div class="frg-ws-seg frg-rt-seg" data-seg="${attr}">${items.map(([v, l]) => `<button type="button" class="frg-ws-segbtn" data-v="${v}" data-t="${l}"></button>`).join('')}</div>`;

const fields = (group: string, list: FieldSpec[]): string =>
  `<div class="frg-rt-fields">${list.map((f) => `<label class="frg-rt-sf"><span class="frg-ws-k" data-t="${f.label}"></span><input type="number" class="cv-input frg-ws-num" data-grp="${group}" data-fid="${f.id}" min="${f.min}" max="${f.max}" step="${f.step}" aria-label="${f.label}"></label>`).join('')}</div>`;

const line = (label: string, inner: string): string => `<div class="frg-ws-kv"><span class="frg-ws-k" data-t="${label}"></span>${inner}</div>`;

export class RetargetPanel {
  private readonly pop: HTMLElement;
  private readonly segs = new Map<string, HTMLButtonElement[]>();
  private readonly strideIn = new Map<string, HTMLInputElement>();
  private readonly travel: HTMLButtonElement;
  private readonly groundIn: HTMLInputElement;
  private readonly handsIn: HTMLInputElement;
  private readonly groupIn = new Map<string, HTMLInputElement>();
  private readonly libSel: HTMLSelectElement;
  private readonly clipSel: HTMLSelectElement;
  private readonly fileName: HTMLElement;
  private readonly name: HTMLInputElement;
  private readonly scale: HTMLInputElement;
  private readonly list: HTMLElement;
  private readonly note: HTMLElement;
  private readonly count: HTMLElement;
  private readonly status: HTMLElement;
  private readonly prog: HTMLElement;
  private readonly run: HTMLButtonElement;
  private readonly batch: HTMLButtonElement;
  private readonly ghost: HTMLButtonElement;
  private readonly reload: HTMLButtonElement;
  private libKey = '';
  private clipKey = '';
  private jointKey = '';
  private scaleValue = 1;

  constructor(private readonly anchor: HTMLElement, private readonly ctl: RetargetController) {
    this.pop = el(
      '<div class="frg-rt" role="dialog" aria-label="Retarget" hidden>' +
      `<div class="frg-ws-head frg-rt-head"><span class="frg-ws-head-l" data-t="Retarget"></span><button type="button" class="frg-ws-mini frg-rt-x" data-act="close" aria-label="Close">${rtIcon('close', 12)}</button></div>` +
      seg('kind', KINDS.map((k) => [k, KIND_LABEL[k]])) +
      '<div class="frg-rt-src"><select class="cv-input frg-rt-lib" aria-label="Library clip"></select><select class="cv-input frg-rt-clip" aria-label="Clip"></select>' +
      `<div class="frg-rt-file"><span class="frg-rt-fname"></span><button type="button" class="frg-ws-mini" data-act="file">${rtIcon('files', 12)}<span data-t="Choose file"></span></button></div></div>` +
      '<input type="text" class="cv-input frg-rt-name" spellcheck="false" autocomplete="off">' +
      '<div class="frg-ws-block frg-rt-opts">' +
      line('Feet', seg('feet', FEET)) +
      line('Root motion', seg('root_motion', ROOTS)) +
      line('Scale', '<span class="frg-rt-scale">' + seg('scale', [['auto', 'Auto'], ['value', 'Value']]) + '<input type="number" class="cv-input frg-ws-num frg-rt-num" min="0.01" max="100" step="0.01" aria-label="Scale"></span>') +
      line('Rest pose', seg('pose', POSES)) +
      line('Foot contact', seg('contact', CONTACTS)) +
      line('Ground speed', '<span class="frg-rt-scale">' + seg('ground', GROUNDS) + '<input type="number" class="cv-input frg-ws-num frg-rt-num" data-gv min="0" max="30" step="0.1" aria-label="Ground speed"></span>') +
      line('Hands', '<span class="frg-rt-scale">' + seg('hands', HANDS) + '<input type="number" class="cv-input frg-ws-num frg-rt-num" data-ha min="0" max="1" step="0.05" aria-label="Hand blend"></span>') +
      line('Twist joints', seg('twist', SWITCHES)) +
      line('Four-legged', seg('quadruped', SWITCHES)) +
      line('Stride', seg('stride_on', STRIDE_ON)) +
      '<div class="frg-rt-stride">' +
      STRIDE_FIELDS.map((f) => `<label class="frg-rt-sf"><span class="frg-ws-k" data-t="${f.label}"></span><input type="number" class="cv-input frg-ws-num" data-sf="${f.id}" min="${f.min}" max="${f.max}" step="${f.step}" aria-label="${f.label}"></label>`).join('') +
      '<button type="button" class="frg-ws-toggle" data-act="travel" aria-pressed="false" data-t="Move hips"></button></div>' +
      line('Orient warp', seg('orient_on', STRIDE_ON)) +
      fields('orient', ORIENT_FIELDS) +
      line('Pelvis limit', seg('pelvis_on', STRIDE_ON)) +
      fields('pelvis', PELVIS_FIELDS) +
      '</div>' +
      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="Chains"></span><span class="frg-rt-meta"><span class="frg-ws-item-meta" data-count></span><button type="button" class="frg-ws-mini" data-act="reload" data-t="Reload"></button></span></div>' +
      '<div class="frg-rt-listwrap"><div class="frg-ws-list frg-rt-chains"></div><div class="frg-ws-note frg-rt-listnote"></div></div>' +
      '<div class="frg-rt-status"></div>' +
      '<div class="frg-ws-prog"></div>' +
      `<div class="frg-rt-acts"><button type="button" class="frg-ws-act is-primary" data-act="run">${rtIcon('retarget')}<span data-t="Retarget"></span></button>` +
      `<button type="button" class="frg-ws-act" data-act="batch">${rtIcon('files')}<span data-t="Batch"></span></button>` +
      `<button type="button" class="frg-ws-toggle" data-act="ghost" aria-pressed="false">${rtIcon('ghost')}<span data-t="Source ghost"></span></button></div>` +
      '</div>');
    this.libSel = q(this.pop, '.frg-rt-lib');
    this.clipSel = q(this.pop, '.frg-rt-clip');
    enhanceSelect(this.libSel, { search: t('Search') });
    enhanceSelect(this.clipSel, { search: t('Search') });
    (document.getElementById('overlay-root') ?? document.body).appendChild(this.pop);
    this.fileName = q(this.pop, '.frg-rt-fname');
    this.name = q(this.pop, '.frg-rt-name');
    this.scale = q(this.pop, '.frg-rt-num');
    this.list = q(this.pop, '.frg-rt-chains');
    this.note = q(this.pop, '.frg-rt-listnote');
    this.count = q(this.pop, '[data-count]');
    this.status = q(this.pop, '.frg-rt-status');
    this.prog = q(this.pop, '.frg-ws-prog');
    this.run = q(this.pop, '[data-act="run"]');
    this.batch = q(this.pop, '[data-act="batch"]');
    this.ghost = q(this.pop, '[data-act="ghost"]');
    this.reload = q(this.pop, '[data-act="reload"]');
    this.pop.querySelectorAll<HTMLElement>('[data-seg]').forEach((s) => this.segs.set(s.dataset.seg ?? '', Array.from(s.querySelectorAll<HTMLButtonElement>('.frg-ws-segbtn'))));

    anchor.addEventListener('click', () => (this.pop.hidden ? this.open() : this.close()));
    q(this.pop, '[data-act="close"]').addEventListener('click', () => this.close());
    q(this.pop, '[data-act="file"]').addEventListener('click', () => { void ctl.chooseFile(); });
    this.run.addEventListener('click', () => { void ctl.run(); });
    this.batch.addEventListener('click', () => { void ctl.batch(); });
    this.ghost.addEventListener('click', () => ctl.setGhost(!ctl.ghostOn));
    this.reload.addEventListener('click', () => { void ctl.refreshChains(); });
    this.libSel.addEventListener('change', () => ctl.setLibrary(Number(this.libSel.value)));
    this.clipSel.addEventListener('change', () => ctl.setClip(Number(this.clipSel.value)));
    this.name.addEventListener('input', () => ctl.setName(this.name.value));
    this.scale.addEventListener('change', () => {
      const v = this.scale.valueAsNumber;
      if (Number.isFinite(v) && v > 0) { this.scaleValue = v; ctl.setOption('scale', v); }
    });
    for (const [attr, buttons] of this.segs) {
      for (const b of buttons) b.addEventListener('click', () => this.pick(attr, b.dataset.v ?? ''));
    }
    this.pop.querySelectorAll<HTMLInputElement>('[data-sf]').forEach((n) => {
      this.strideIn.set(n.dataset.sf ?? '', n);
      n.addEventListener('change', () => {
        const v = n.valueAsNumber;
        if (Number.isFinite(v)) ctl.setStride({ [n.dataset.sf ?? '']: v });
        else this.paint();
      });
    });
    this.groundIn = q(this.pop, '[data-gv]');
    this.handsIn = q(this.pop, '[data-ha]');
    this.groundIn.addEventListener('change', () => {
      const v = this.groundIn.valueAsNumber;
      if (Number.isFinite(v) && v >= 0) ctl.setOption('ground_value', Math.min(30, v));
      this.paint();
    });
    this.handsIn.addEventListener('change', () => {
      const v = this.handsIn.valueAsNumber;
      if (Number.isFinite(v)) ctl.setOption('hands_alpha', Math.min(1, Math.max(0, v)));
      this.paint();
    });
    this.pop.querySelectorAll<HTMLInputElement>('[data-grp]').forEach((n) => {
      this.groupIn.set(`${n.dataset.grp}.${n.dataset.fid}`, n);
      n.addEventListener('change', () => {
        const v = n.valueAsNumber;
        const lo = Number(n.min);
        const hi = Number(n.max);
        if (Number.isFinite(v)) {
          const patch = { [n.dataset.fid ?? '']: Math.min(hi, Math.max(lo, v)) };
          if (n.dataset.grp === 'orient') ctl.setOrient(patch); else ctl.setPelvis(patch);
        }
        this.paint();
      });
    });
    this.travel = q(this.pop, '[data-act="travel"]');
    this.travel.addEventListener('click', () => ctl.setStride({ travel: !(ctl.options.stride?.travel ?? true) }));
    this.list.addEventListener('click', (e) => {
      const b = (e.target as HTMLElement).closest<HTMLElement>('[data-act]');
      const row = b?.closest<HTMLElement>('.frg-rt-row');
      const chain = row ? ctl.chains.find((c) => c.name === row.dataset.key) : undefined;
      if (!chain || !b) return;
      if (b.dataset.act === 'toggle') void ctl.setChain(chain, { enabled: !chain.enabled });
      else if (b.dataset.act === 'reset') void ctl.setChain(chain, { reset: true });
    });
    this.list.addEventListener('change', (e) => {
      const s = e.target as HTMLSelectElement;
      const row = s.closest<HTMLElement>('.frg-rt-row');
      const chain = row ? ctl.chains.find((c) => c.name === row.dataset.key) : undefined;
      if (!chain || !s.dataset.end) return;
      void ctl.setChain(chain, s.dataset.end === 'start' ? { start: s.value } : { end: s.value });
    });
    this.pop.addEventListener('keydown', (e) => { if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); this.close(); this.anchor.focus(); } });
    document.addEventListener('keydown', (e) => {
      if (e.key === 'Escape' && !this.pop.hidden && !e.defaultPrevented && !anyDialogOpen()) this.close();
    });
    window.addEventListener('resize', () => { if (!this.pop.hidden) this.place(); });

    ctl.onChange(() => this.paint());
    onLanguage(() => { this.paintLabels(); this.libKey = ''; this.clipKey = ''; this.paint(); });
    this.paintLabels();
    this.paint();
  }

  get isOpen(): boolean { return !this.pop.hidden; }

  private pick(attr: string, value: string): void {
    const c = this.ctl;
    if (attr === 'kind') c.setKind(value as 'library' | 'clip' | 'file');
    else if (attr === 'feet') c.setOption('feet', value === 'off' ? 'off' : 'plant');
    else if (attr === 'root_motion') c.setOption('root_motion', value === 'in_place' || value === 'extract' ? value : 'keep');
    else if (attr === 'pose') c.setOption('pose', value === 't' || value === 'a' ? value : 'auto');
    else if (attr === 'scale') c.setOption('scale', value === 'value' ? this.scaleValue : 'auto');
    else if (attr === 'contact') c.setOption('contact', value === 'hysteresis' || value === 'animal' ? value : 'basic');
    else if (attr === 'ground') c.setOption('ground', value === 'auto' || value === 'value' ? value : 'default');
    else if (attr === 'hands') c.setOption('hands', value === 'ik' ? 'ik' : 'off');
    else if (attr === 'orient_on') c.setOrient(value === 'on' ? {} : null);
    else if (attr === 'pelvis_on') c.setPelvis(value === 'on' ? {} : null);
    else if (attr === 'twist') c.setOption('twist', value === 'off' ? 'off' : 'auto');
    else if (attr === 'quadruped') c.setOption('quadruped', value === 'off' ? 'off' : 'auto');
    else if (attr === 'stride_on') c.setStride(value === 'on' ? {} : null);
  }

  private place(): void {
    const r = this.anchor.getBoundingClientRect();
    const h = this.pop.offsetHeight;
    const w = this.pop.offsetWidth;
    this.pop.style.left = `${Math.round(Math.max(4, Math.min(r.right - w, window.innerWidth - w - 4)))}px`;
    this.pop.style.top = `${Math.round(Math.max(4, r.top - 4 - h))}px`;
  }

  open(): void {
    this.anchor.setAttribute('aria-expanded', 'true');
    setClass(this.anchor, 'is-on', true);
    setHidden(this.pop, false);
    this.place();
    void this.ctl.open();
  }

  close(): void {
    setHidden(this.pop, true);
    this.anchor.setAttribute('aria-expanded', 'false');
    setClass(this.anchor, 'is-on', false);
  }

  private paintLabels(): void {
    applyLabels(this.pop);
    this.name.placeholder = t('Name for the new clip (optional)');
    this.name.setAttribute('aria-label', t('Name'));
    this.pop.setAttribute('aria-label', t('Retarget'));
    setTitle(q(this.pop, '[data-act="close"]'), t('Close'));
    setTitle(this.ghost, t('Draw the source clip as a line skeleton for comparison'));
    setTitle(this.batch, t('Retarget several animation files'));
  }

  private fill(select: HTMLSelectElement, labels: string[], values: string[]): void {
    while (select.options.length > labels.length) select.remove(select.options.length - 1);
    while (select.options.length < labels.length) select.add(new Option('', ''));
    labels.forEach((text, i) => {
      const o = select.options[i];
      if (!o) return;
      const v = values[i] ?? '';
      if (o.value !== v) o.value = v;
      if (o.textContent !== text) o.textContent = text;
    });
  }

  private paint(): void {
    const c = this.ctl;
    const busy = c.busy;
    const kind = c.kind;
    const buttons = this.segs.get('kind') ?? [];
    for (const b of buttons) { setClass(b, 'is-on', b.dataset.v === kind); b.setAttribute('aria-pressed', b.dataset.v === kind ? 'true' : 'false'); setDisabled(b, busy); }
    const o = c.options;
    const marks: Array<[string, string, string | null]> = [
      ['feet', o.feet, null], ['root_motion', o.root_motion, null], ['pose', o.pose, null], ['scale', o.scale === 'auto' ? 'auto' : 'value', null],
      ['contact', o.contact, 'contact'], ['twist', o.twist, 'twist'], ['quadruped', o.quadruped, 'quadruped'], ['stride_on', o.stride ? 'on' : 'off', 'stride'],
      ['ground', o.ground, 'ground_speed'], ['hands', o.hands, 'hands'], ['orient_on', o.orient ? 'on' : 'off', 'orient_warp'], ['pelvis_on', o.pelvis ? 'on' : 'off', 'pelvis'],
    ];
    for (const [attr, value, key] of marks) {
      const gone = key !== null && !c.supports(key);
      for (const b of this.segs.get(attr) ?? []) {
        setClass(b, 'is-on', b.dataset.v === value);
        b.setAttribute('aria-pressed', b.dataset.v === value ? 'true' : 'false');
        setDisabled(b, busy || gone);
        setTitle(b, gone ? t('Not available in this engine') : '');
      }
    }
    const stride = o.stride;
    const strideOff = busy || !stride || !c.supports('stride');
    for (const f of STRIDE_FIELDS) {
      const n = this.strideIn.get(f.id);
      if (!n) continue;
      setValue(n, String(Math.round((stride?.[f.id] ?? { forwards: 1, splay: 1, sideways: 0, alpha: 1 }[f.id]) * 100) / 100));
      setDisabled(n, strideOff);
    }
    setValue(this.groundIn, String(o.ground_value));
    setDisabled(this.groundIn, busy || o.ground !== 'value' || !c.supports('ground_speed'));
    setValue(this.handsIn, String(Math.round(o.hands_alpha * 100) / 100));
    setDisabled(this.handsIn, busy || o.hands !== 'ik' || !c.supports('hands_alpha'));
    for (const [key, n] of this.groupIn) {
      const [grp, id] = key.split('.');
      const cur = (grp === 'orient' ? o.orient ?? ORIENT_DEFAULT : o.pelvis ?? PELVIS_DEFAULT) as unknown as Record<string, number>;
      setValue(n, String(Math.round((cur[id ?? ''] ?? 0) * 100) / 100));
      setDisabled(n, busy || !(grp === 'orient' ? o.orient && c.supports('orient_warp') : o.pelvis && c.supports('pelvis')));
    }
    const travelOn = stride?.travel ?? true;
    setClass(this.travel, 'is-on', travelOn && !!stride);
    this.travel.setAttribute('aria-pressed', travelOn && !!stride ? 'true' : 'false');
    setDisabled(this.travel, strideOff);
    if (typeof c.options.scale === 'number') this.scaleValue = c.options.scale;
    setValue(this.scale, String(this.scaleValue));
    setDisabled(this.scale, busy || c.options.scale === 'auto');

    const libItems = c.library.map((x) => x.name);
    const libLabels = libItems.length ? libItems : [c.libraryState === 'done' ? t('No bundled clips found') : t('Loading')];
    const libKey = `${libLabels.join('\n')}|${libItems.length}`;
    if (libKey !== this.libKey) { this.libKey = libKey; this.fill(this.libSel, libLabels, libLabels.map((_, i) => String(i))); }
    if (libItems.length && this.libSel.value !== String(c.libIndex)) this.libSel.value = String(c.libIndex);
    const clipItems = c.clips.map((x) => x.name);
    const clipLabels = clipItems.length ? clipItems : [t('No clips yet')];
    const clipKey = `${clipLabels.join('\n')}|${clipItems.length}`;
    if (clipKey !== this.clipKey) { this.clipKey = clipKey; this.fill(this.clipSel, clipLabels, clipLabels.map((_, i) => String(i))); }
    if (clipItems.length && this.clipSel.value !== String(c.clipIndex)) this.clipSel.value = String(c.clipIndex);
    setDisabled(this.libSel, busy || libItems.length === 0);
    setDisabled(this.clipSel, busy || clipItems.length === 0);
    setClass(this.libSel, 'is-gone', kind !== 'library');
    setClass(this.libSel.nextElementSibling, 'is-gone', kind !== 'library');
    setClass(this.clipSel, 'is-gone', kind !== 'clip');
    setClass(this.clipSel.nextElementSibling, 'is-gone', kind !== 'clip');
    setClass(q(this.pop, '.frg-rt-file'), 'is-gone', kind !== 'file');
    setText(this.fileName, c.fileLabel());
    setClass(this.fileName, 'is-empty', c.filePath === null);
    setDisabled(q(this.pop, '[data-act="file"]'), busy);
    setDisabled(this.name, busy);

    this.paintChains(busy);

    const reason = c.hint();
    setDisabled(this.run, busy || reason !== '');
    setTitle(this.run, reason);
    setDisabled(this.batch, busy || !c.hasDoc || !c.has('anim.retarget.batch'));
    setDisabled(this.ghost, busy || c.ghostSource === null);
    setClass(this.ghost, 'is-on', c.ghostOn);
    this.ghost.setAttribute('aria-pressed', c.ghostOn ? 'true' : 'false');
    setClass(this.prog, 'is-run', busy);
    setText(this.status, c.status || reason);
    setClass(this.status, 'is-error', c.failed);
  }

  private paintChains(busy: boolean): void {
    const c = this.ctl;
    const jointKey = c.joints.join('\n');
    const rebuild = jointKey !== this.jointKey;
    this.jointKey = jointKey;
    patchList<ChainRow>(this.list, c.chains, {
      key: (r) => r.name,
      create: () => el(
        '<div class="frg-ws-item frg-rt-row"><button type="button" class="frg-ws-toggle is-icon" data-act="toggle">' + rtIcon('check', 12) + '</button>' +
        '<span class="frg-ws-item-main"></span>' +
        '<select class="cv-input frg-rt-j" data-native data-end="start"></select><select class="cv-input frg-rt-j" data-native data-end="end"></select>' +
        `<button type="button" class="frg-ws-mini frg-rt-reset" data-act="reset">${rtIcon('reset', 12)}</button></div>`),
      update: (node, r) => {
        setText(q(node, '.frg-ws-item-main'), r.name);
        setTitle(node, r.source.length ? `${t('Source')}: ${r.source.join(', ')}` : '');
        const toggle = q<HTMLButtonElement>(node, '[data-act="toggle"]');
        setClass(toggle, 'is-on', r.enabled);
        toggle.setAttribute('aria-pressed', r.enabled ? 'true' : 'false');
        setDisabled(toggle, busy);
        const reset = q<HTMLButtonElement>(node, '[data-act="reset"]');
        reset.style.visibility = r.edited ? 'visible' : 'hidden';
        setDisabled(reset, busy || !r.edited);
        setTitle(reset, t('Reset to the automatic mapping'));
        const selects = node.querySelectorAll<HTMLSelectElement>('select');
        const wanted = [r.target[0] ?? '', r.target[r.target.length - 1] ?? ''];
        selects.forEach((s, i) => {
          if (rebuild || s.options.length !== c.joints.length + 1) this.fill(s, ['', ...c.joints], ['', ...c.joints]);
          setValue(s, wanted[i] ?? '');
          setDisabled(s, busy || !r.enabled);
        });
      },
    });
    setText(this.count, c.chains.length ? String(c.chains.length) : '');
    setHidden(this.note, c.chains.length > 0);
    setText(this.note, c.chainsNote);
    setDisabled(this.reload, busy || !c.hasDoc);
  }
}
