import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { es } from '@src/ui/i18n/es';
import type { RecentItem } from '@src/engine/service';

const ITEMS: RecentItem[] = [
  { path: '/rigs/Recent.glb', name: 'Recent.glb', kind: 'model', time: 2 },
  { path: '/rigs/Delete.frig', name: 'Delete.frig', kind: 'project', time: 1 },
];

async function fresh() {
  vi.resetModules();
  const i18n = await import('@src/ui/i18n');
  const { HomeFiles } = await import('@src/shell/home-files');
  return { i18n, HomeFiles };
}

beforeEach(() => {
  localStorage.clear();
  document.body.replaceWith(document.createElement('body'));
});

afterEach(() => {
  localStorage.clear();
});

describe('home file list under the page translator', () => {
  it('keeps file names in their own words when another language is chosen', async () => {
    const { i18n, HomeFiles } = await fresh();
    const files = new HomeFiles({ items: () => ITEMS, openPath: () => undefined, removeRecent: () => undefined }, { fixed: 'recent' });
    document.body.appendChild(files.root);
    i18n.startPageTranslator();
    await i18n.setLanguage('es');
    files.refresh();
    await Promise.resolve();
    const names = Array.from(files.root.querySelectorAll('.cv-hf-items[role="list"] .cv-hf-name')).map((n) => n.textContent);
    expect(names).toEqual(['Recent', 'Delete']);
    expect(files.root.querySelector('.cv-hf-tab[data-tab="recent"]')?.textContent).toBe(es['Recent']);
  });
});
