import { el, patchList, q, setClass, setDisabled, setHidden, setText, setTitle } from '../ui/dom';
import { icon } from '../ui/icons';
import { onLanguage, t, tn } from '../ui/i18n';
import { markerState, type RigController } from './rig';
import { markerLabel } from './limbs/labels';
import type { CheckIssue, RigMarker } from './types';

const CHECK_KEYS = ['Height', 'Units', 'Facing', 'Up', 'Pose', 'Symmetry', 'Components', 'Open edges', 'Non-manifold', 'Degenerate'] as const;
const dash = '-';

export class CheckPane {
  private readonly vals = new Map<string, HTMLElement>();
  private readonly issues: HTMLElement;
  private readonly comps: HTMLElement;
  private readonly ok: HTMLElement;
  private readonly rerun: HTMLButtonElement;

  constructor(root: HTMLElement, private readonly rig: RigController) {
    root.insertAdjacentHTML('beforeend',
      '<div class="frg-ws-block frg-ws-checkkv"></div>' +
      '<div data-host="units"></div>' +
      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-h="issues"></span><button type="button" class="frg-ws-mini" data-act="recheck"></button></div>' +
      '<div class="frg-ws-list frg-ws-issues"></div>' +
      '<div class="frg-ws-note frg-ws-ok"></div>' +
      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-h="components"></span></div>' +
      '<div class="frg-ws-list frg-ws-comps"></div>');
    const kv = q(root, '.frg-ws-checkkv');
    for (const k of CHECK_KEYS) {
      const row = el(`<div class="frg-ws-kv"><span class="frg-ws-k" data-k="${k}"></span><span class="frg-ws-v" data-v></span></div>`);
      kv.appendChild(row);
      this.vals.set(k, q(row, '[data-v]'));
    }
    this.issues = q(root, '.frg-ws-issues');
    this.comps = q(root, '.frg-ws-comps');
    this.ok = q(root, '.frg-ws-ok');
    this.rerun = q(root, '[data-act="recheck"]');
    this.rerun.addEventListener('click', () => { void rig.runCheck(); });
    this.issues.addEventListener('click', (e) => {
      const b = (e.target as HTMLElement).closest<HTMLButtonElement>('[data-fix]');
      if (b?.dataset.fix) void rig.fix(b.dataset.fix);
    });
    this.labels(root);
    this.paint();
    onLanguage(() => { this.labels(root); this.paint(); });
    rig.onChange(() => this.paint());
  }

  private labels(root: HTMLElement): void {
    for (const k of CHECK_KEYS) setText(root.querySelector(`[data-k="${k}"]`), t(k));
    setText(q(root, '[data-h="issues"]'), t('Issues'));
    setText(q(root, '[data-h="components"]'), t('Components'));
    setText(this.rerun, t('Re-check'));
  }

  paint(): void {
    const c = this.rig.check;
    const set = (k: string, v: string): void => setText(this.vals.get(k) ?? null, v);
    set('Height', c ? `${c.height_m.toFixed(3)} m` : dash);
    set('Units', c ? c.unit_hint : dash);
    set('Facing', c ? c.facing : dash);
    set('Up', c ? c.up.toUpperCase() : dash);
    set('Pose', c ? (c.arm_angle_deg === null ? c.pose : `${c.pose} · ${Math.round(c.arm_angle_deg)}°`) : dash);
    set('Symmetry', c ? `${c.symmetry.axis.toUpperCase()} · ${(c.symmetry.error * 100).toFixed(2)} cm` : dash);
    set('Components', c ? String(c.components.length) : dash);
    set('Open edges', c ? String(c.open_edges) : dash);
    set('Non-manifold', c ? String(c.non_manifold_edges) : dash);
    set('Degenerate', c ? String(c.degenerate) : dash);
    setDisabled(this.rerun, !this.rig.hasMesh || this.rig.busy);

    const issues = c?.issues ?? [];
    patchList(this.issues, issues, {
      key: (i) => i.code,
      create: () => el(`<div class="frg-ws-item is-issue">${icon('warning', 14)}<span class="frg-ws-item-main"></span><button type="button" class="frg-ws-mini is-fix"></button></div>`),
      update: (node, i: CheckIssue) => {
        setText(q(node, '.frg-ws-item-main'), i.message);
        const b = q<HTMLButtonElement>(node, '.is-fix');
        setHidden(b, !i.fix);
        if (i.fix) { b.dataset.fix = i.fix; setText(b, t('Fix')); setDisabled(b, this.rig.busy); }
      },
    });
    setHidden(this.issues, issues.length === 0);
    setHidden(this.ok, issues.length !== 0);
    setText(this.ok, !this.rig.hasMesh ? t('Import a character to check it') : c ? t('No issues found') : t('Checking'));

    patchList(this.comps, c?.components ?? [], {
      key: (x) => String(x.index),
      create: () => el('<div class="frg-ws-item"><span class="frg-ws-item-main"></span><span class="frg-ws-item-meta"></span></div>'),
      update: (node, x) => {
        setText(q(node, '.frg-ws-item-main'), `${x.mesh || t('Mesh')} · ${x.kind}`);
        setText(q(node, '.frg-ws-item-meta'), `${tn(x.vertices, '{n} vertex', '{n} vertices')}${x.closed ? '' : ` · ${t('open')}`}`);
      },
    });
  }
}

