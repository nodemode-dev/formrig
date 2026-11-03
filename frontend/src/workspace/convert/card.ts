import { q, setClass, setDisabled, setText, setTitle, setValue } from '../../ui/dom';
import { onLanguage, t } from '../../ui/i18n';
import { applyLabels } from '../skin/labels';
import type { ConvertController } from './controller';
import { conventionLabel, TABLE_LABEL, TARGETS, TARGET_LABEL, type Target } from './types';

const dash = '-';

export class ConvertCard {
  private readonly title: HTMLElement;
  private readonly badge: HTMLElement;
  private readonly conv: HTMLElement;
  private readonly conf: HTMLElement;
  private readonly table: HTMLElement;
  private readonly mapped: HTMLElement;
  private readonly unmapped: HTMLElement;
  private readonly keepBtn: HTMLButtonElement;
  private readonly renameBtn: HTMLButtonElement;
  private readonly targetSel: HTMLSelectElement;
  private readonly status: HTMLElement;

  constructor(host: HTMLElement, private readonly ctrl: ConvertController) {
    host.insertAdjacentHTML('beforeend',
      '<div class="frg-ws-block frg-cvt">' +
      '<div class="frg-cvt-head"><span class="frg-cvt-title"></span><span class="frg-cvt-badge"></span></div>' +
      '<div class="frg-ws-kv"><span class="frg-ws-k" data-t="Convention"></span><span class="frg-ws-v" data-conv>-</span></div>' +
      '<div class="frg-ws-kv"><span class="frg-ws-k" data-t="Name table"></span><span class="frg-ws-v" data-table>-</span></div>' +
      '<div class="frg-ws-kv"><span class="frg-ws-k" data-t="Joints"></span><span class="frg-ws-v" data-conf>-</span></div>' +
      '<div class="frg-ws-kv"><span class="frg-ws-k" data-t="Mapped joints"></span><span class="frg-ws-v" data-mapped>-</span></div>' +
      '<div class="frg-ws-kv"><span class="frg-ws-k" data-t="Unmapped joints"></span><span class="frg-ws-v" data-unmapped>-</span></div>' +
      '<button type="button" class="frg-ws-act frg-ws-wide is-primary" data-act="keep"><span data-t="Keep names"></span></button>' +
      '<div class="frg-cvt-pick"><button type="button" class="frg-ws-act" data-act="rename"><span data-t="Rename to"></span></button>' +
      `<select class="cv-input frg-ws-sel" data-native data-target aria-label="Rename to">${TARGETS.map((x) => `<option value="${x}"></option>`).join('')}</select></div>` +
      '<div class="frg-cvt-status"></div>' +
      '</div>');
    this.title = q(host, '.frg-cvt-title');
    this.badge = q(host, '.frg-cvt-badge');
    this.conv = q(host, '[data-conv]');
    this.conf = q(host, '[data-conf]');
    this.table = q(host, '[data-table]');
    this.mapped = q(host, '[data-mapped]');
    this.unmapped = q(host, '[data-unmapped]');
    this.keepBtn = q(host, '[data-act="keep"]');
    this.renameBtn = q(host, '[data-act="rename"]');
    this.targetSel = q(host, '[data-target]');
    this.status = q(host, '.frg-cvt-status');

    this.keepBtn.addEventListener('click', () => { void ctrl.keepNames(); });
    this.renameBtn.addEventListener('click', () => { void ctrl.renameTo(); });
    this.targetSel.addEventListener('change', () => ctrl.setTarget(this.targetSel.value as Target));
    ctrl.onChange(() => this.paint());
    onLanguage(() => { applyLabels(host); this.paint(); });
    applyLabels(host);
    this.paint();
  }

  private paint(): void {
    const c = this.ctrl;
    const d = c.detection;
    const found = !!d && d.found;
    const total = c.joints.length;
    const mapped = c.mappedCount;
    const busy = c.working > 0;
    setText(this.title, found ? t('Rig found') : t('No existing rig'));
    setText(this.badge, found && d.confidence !== null ? `${Math.round(d.confidence * 100)}%` : '');
    setClass(this.badge, 'is-found', found);
    setText(this.conv, found ? d.label || conventionLabel(d.convention) : dash);
    setText(this.table, found && d.table ? t(TABLE_LABEL[d.table] ?? d.table) : dash);
    setClass(this.table, 'is-warn', found && (d.table === 'recalled' || d.table === 'verified_core'));
    setTitle(this.table, found && d.table ? t(TABLE_LABEL[d.table] ?? d.table) : '');
    setText(this.conf, total ? String(total) : dash);
    setText(this.mapped, found ? `${mapped} / ${total}` : dash);
    setText(this.unmapped, found ? String(Math.max(0, total - mapped)) : dash);
    setClass(this.unmapped, 'is-warn', found && total - mapped > 0);
    Array.from(this.targetSel.options).forEach((o) => setText(o, t(TARGET_LABEL[o.value as Target] ?? o.value)));
    setValue(this.targetSel, c.target);
    setDisabled(this.keepBtn, busy || !found);
    setDisabled(this.renameBtn, busy || !found);
    setDisabled(this.targetSel, busy || !found);
    setText(this.status, c.note || this.hint());
  }

  private hint(): string {
    const c = this.ctrl;
    if (c.available === false) return t('Convert commands are not in this engine build');
    if (!c.hasSkeleton) return t('This document has no skeleton');
    if (!c.detection) return t('Looking for a known rig');
    if (!c.detection.found) return t('No known rig convention matched');
    return t('Keep names stores the map; Rename changes the joint names');
  }
}
