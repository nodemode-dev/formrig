import { el, patchList, q, setClass, setDisabled, setHidden, setText, setTitle, setValue } from '../../ui/dom';
import { icon } from '../../ui/icons';
import { onLanguage, t } from '../../ui/i18n';
import { applyLabels } from '../skin/labels';
import type { ConvertController } from './controller';

interface Row { index: number; name: string; canonical: string; confidence: number | null; extra: boolean }

export class MapPane {
  private readonly fold: HTMLButtonElement;
  private readonly chev: HTMLElement;
  private readonly count: HTMLElement;
  private readonly body: HTMLElement;
  private readonly onlyBtn: HTMLButtonElement;
  private readonly clearBtn: HTMLButtonElement;
  private readonly list: HTMLElement;
  private readonly note: HTMLElement;
  private chevState = '';

  constructor(host: HTMLElement, private readonly ctrl: ConvertController, private readonly onSelect: (index: number) => void) {
    host.insertAdjacentHTML('beforeend',
      '<div class="frg-cvm">' +
      '<div class="frg-cvm-head"><button type="button" class="frg-cvm-fold" aria-expanded="false"><span class="frg-cvm-chev"></span><span data-t="Joint map"></span></button><span class="frg-ws-item-meta frg-cvm-count"></span></div>' +
      '<div class="frg-cvm-body" hidden>' +
      '<div class="frg-ws-pair"><button type="button" class="frg-ws-toggle frg-cvm-grow" data-act="only" aria-pressed="false"><span data-t="Unmapped only"></span></button>' +
      '<button type="button" class="frg-ws-act frg-cvm-grow" data-act="clear"><span data-t="Reset map"></span></button></div>' +
      '<div class="frg-cvm-wrap"><div class="frg-ws-list frg-cvm-list"></div><div class="frg-ws-note frg-cvm-note"></div></div>' +
      '</div></div>');
    this.fold = q(host, '.frg-cvm-fold');
    this.chev = q(host, '.frg-cvm-chev');
    this.count = q(host, '.frg-cvm-count');
    this.body = q(host, '.frg-cvm-body');
    this.onlyBtn = q(host, '[data-act="only"]');
    this.clearBtn = q(host, '[data-act="clear"]');
    this.list = q(host, '.frg-cvm-list');
    this.note = q(host, '.frg-cvm-note');

    this.fold.addEventListener('click', () => ctrl.setOpen(!ctrl.open));
    this.onlyBtn.addEventListener('click', () => ctrl.setUnmappedOnly(!ctrl.unmappedOnly));
    this.clearBtn.addEventListener('click', () => { void ctrl.clearMap(); });
    this.list.addEventListener('change', (e) => {
      const sel = e.target as HTMLSelectElement;
      const name = sel.closest<HTMLElement>('.frg-ws-item')?.dataset.key;
      if (name !== undefined && sel.matches('select')) void ctrl.setMap(name, sel.value);
    });
    this.list.addEventListener('click', (e) => {
      if ((e.target as HTMLElement).closest('select')) return;
      const index = (e.target as HTMLElement).closest<HTMLElement>('.frg-ws-item')?.dataset.index;
      if (index !== undefined) this.onSelect(Number(index));
    });
    ctrl.onChange(() => this.paint());
    onLanguage(() => { applyLabels(host); this.paint(); });
    applyLabels(host);
    this.paint();
  }

  private rows(): Row[] {
    const d = this.ctrl.detection;
    return this.ctrl.joints.map((j) => {
      const e = d?.map.get(j.name);
      return { index: j.index, name: j.name, canonical: e?.canonical ?? '', confidence: e?.confidence ?? null, extra: !e && !!d?.extras.has(j.name) };
    });
  }

  private fillOptions(sel: HTMLSelectElement, names: string[], key: string): void {
    if (sel.dataset.opts === key) return;
    sel.dataset.opts = key;
    const keep = sel.value;
    const frag = document.createDocumentFragment();
    const none = document.createElement('option');
    none.value = '';
    none.textContent = t('Unmapped');
    frag.appendChild(none);
    for (const n of names) {
      const o = document.createElement('option');
      o.value = n;
      o.textContent = n;
      frag.appendChild(o);
    }
    sel.replaceChildren(frag);
    sel.value = keep;
  }

  private paint(): void {
    const c = this.ctrl;
    const d = c.detection;
    const all = this.rows();
    const mapped = all.filter((r) => r.canonical !== '').length;
    const names = d?.canonical ?? [];
    const key = `${t('Unmapped')}|${names.join(',')}`;
    const shown = c.unmappedOnly ? all.filter((r) => r.canonical === '') : all;
    const busy = c.working > 0;

    if (this.chevState !== (c.open ? 'open' : 'closed')) {
      this.chevState = c.open ? 'open' : 'closed';
      this.chev.innerHTML = icon(c.open ? 'chevronDown' : 'chevronRight', 12);
    }
    this.fold.setAttribute('aria-expanded', c.open ? 'true' : 'false');
    setHidden(this.body, !c.open);
    setText(this.count, all.length && d ? `${mapped} / ${all.length}` : '');
    setClass(this.count, 'is-warn', !!d && all.length > mapped);
    setClass(this.onlyBtn, 'is-on', c.unmappedOnly);
    this.onlyBtn.setAttribute('aria-pressed', c.unmappedOnly ? 'true' : 'false');
    setDisabled(this.onlyBtn, !d);
    setDisabled(this.clearBtn, busy || !d || mapped === 0);

    if (c.open) {
      patchList(this.list, d ? shown : [], {
        key: (r) => r.name,
        create: () => el('<div class="frg-ws-item frg-cvm-row"><span class="frg-ws-item-main"></span><span class="frg-ws-item-meta"></span><select class="cv-input frg-ws-sel frg-cvm-sel" data-native aria-label="Canonical"></select></div>'),
        update: (node, r) => {
          node.dataset.index = String(r.index);
          setClass(node, 'is-unmapped', r.canonical === '' && !r.extra);
          setText(q(node, '.frg-ws-item-main'), r.name.replace(/^[^:]*:/, ''));
          setTitle(node, r.name);
          setText(q(node, '.frg-ws-item-meta'), r.canonical === '' ? '' : r.confidence !== null ? `${Math.round(r.confidence * 100)}%` : '');
          const sel = q<HTMLSelectElement>(node, 'select');
          const extra = r.canonical !== '' && !names.includes(r.canonical) ? r.canonical : '';
          this.fillOptions(sel, extra ? [...names, extra] : names, `${key}|${extra}`);
          setValue(sel, r.canonical);
          setDisabled(sel, busy);
        },
      });
    }
    setHidden(this.note, !!d && shown.length > 0);
    setText(this.note, c.available === false ? t('Convert commands are not in this engine build') : !d ? (c.hasSkeleton ? t('Looking for a known rig') : t('This document has no skeleton')) : t('Every joint is mapped'));
  }
}