export class MarkersPane {
  private readonly list: HTMLElement;
  private readonly mirror: HTMLButtonElement;
  private readonly left: HTMLButtonElement;
  private readonly right: HTMLButtonElement;
  private readonly clear: HTMLButtonElement;
  private readonly snap: HTMLButtonElement;
  private readonly note: HTMLElement;

  constructor(root: HTMLElement, private readonly rig: RigController) {
    root.insertAdjacentHTML('beforeend',
      '<div class="frg-ws-actions">' +
      '<button type="button" class="frg-ws-mini" data-act="mirror" aria-pressed="true"></button>' +
      '<button type="button" class="frg-ws-mini" data-act="sym-left"></button>' +
      '<button type="button" class="frg-ws-mini" data-act="sym-right"></button>' +
      '<button type="button" class="frg-ws-mini" data-act="snap"></button>' +
      '<button type="button" class="frg-ws-mini" data-act="clear"></button></div>' +
      '<div class="frg-ws-list frg-ws-markers" role="listbox"></div>' +
      '<div class="frg-ws-note frg-ws-markers-note"></div>');
    this.list = q(root, '.frg-ws-markers');
    this.note = q(root, '.frg-ws-markers-note');
    this.mirror = q(root, '[data-act="mirror"]');
    this.left = q(root, '[data-act="sym-left"]');
    this.right = q(root, '[data-act="sym-right"]');
    this.clear = q(root, '[data-act="clear"]');
    this.snap = q(root, '[data-act="snap"]');
    this.snap.addEventListener('click', () => { if (rig.active) void rig.snapMarker(rig.active); });
    this.mirror.addEventListener('click', () => rig.toggleMirror());
    this.left.addEventListener('click', () => { void rig.symmetrize('left'); });
    this.right.addEventListener('click', () => { void rig.symmetrize('right'); });
    this.clear.addEventListener('click', () => { if (rig.active) void rig.placeMarker(rig.active, null); });
    this.list.addEventListener('click', (e) => {
      const node = (e.target as HTMLElement).closest<HTMLElement>('.frg-ws-item');
      const id = node?.dataset.key;
      if (!id) return;
      if ((e.target as HTMLElement).closest('[data-skip]')) {
        const m = rig.markers.find((x) => x.id === id);
        if (m) void rig.skipMarker(id, !m.skip);
        return;
      }
      rig.setActive(id === rig.active ? null : id);
    });
    this.labels();
    this.paint();
    onLanguage(() => { this.labels(); this.paint(); });
    rig.onChange(() => this.paint());
  }

  private labels(): void {
    setText(this.left, t('Left to right'));
    setText(this.right, t('Right to left'));
    setText(this.clear, t('Clear'));
    setText(this.snap, t('Snap to centre'));
  }

  private stateText(m: RigMarker): string {
    const s = markerState(m);
    if (s === 'skipped') return t('Skipped');
    if (s === 'missing') return t('Missing');
    if (s === 'optional') return t('Unplaced');
    if (s === 'user') return t('Placed');
    const c = this.rig.confidence[m.id];
    return c === undefined ? t('Guessed') : `${Math.round(c * 100)}%`;
  }

  paint(): void {
    const rig = this.rig;
    setText(this.mirror, `${t('Mirror')} (M) · ${rig.mirror ? t('On') : t('Off')}`);
    setClass(this.mirror, 'is-on', rig.mirror);
    this.mirror.setAttribute('aria-pressed', rig.mirror ? 'true' : 'false');
    const markers = rig.markers;
    const lock = markers.length === 0 || rig.busy;
    setDisabled(this.left, lock);
    setDisabled(this.right, lock);
    setDisabled(this.clear, lock || rig.active === null);
    const cur = markers.find((x) => x.id === rig.active);
    setDisabled(this.snap, lock || !cur || !cur.position || !!cur.skip || !!cur.mirror);
    patchList(this.list, markers, {
      key: (m) => m.id,
      create: () => el('<div class="frg-ws-item frg-ws-marker" role="option"><span class="frg-ws-dot"></span><span class="frg-ws-item-main"></span><span class="frg-ws-item-meta"></span><button type="button" class="frg-ws-mini frg-ws-skip" data-skip></button></div>'),
      update: (node, m) => {
        const s = markerState(m);
        node.dataset.state = s;
        setText(q(node, '.frg-ws-item-main'), markerLabel(m));
        setText(q(node, '.frg-ws-item-meta'), this.stateText(m));
        const sk = q<HTMLButtonElement>(node, '[data-skip]');
        setText(sk, m.skip ? t('Use') : t('Skip'));
        setClass(sk, 'is-on', !!m.skip);
        setDisabled(sk, rig.busy);
        setClass(node, 'is-selected', m.id === rig.active);
        node.setAttribute('aria-selected', m.id === rig.active ? 'true' : 'false');
        setTitle(node, m.required ? t('Required') : '');
      },
    });
    setHidden(this.list, markers.length === 0);
    setHidden(this.note, markers.length !== 0);
    setText(this.note, rig.hasMesh ? t('Choose a template to create markers') : t('Import a character first'));
  }
}
