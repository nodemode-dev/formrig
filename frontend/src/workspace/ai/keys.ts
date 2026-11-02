import { el, q, setDisabled, setText } from '../../ui/dom';
import { onLanguage, t } from '../../ui/i18n';
import * as api from './api';

const SERVICES: Array<{ id: string; name: string }> = [
  { id: 'tripo', name: 'Tripo' },
  { id: 'meshy', name: 'Meshy' },
  { id: 'anything_world', name: 'Anything World' },
];

export function buildKeysForm(): { root: HTMLElement; refresh: () => void } {
  const root = el('<div class="frg-keys"></div>');
  const state: Record<string, boolean> = {};
  let note = '';
  const notice = el('<p class="cv-note frg-keys-note"></p>');
  const rows = new Map<string, { input: HTMLInputElement; save: HTMLButtonElement; clear: HTMLButtonElement; status: HTMLElement }>();

  const paint = (): void => {
    for (const s of SERVICES) {
      const r = rows.get(s.id);
      if (!r) continue;
      setText(r.status, state[s.id] ? t('Key stored') : t('No key'));
      setText(r.save, t('Save'));
      setText(r.clear, t('Remove'));
      setDisabled(r.clear, !state[s.id]);
      setDisabled(r.save, r.input.value.trim() === '');
      r.input.placeholder = t('API key');
    }
    setText(notice, note || t('Keys are kept on this computer, never in a project file.'));
  };

  const load = async (): Promise<void> => {
    try {
      const k = await api.keyStatus();
      for (const s of SERVICES) state[s.id] = k[s.id] === true;
      note = '';
    } catch (err) { note = err instanceof Error ? err.message : String(err); }
    paint();
  };

  for (const s of SERVICES) {
    const row = el(`<div class="cv-field frg-keys-row"><span></span><input class="cv-input" type="password" autocomplete="off" spellcheck="false" aria-label="${s.name}"><em class="frg-keys-status"></em><button class="cv-btn" type="button" data-save></button><button class="cv-btn" type="button" data-clear></button></div>`);
    setText(q(row, 'span'), s.name);
    const r = { input: q<HTMLInputElement>(row, 'input'), save: q<HTMLButtonElement>(row, '[data-save]'), clear: q<HTMLButtonElement>(row, '[data-clear]'), status: q(row, '.frg-keys-status') };
    rows.set(s.id, r);
    r.input.addEventListener('input', paint);
    r.save.addEventListener('click', () => {
      const value = r.input.value.trim();
      if (!value) return;
      void api.saveKey(s.id, value).then(() => { r.input.value = ''; return load(); }).catch((err) => { note = err instanceof Error ? err.message : String(err); paint(); });
    });
    r.clear.addEventListener('click', () => {
      void api.clearKey(s.id).then(() => load()).catch((err) => { note = err instanceof Error ? err.message : String(err); paint(); });
    });
    root.appendChild(row);
  }
  root.appendChild(notice);
  paint();
  onLanguage(paint);
  return { root, refresh: () => { void load(); } };
}
