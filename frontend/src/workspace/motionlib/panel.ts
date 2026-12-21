import { anyDialogOpen } from '../../ui/dialogs';
import { enhanceSelect } from '../../ui/dropdown';
import { el, patchList, q, setClass, setDisabled, setHidden, setStyleVar, setText, setTitle, setValue } from '../../ui/dom';
import { onLanguage, t } from '../../ui/i18n';
import { applyLabels } from '../skin/labels';
import type { MotionController } from './controller';
import { mlIcon } from './icons';
import { CATEGORY_LABEL, ROOTS, type LibEntry } from './types';

const seg = (attr: string, items: Array<[string, string]>): string =>
  `<div class="frg-ws-seg" data-seg="${attr}">${items.map(([v, l]) => `<button type="button" class="frg-ws-segbtn" data-v="${v}" data-t="${l}"></button>`).join('')}</div>`;

const secs = (s: number): string => `${s.toFixed(1)} s`;

export class MotionPanel {
  private readonly pop: HTMLElement;
  private readonly cat: HTMLSelectElement;
  private readonly search: HTMLInputElement;
  private readonly list: HTMLElement;
  private readonly note: HTMLElement;
  private readonly more: HTMLButtonElement;
  private readonly addonNote: HTMLElement;
  private readonly install: HTMLButtonElement;
  private readonly remove: HTMLButtonElement;
  private readonly name: HTMLInputElement;
  private readonly stance: HTMLButtonElement;
  private readonly ik: HTMLButtonElement;
  private readonly status: HTMLElement;
  private readonly prog: HTMLElement;
  private readonly run: HTMLButtonElement;
  private readonly idle: HTMLButtonElement;
  private readonly loop: HTMLButtonElement;
  private readonly roots: HTMLButtonElement[];
  private catKey = '';
  private timer = 0;

