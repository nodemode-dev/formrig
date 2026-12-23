import { brandMark } from '../ui/brand';
import { el } from '../ui/dom';
import { icon } from '../ui/icons';
import { t } from '../ui/i18n';
import { readChoice, setTheme } from '../ui/themes';
import type { Commands } from '../ui/commands';

export class TitleBar {
  constructor(readonly header: HTMLElement, private readonly commands: Commands) {
    header.insertAdjacentHTML('beforeend',
      `<span class="cv-tb-icon" aria-hidden="true">${brandMark(18)}</span>` +
      '<nav class="cv-menubar" aria-label="Main menu"></nav>' +
      '<div class="cv-tb-doc"></div>' +
      '<div class="cv-tb-app">FormRig</div>' +
      '<div class="cv-title-tools"></div>');
    const tools = header.querySelector('.cv-title-tools') as HTMLElement;
    const theme = el<HTMLButtonElement>(`<button class="cv-tt-btn" type="button" title="${t('Light or dark')}" aria-label="${t('Light or dark')}"><span class="cv-tt-sun">${icon('sun', 16)}</span><span class="cv-tt-moon">${icon('moon', 16)}</span></button>`);
    const sync = (): void => {
      const light = readChoice().theme === 'light';
      (theme.children[0] as HTMLElement).hidden = light;
      (theme.children[1] as HTMLElement).hidden = !light;
      theme.setAttribute('aria-pressed', String(light));
    };
    theme.addEventListener('click', () => { setTheme(readChoice().theme === 'light' ? 'studio' : 'light'); sync(); });
    sync();
    document.addEventListener('nm:ui-settings-changed', sync);
    const search = el<HTMLButtonElement>(`<button class="cv-tt-btn" type="button" data-cmd="app.palette" title="${t('Search commands')}" aria-label="${t('Search commands')}">${icon('search', 16)}</button>`);
    const prefs = el<HTMLButtonElement>(`<button class="cv-tt-btn" type="button" data-cmd="app.settings" data-prefs-open title="${t('Preferences')}" aria-label="${t('Preferences')}" aria-haspopup="dialog" aria-expanded="false">${icon('settings', 16)}</button>`);
    tools.append(theme, search, prefs);
    header.addEventListener('click', (e) => {
      const b = e.target instanceof Element ? e.target.closest<HTMLElement>('[data-cmd]') : null;
      if (b?.dataset.cmd) this.commands.run(b.dataset.cmd);
    });
  }
}
