import { el, patchList, q, setDisabled, setHidden, setText, setTitle } from '../../ui/dom';
import { icon } from '../../ui/icons';
import { onLanguage, t, tn } from '../../ui/i18n';
import type { GofController } from './controller';
import type { Received } from './types';

function when(sent: number): string {
  if (!sent) return '';
  const s = Date.now() / 1000 - sent;
  if (s < 60) return t('Just now');
  if (s < 3600) return `${Math.round(s / 60)} ${t('min ago')}`;
  if (s < 86400) return `${Math.round(s / 3600)} ${t('h ago')}`;
  return `${Math.round(s / 86400)} ${t('d ago')}`;
}

const count = (n: number): string => n.toLocaleString();

export class Inbox {
  private readonly list: HTMLElement;
  private readonly empty: HTMLElement;
  private readonly head: HTMLElement;
  private readonly folder: HTMLElement;

  constructor(host: HTMLElement, private readonly gof: GofController) {
    host.insertAdjacentHTML('beforeend',
      '<div class="cv-gof">' +
      '<div class="cv-gof-head"><span class="cv-gof-count"></span><span class="cv-gof-folder"></span></div>' +
      '<div class="cv-gof-box"><div class="cv-gof-list" role="list"></div><p class="cv-gof-empty"></p></div>' +
      '</div>');
    const root = q(host, '.cv-gof');
    this.head = q(root, '.cv-gof-count');
    this.folder = q(root, '.cv-gof-folder');
    this.list = q(root, '.cv-gof-list');
    this.empty = q(root, '.cv-gof-empty');
    this.list.addEventListener('click', (e) => {
      const row = (e.target as HTMLElement).closest<HTMLElement>('.cv-gof-row');
      if (row?.dataset.key && (e.target as HTMLElement).closest('.cv-gof-take')) this.gof.take(row.dataset.key);
    });
    gof.onChange(() => this.paint());
    onLanguage(() => this.paint());
    this.paint();
  }

  private row(): HTMLElement {
    return el(`<div class="cv-gof-row" role="listitem"><span class="cv-gof-glyph">${icon('fileModel', 18)}</span><span class="cv-gof-main"><span class="cv-gof-name"></span><span class="cv-gof-meta"></span></span><button class="cv-btn cv-gof-take" type="button"></button></div>`);
  }

  private fill(n: HTMLElement, r: Received): void {
    setText(q(n, '.cv-gof-name'), r.name);
    const parts = [r.format.toUpperCase(), r.triangles > 0 ? tn(r.triangles, '{n} triangle', '{n} triangles') : '', when(r.sent)].filter(Boolean);
    setText(q(n, '.cv-gof-meta'), parts.join(' · '));
    const take = q<HTMLButtonElement>(n, '.cv-gof-take');
    setText(take, r.imported ? t('Import again') : t('Import'));
    setDisabled(take, !r.present);
    setTitle(n, r.file);
  }

  private paint(): void {
    const state = this.gof.state;
    const rows = (state?.received ?? []).filter((r) => r.present).sort((a, b) => b.sent - a.sent);
    patchList(this.list, rows, { key: (r) => r.file, create: () => this.row(), update: (n, r) => this.fill(n, r) });
    const waiting = this.gof.pending().length;
    setText(this.head, waiting > 0 ? tn(waiting, '{n} waiting', '{n} waiting') : '');
    setText(this.folder, state?.folder ?? '');
    setTitle(this.folder, state?.folder ?? '');
    setText(this.empty, state === null ? t('Looking for the GoF folder') : state.exists ? t('Models sent to FormRig with GoF appear here.') : t('The GoF folder does not exist yet. It appears when a sister app sends a model.'));
    setHidden(this.empty, rows.length > 0);
  }
}