  constructor(private readonly anchor: HTMLElement, private readonly ctl: MotionController) {
    this.pop = el(
      '<div class="frg-ml" role="dialog" aria-label="Motion library" hidden>' +
      `<div class="frg-ws-head frg-ml-head"><span class="frg-ws-head-l" data-t="Motion library"></span><button type="button" class="frg-ws-mini frg-ml-x" data-act="close" aria-label="Close">${mlIcon('close', 12)}</button></div>` +
      '<div class="frg-ml-addon"><span class="frg-ml-addon-note"></span>' +
      `<button type="button" class="frg-ws-act" data-act="install">${mlIcon('download')}<span data-t="Download"></span></button>` +
      `<button type="button" class="frg-ws-mini" data-act="remove">${mlIcon('trash', 12)}<span data-t="Remove"></span></button></div>` +
      '<div class="frg-ml-filters"><input type="search" class="cv-input frg-ml-q" spellcheck="false" autocomplete="off"><select class="cv-input frg-ml-catsel" aria-label="Category"></select></div>' +
      '<div class="frg-ws-head frg-ml-total"><span class="frg-ws-head-l" data-total></span></div>' +
      '<div class="frg-ml-listwrap"><div class="frg-ws-list frg-ml-list"></div><div class="frg-ws-note frg-ml-note"></div></div>' +
      '<button type="button" class="frg-ws-mini frg-ml-more" data-act="more" data-t="Show more"></button>' +
      '<div class="frg-ml-opts">' +
      `<div class="frg-ws-kv"><span class="frg-ws-k" data-t="Root motion"></span>${seg('root', ROOTS)}</div>` +
      '<div class="frg-ml-toggles"><button type="button" class="frg-ws-toggle" data-act="stance" aria-pressed="false" data-t="Plant feet"></button>' +
      '<button type="button" class="frg-ws-toggle" data-act="ik" aria-pressed="false" data-t="Body IK"></button></div>' +
      '<input type="text" class="cv-input frg-ml-name" spellcheck="false" autocomplete="off"></div>' +
      '<div class="frg-ml-status"></div>' +
      '<div class="frg-ws-prog"></div>' +
      `<div class="frg-ml-acts"><button type="button" class="frg-ws-act is-primary" data-act="run">${mlIcon('retarget')}<span data-t="Retarget"></span></button>` +
      `<button type="button" class="frg-ws-act" data-act="idle">${mlIcon('idle')}<span data-t="Idle"></span></button>` +
      `<button type="button" class="frg-ws-act" data-act="loop">${mlIcon('loop')}<span data-t="Loop"></span></button></div>` +
      '<div class="frg-ml-credit">Microsoft Rocketbox · MIT</div>' +
      '</div>');
    this.cat = q(this.pop, '.frg-ml-catsel');
    enhanceSelect(this.cat);
    (document.getElementById('overlay-root') ?? document.body).appendChild(this.pop);
    this.search = q(this.pop, '.frg-ml-q');
    this.list = q(this.pop, '.frg-ml-list');
    this.note = q(this.pop, '.frg-ml-note');
    this.more = q(this.pop, '[data-act="more"]');
    this.addonNote = q(this.pop, '.frg-ml-addon-note');
    this.install = q(this.pop, '[data-act="install"]');
    this.remove = q(this.pop, '[data-act="remove"]');
    this.name = q(this.pop, '.frg-ml-name');
    this.stance = q(this.pop, '[data-act="stance"]');
    this.ik = q(this.pop, '[data-act="ik"]');
    this.status = q(this.pop, '.frg-ml-status');
    this.prog = q(this.pop, '.frg-ws-prog');
    this.run = q(this.pop, '[data-act="run"]');
    this.idle = q(this.pop, '[data-act="idle"]');
    this.loop = q(this.pop, '[data-act="loop"]');
    this.roots = Array.from(this.pop.querySelectorAll<HTMLButtonElement>('[data-seg="root"] .frg-ws-segbtn'));

    anchor.addEventListener('click', () => (this.pop.hidden ? this.open() : this.close()));
    q(this.pop, '[data-act="close"]').addEventListener('click', () => this.close());
    this.install.addEventListener('click', () => { void ctl.install(); });
    this.remove.addEventListener('click', () => { void ctl.remove(); });
    this.more.addEventListener('click', () => { void ctl.load(true); });
    this.run.addEventListener('click', () => { void ctl.retarget(); });
    this.idle.addEventListener('click', () => { void ctl.idle(); });
    this.loop.addEventListener('click', () => { void ctl.loop(); });
    this.stance.addEventListener('click', () => ctl.setOption('stance', !ctl.options.stance));
    this.ik.addEventListener('click', () => ctl.setOption('bodyIk', !ctl.options.bodyIk));
    this.name.addEventListener('input', () => ctl.setName(this.name.value));
    for (const b of this.roots) b.addEventListener('click', () => ctl.setOption('root', b.dataset.v === 'in_place' ? 'in_place' : 'keep'));
    this.search.addEventListener('input', () => {
      window.clearTimeout(this.timer);
      this.timer = window.setTimeout(() => { void ctl.search(this.search.value, this.cat.value); }, 200);
    });
    this.cat.addEventListener('change', () => { void ctl.search(this.search.value, this.cat.value); });
    this.list.addEventListener('click', (e) => {
      const row = (e.target as HTMLElement).closest<HTMLElement>('.frg-ml-row');
      if (row?.dataset.key) ctl.select(row.dataset.key);
    });
    this.pop.addEventListener('keydown', (e) => { if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); this.close(); this.anchor.focus(); } });
    document.addEventListener('keydown', (e) => {
      if (e.key === 'Escape' && !this.pop.hidden && !e.defaultPrevented && !anyDialogOpen()) this.close();
    });
    window.addEventListener('resize', () => { if (!this.pop.hidden) this.place(); });

    ctl.onChange(() => this.paint());
    onLanguage(() => { this.paintLabels(); this.catKey = ''; this.paint(); });
    this.paintLabels();
    this.paint();
  }

  get isOpen(): boolean { return !this.pop.hidden; }

  private place(): void {
    const r = this.anchor.getBoundingClientRect();
    const floor = Math.round((document.querySelector('.cv-titlebar')?.getBoundingClientRect().bottom ?? 0) + 4);
    setStyleVar(this.pop, '--ml-room', `${Math.max(160, Math.round(r.top - 4 - floor))}px`);
    const w = this.pop.offsetWidth;
    this.pop.style.left = `${Math.round(Math.max(4, Math.min(r.right - w, window.innerWidth - w - 4)))}px`;
    this.pop.style.bottom = `${Math.round(window.innerHeight - r.top + 4)}px`;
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
    this.search.placeholder = t('Search');
    this.search.setAttribute('aria-label', t('Search'));
    this.name.placeholder = t('Name for the new clip (optional)');
    this.name.setAttribute('aria-label', t('Name'));
    this.pop.setAttribute('aria-label', t('Motion library'));
    this.cat.setAttribute('aria-label', t('Category'));
    setTitle(q(this.pop, '[data-act="close"]'), t('Close'));
    setTitle(this.idle, t('Generate a looping idle for this character'));
    setTitle(this.loop, t('Make a looping copy of the chosen clip'));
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
    const busy = c.busy !== '';
    const info = c.addon;
    const ready = c.installed;
    setClass(this.install, 'is-gone', ready);
    setClass(this.remove, 'is-gone', !ready);
    setDisabled(this.install, busy || !info || !info.available);
    setDisabled(this.remove, busy);
    setText(this.addonNote, ready ? `${t('Installed')} · ${c.page?.version ?? ''}` : t('Hundreds of clips for walking, running, sitting, talking and more. Downloaded once and kept on this computer.'));
    setText(q(this.install, '[data-t]'), info && info.sizeMb > 0 ? `${t('Download')} · ${Math.round(info.sizeMb)} MB` : t('Download'));

    const cats = c.page?.categories ?? [];
    const labels = [t('All'), ...cats.map((k) => (CATEGORY_LABEL[k.name] ? t(CATEGORY_LABEL[k.name] as string) : k.name))];
    const values = ['', ...cats.map((k) => k.name)];
    const key = `${labels.join('\n')}|${values.join('\n')}`;
    if (key !== this.catKey) { this.catKey = key; this.fill(this.cat, labels, values); }
    if (this.cat.value !== c.category) this.cat.value = c.category;
    setDisabled(this.cat, busy || !ready);
    setDisabled(this.search, busy || !ready);
    setText(q(this.pop, '[data-total]'), ready ? c.total() : '');
    const absent = !ready && info !== null && !info.installed;
    for (const part of ['.frg-ml-filters', '.frg-ml-total', '.frg-ml-listwrap']) setHidden(q(this.pop, part), absent);

    patchList<LibEntry>(this.list, c.items, {
      key: (r) => r.name,
      create: () => el('<button type="button" class="frg-ws-item frg-ml-row"><span class="frg-ws-item-main"></span><span class="frg-ml-cat"></span><span class="frg-ws-item-meta"></span></button>'),
      update: (node, r) => {
        node.dataset.key = r.name;
        setText(q(node, '.frg-ws-item-main'), r.name);
        setText(q(node, '.frg-ml-cat'), CATEGORY_LABEL[r.category] ? t(CATEGORY_LABEL[r.category] as string) : r.category);
        setText(q(node, '.frg-ws-item-meta'), secs(r.seconds));
        const on = r.name === c.selected;
        setClass(node, 'is-on', on);
        node.setAttribute('aria-pressed', on ? 'true' : 'false');
        setDisabled(node as HTMLButtonElement, busy);
      },
    });
    const empty = ready && c.items.length === 0;
    setHidden(this.note, !empty);
    setText(this.note, empty ? t('No clips match') : '');
    setHidden(this.more, !c.more);
    setDisabled(this.more, busy);

    const o = c.options;
    for (const b of this.roots) { setClass(b, 'is-on', b.dataset.v === o.root); b.setAttribute('aria-pressed', b.dataset.v === o.root ? 'true' : 'false'); setDisabled(b, busy); }
    for (const [b, on] of [[this.stance, o.stance], [this.ik, o.bodyIk]] as Array<[HTMLButtonElement, boolean]>) {
      setClass(b, 'is-on', on);
      b.setAttribute('aria-pressed', on ? 'true' : 'false');
      setDisabled(b, busy);
    }
    setDisabled(this.name, busy);

    const reason = c.hint();
    setDisabled(this.run, busy || reason !== '');
    setTitle(this.run, reason || t('Retarget a clip from the motion library onto this character'));
    setDisabled(this.idle, busy || !c.hasDoc || !c.has('motion.idle'));
    setDisabled(this.loop, busy || !c.hasDoc || !c.has('motion.loop'));
    const det = busy && c.fraction > 0;
    setClass(this.prog, 'is-run', busy && !det);
    setClass(this.prog, 'is-det', det);
    setStyleVar(this.prog, '--p', String(c.fraction));
    setText(this.status, [c.status, busy ? '' : reason].filter((line, i, all) => line !== '' && all.indexOf(line) === i).join('\n'));
    setClass(this.status, 'is-error', c.failed);
    setValue(this.search, c.query);
  }
}
