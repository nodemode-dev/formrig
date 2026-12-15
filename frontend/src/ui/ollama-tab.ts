import { heldProviders, listModels, loadProviders, providerAnswers, saveProviders } from '../engine/providers';
import { escapeHtml, q, setDisabled, setText } from './dom';
import { t, tn } from './i18n';

export const OLLAMA = { id: 'ollama-server', label: 'Ollama' } as const;

const fill = (text: string, name: string, value: string): string => text.split(`{${name}}`).join(value);

export function mountOllama(host: HTMLElement, openSettings: () => void): void {
  host.innerHTML = `<div class="frg-termux">
<p class="cv-note">${escapeHtml(t('Ollama is reached by its address: a server on another computer on your network, or in Termux on this device. Set the address and the model under Ollama in Preferences, Providers; Local only must be off for an address that is not this device.'))}</p>
<p class="cv-note" data-t="said" role="status">&nbsp;</p>
<div class="frg-termux-acts"><button type="button" class="cv-btn" data-a="check">${escapeHtml(t('Check the address'))}</button><button type="button" class="cv-btn" data-a="use">${escapeHtml(t('Use Ollama for the Assistant'))}</button><button type="button" class="cv-btn" data-a="prefs">${escapeHtml(t('Preferences, Providers'))}</button></div>
</div>`;
  const said = q(host, '[data-t="said"]');
  const use = q<HTMLButtonElement>(host, '[data-a="use"]');
  const check = async (): Promise<void> => {
    setText(said, t('Asking the Ollama address for its models.'));
    try {
      const view = heldProviders() ?? (await loadProviders());
      const entry = view.providers.list.find((p) => p.id === 'ollama');
      const reply = await providerAnswers('ollama');
      if (!reply.answers) { setText(said, fill(t('No Ollama server answers at {address}.'), 'address', reply.address)); return; }
      const models = await listModels('ollama').catch(() => []);
      const using = view.providers.active !== 'ollama' ? '' : entry?.model ? ` ${fill(t('The Assistant uses it with {model}.'), 'model', entry.model)}` : ` ${t('The Assistant uses it.')}`;
      setText(said, `${fill(tn(models.length, 'Ollama answers at {address} with {n} model.', 'Ollama answers at {address} with {n} models.'), 'address', reply.address)}${using}`);
    } catch (err) {
      setText(said, err instanceof Error ? err.message : t('Ollama could not be checked.'));
    }
  };
  host.addEventListener('click', (e) => {
    const act = (e.target as HTMLElement).closest<HTMLElement>('[data-a]')?.dataset.a;
    if (act === 'check') void check();
    else if (act === 'prefs') openSettings();
    else if (act === 'use') {
      const view = heldProviders();
      if (!view) return;
      setDisabled(use, true);
      void saveProviders({ providers: { ...view.providers, active: 'ollama' } }).then(check, (err: unknown) => setText(said, err instanceof Error ? err.message : t('Not saved.'))).finally(() => setDisabled(use, false));
    }
  });
  void check();
}
