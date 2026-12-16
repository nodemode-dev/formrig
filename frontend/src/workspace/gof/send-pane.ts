import { q, setClass, setDisabled, setText, setTitle } from '../../ui/dom';
import { onLanguage, t } from '../../ui/i18n';
import { applyLabels } from '../skin/labels';
import type { GofController } from './controller';
import { TARGETS, type Target } from './types';

const SEL_KEY = 'formrig.gof.target';

function loadSel(): string {
  try {
    const v = localStorage.getItem(SEL_KEY) ?? '';
    return TARGETS.some((x) => x.id === v) ? v : TARGETS[0].id;
  } catch { return TARGETS[0].id; }
}

export class SendPane {
  private sel = loadSel();
  private readonly chips = new Map<string, HTMLButtonElement>();
  private readonly lineA: HTMLElement;
  private readonly lineB: HTMLElement;
  private readonly send: HTMLButtonElement;
  private readonly sendText: HTMLElement;
  private readonly note: HTMLElement;

  constructor(host: HTMLElement, private readonly gof: GofController) {
    const chip = (x: Target): string => `<button type="button" class="frg-ws-gof-chip" role="option" data-id="${x.id}"><i class="frg-ws-gof-dot"></i><span class="frg-ws-gof-name"></span><span class="frg-ws-gof-fmt"></span></button>`;
    host.insertAdjacentHTML('beforeend',
      '<div class="frg-ws-gof">' +
      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="Send to..."></span></div>' +
      `<div class="frg-ws-gof-targets" role="listbox" aria-label="Send to">${TARGETS.map(chip).join('')}</div>` +
      '<div class="frg-ws-gof-detail"><div data-line="a"></div><div data-line="b"></div></div>' +
      '<button type="button" class="frg-ws-act is-primary frg-ws-wide" data-act="send"><span></span></button>' +
      '<div class="frg-ws-gof-status"></div>' +
      '</div>');
    const root = q(host, '.frg-ws-gof');
    root.querySelectorAll<HTMLButtonElement>('.frg-ws-gof-chip').forEach((n) => this.chips.set(n.dataset.id ?? '', n));
    this.lineA = q(root, '[data-line="a"]');
    this.lineB = q(root, '[data-line="b"]');
    this.send = q(root, '[data-act="send"]');
    this.sendText = q(this.send, 'span');
    this.note = q(root, '.frg-ws-gof-status');
    for (const x of TARGETS) setText(q(this.chips.get(x.id) as HTMLElement, '.frg-ws-gof-name'), x.label === 'Any app' ? t('Any app') : x.label);
    q(root, '.frg-ws-gof-targets').addEventListener('click', (e) => {
      const id = (e.target as HTMLElement).closest<HTMLButtonElement>('.frg-ws-gof-chip')?.dataset.id;
      if (!id || id === this.sel) return;
      this.sel = id;
      try { localStorage.setItem(SEL_KEY, id); } catch { return; } finally { this.paint(); }
    });
    this.send.addEventListener('click', () => { void gof.send(this.sel); });
    gof.onChange(() => this.paint());
    onLanguage(() => { applyLabels(host); this.paint(); });
    applyLabels(host);
    this.paint();
  }

  private paint(): void {
    const state = this.gof.state;
    for (const x of TARGETS) {
      const n = this.chips.get(x.id);
      if (!n) continue;
      const format = (state?.formats[x.id] ?? x.format).toUpperCase();
      const run = x.port === null ? '-' : state?.running[x.id] === undefined ? '-' : state.running[x.id] ? '1' : '0';
      setClass(n, 'is-on', x.id === this.sel);
      n.setAttribute('aria-selected', x.id === this.sel ? 'true' : 'false');
      if (n.dataset.run !== run) n.dataset.run = run;
      setText(q(n, '.frg-ws-gof-fmt'), format);
      setTitle(n, run === '1' ? `${x.label} · ${t('Running')}` : '');
    }
    const x = TARGETS.find((y) => y.id === this.sel) ?? TARGETS[0];
    const format = (state?.formats[x.id] ?? x.format).toUpperCase();
    const running = state?.running[x.id];
    setText(this.lineA, `${format} · ${this.gof.rigged ? t('with skeleton and skin') : t('mesh only, no skeleton yet')}`);
    const notInstalled = state?.installed[x.id] === false;
    setText(this.lineB, x.port === null ? t('The receiver picks the file up from the GoF folder') : running === true ? t('Running') : running === false && notInstalled ? t('{name} is not installed through FormPortal; the file waits in the GoF folder').split('{name}').join(x.label) : running === false ? t('Not running, the file waits in the GoF folder') : t('The file waits in the GoF folder'));
    setText(this.sendText, this.gof.busy ? t('Sending') : t('Send'));
    setDisabled(this.send, !this.gof.hasMesh || !!this.gof.busy);
    setText(this.note, this.gof.note || (this.gof.hasMesh ? '' : t('Open a rig to send it')));
  }
}
