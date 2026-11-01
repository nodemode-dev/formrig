import { el, patchList, q, setHidden, setText } from '../ui/dom';
import { onLanguage, t } from '../ui/i18n';

export interface Job { id: number; name: string }

export class JobsList {
  private readonly root = el<HTMLElement>(
    '<div class="cv-jobs" role="dialog" aria-label="Jobs" hidden><div class="cv-jobs-head"><span class="cv-jobs-title"></span><span class="cv-jobs-count"></span></div>' +
    '<div class="cv-jobs-list" role="list"></div><p class="cv-jobs-empty"></p></div>');
  private readonly list = q(this.root, '.cv-jobs-list');
  private readonly empty = q(this.root, '.cv-jobs-empty');
  private readonly count = q(this.root, '.cv-jobs-count');
  private jobs: Job[] = [];

  constructor(private readonly anchor: HTMLElement) {
    document.getElementById('overlay-root')?.appendChild(this.root);
    this.words();
    onLanguage(() => { this.words(); this.sync(); });
    this.root.addEventListener('keydown', (e) => { if (e.key === 'Escape') { e.preventDefault(); this.hide(); } });
  }

  get isOpen(): boolean { return !this.root.hidden; }

  set(jobs: Job[]): void {
    this.jobs = jobs;
    this.sync();
  }

  toggle(): void { if (this.isOpen) this.hide(); else this.show(); }

  show(): void {
    if (this.isOpen) return;
    const r = this.anchor.getBoundingClientRect();
    this.root.hidden = false;
    this.root.style.left = `${Math.max(8, Math.min(window.innerWidth - 8 - this.root.offsetWidth, r.right - this.root.offsetWidth - 8))}px`;
    this.root.style.bottom = `${Math.max(8, Math.min(window.innerHeight - 48, window.innerHeight - r.top + 6))}px`;
    this.sync();
    document.addEventListener('pointerdown', this.outside, true);
    document.addEventListener('keydown', this.escape, true);
  }

  hide(): void {
    if (!this.isOpen) return;
    this.root.hidden = true;
    document.removeEventListener('pointerdown', this.outside, true);
    document.removeEventListener('keydown', this.escape, true);
  }

  private readonly escape = (e: KeyboardEvent): void => {
    if (e.key === 'Escape' && !e.defaultPrevented) { e.preventDefault(); this.hide(); }
  };

  private readonly outside = (e: PointerEvent): void => {
    if (e.target instanceof Node && !this.root.contains(e.target) && !this.anchor.contains(e.target)) this.hide();
  };

  private words(): void {
    setText(q(this.root, '.cv-jobs-title'), t('Jobs'));
    this.root.setAttribute('aria-label', t('Jobs'));
    setText(this.empty, t('No background jobs are running.'));
  }

  private sync(): void {
    if (!this.isOpen) return;
    patchList<Job>(this.list, this.jobs, {
      key: (j) => String(j.id),
      create: (j) => {
        const row = el('<div class="cv-jobs-row" role="listitem"><span class="cv-jobs-name"></span><span class="cv-jobs-bar" role="progressbar"><i></i></span></div>');
        setText(q(row, '.cv-jobs-name'), t(j.name));
        return row;
      },
      update: (row, j) => setText(q(row, '.cv-jobs-name'), t(j.name)),
    });
    setHidden(this.empty, this.jobs.length > 0);
    setText(this.count, this.jobs.length ? String(this.jobs.length) : '');
  }
}
