import { serviceUrl } from '../../engine/service';
import { setHidden, setText } from '../../ui/dom';
import { t } from '../../ui/i18n';

export interface LibraryClip { name: string; path: string; licence: string; credit: string }

export async function load(): Promise<LibraryClip[]> {
  const response = await fetch(serviceUrl('/api/library/clips'), { cache: 'no-store' });
  if (!response.ok) throw new Error(response.statusText);
  const body = (await response.json()) as LibraryClip[] | { clips?: LibraryClip[] };
  const list = Array.isArray(body) ? body : body.clips ?? [];
  return list.filter((c) => c && typeof c.path === 'string');
}

export class LibraryMenu {
  private readonly pop: HTMLElement;
  private readonly list: HTMLElement;
  private readonly note: HTMLElement;
  private items: LibraryClip[] | null = null;
  private loading = false;

  constructor(private readonly anchor: HTMLElement, private readonly onPick: (clip: LibraryClip) => void) {
    this.pop = document.createElement('div');
    this.pop.className = 'frg-ws-lib';
    this.pop.hidden = true;
    this.pop.setAttribute('role', 'menu');
    this.pop.innerHTML = '<div class="frg-ws-lib-note"></div><div class="frg-ws-lib-list"></div>';
    this.list = this.pop.querySelector('.frg-ws-lib-list') as HTMLElement;
    this.note = this.pop.querySelector('.frg-ws-lib-note') as HTMLElement;
    (document.getElementById('overlay-root') ?? document.body).appendChild(this.pop);
    anchor.addEventListener('click', () => (this.pop.hidden ? this.open() : this.close()));
    this.list.addEventListener('click', (e) => {
      const b = (e.target as HTMLElement).closest<HTMLElement>('[data-i]');
      const clip = b ? this.items?.[Number(b.dataset.i)] : undefined;
      if (!clip) return;
      this.close();
      this.onPick(clip);
    });
    this.pop.addEventListener('keydown', (e) => {
      if (e.key === 'Escape') { e.preventDefault(); this.close(); this.anchor.focus(); }
    });
    document.addEventListener('pointerdown', (e) => {
      if (!this.pop.hidden && !this.pop.contains(e.target as Node) && !this.anchor.contains(e.target as Node)) this.close();
    }, true);
  }

  private close(): void {
    setHidden(this.pop, true);
    this.anchor.setAttribute('aria-expanded', 'false');
  }

  private place(): void {
    const r = this.anchor.getBoundingClientRect();
    const h = this.pop.offsetHeight;
    const w = this.pop.offsetWidth;
    this.pop.style.left = `${Math.round(Math.max(4, Math.min(r.left, window.innerWidth - w - 4)))}px`;
    this.pop.style.top = `${Math.round(Math.max(4, r.top - 4 - h))}px`;
  }

  private fill(): void {
    const items = this.items ?? [];
    setText(this.note, this.loading ? t('Loading') : items.length ? t('Bundled clips') : t('No bundled clips found'));
    this.list.textContent = '';
    items.forEach((c, i) => {
      const b = document.createElement('button');
      b.type = 'button';
      b.className = 'frg-ws-lib-item';
      b.dataset.i = String(i);
      b.setAttribute('role', 'menuitem');
      const name = document.createElement('span');
      name.className = 'frg-ws-lib-name';
      name.textContent = c.name;
      const credit = document.createElement('span');
      credit.className = 'frg-ws-lib-credit';
      credit.textContent = [c.credit, c.licence].filter(Boolean).join(' · ');
      b.append(name, credit);
      this.list.appendChild(b);
    });
  }

  private open(): void {
    this.anchor.setAttribute('aria-expanded', 'true');
    this.fill();
    setHidden(this.pop, false);
    this.place();
    if (this.items || this.loading) return;
    this.loading = true;
    this.fill();
    this.place();
    void load().then((items) => { this.items = items; }, () => { this.items = []; }).then(() => {
      this.loading = false;
      this.fill();
      if (!this.pop.hidden) this.place();
    });
  }
}
