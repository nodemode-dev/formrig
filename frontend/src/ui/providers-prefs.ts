import { activeProvider, heldProviders, listModels, saveKey, saveProviders, watchProviders, type Provider, type ProvidersView } from '../engine/providers';
import { el, escapeHtml, q, setClass, setDisabled, setHidden, setText, setValue } from './dom';
import { t } from './i18n';
import { toast } from './toast';

const fill = (text: string, name: string, value: string): string => text.split(`{${name}}`).join(value);

const body = (): string => `<div class="frg-pv">
<label class="cv-field cv-toggle-row"><span>${escapeHtml(t('Turn the Assistant on'))}</span><span class="cv-toggle"><input type="checkbox" data-pv="assistant" aria-label="${escapeHtml(t('Turn the Assistant on'))}"><span class="cv-toggle-track"><span class="cv-toggle-knob"></span></span></span></label>
<p class="cv-note">${escapeHtml(t("The Assistant is a tab of the agent dock (Window, Assistant). You ask it in words and it runs FormRig's own commands, the ones in the menus, in this window, where you see each change and can undo it. It is off until you turn it on here, and it uses the provider below."))}</p>
<label class="cv-field"><span>${escapeHtml(t('Provider'))}</span><select class="cv-input" data-pv="active" aria-label="${escapeHtml(t('Provider'))}"></select></label>
<label class="cv-field" data-row="name"><span>${escapeHtml(t('Name'))}</span><input class="cv-input" type="text" spellcheck="false" autocomplete="off" data-pv="name" aria-label="${escapeHtml(t('Provider name'))}"></label>
<label class="cv-field"><span>${escapeHtml(t('Address'))}</span><input class="cv-input" type="text" spellcheck="false" autocomplete="off" data-pv="base" aria-label="${escapeHtml(t('Provider address'))}"></label>
<label class="cv-field"><span>${escapeHtml(t('Model'))}</span><input class="cv-input" type="text" spellcheck="false" autocomplete="off" list="frg-pv-models" data-pv="model" aria-label="${escapeHtml(t('Model'))}"></label>
<datalist id="frg-pv-models"></datalist>
<div class="cv-field"><span class="cv-note" data-note="models">&nbsp;</span><span class="frg-pv-acts"><button class="cv-btn" type="button" data-act="models">${escapeHtml(t('List models'))}</button></span></div>
<label class="cv-field"><span>${escapeHtml(t('Key'))}</span><input class="cv-input" type="password" spellcheck="false" autocomplete="off" placeholder="${escapeHtml(t('Paste a key'))}" data-pv="key" aria-label="${escapeHtml(t('Key'))}"></label>
<div class="cv-field"><span class="cv-note" data-note="key">&nbsp;</span><span class="frg-pv-acts"><button class="cv-btn" type="button" data-act="key">${escapeHtml(t('Save key'))}</button><button class="cv-btn" type="button" data-act="clear">${escapeHtml(t('Clear'))}</button></span></div>
<div class="frg-pv-acts"><button class="cv-btn" type="button" data-act="add">${escapeHtml(t('Add your own provider'))}</button><button class="cv-btn" type="button" data-act="remove">${escapeHtml(t('Remove this provider'))}</button></div>
<p class="cv-note" data-note="kept">&nbsp;</p>
<p class="cv-note">${escapeHtml(t('OpenCode, OpenCode Go, Anthropic, OpenAI, xAI, Google, OpenRouter, Ollama and LM Studio are ready to use; your own is any OpenAI-compatible address, with a key and a model typed or picked from its list. Ollama and LM Studio run on this device or your network and usually need no key. With Local only on, only a provider on this device is reached.'))}</p>
</div>`;

const message = (err: unknown): string => (err instanceof Error ? err.message : t('Something went wrong'));

export function providersSection(): HTMLElement {
  const host = el(body());
  const pick = <T extends HTMLElement>(sel: string): T => q<T>(host, sel);
  const assistant = pick<HTMLInputElement>('[data-pv="assistant"]');
  const active = pick<HTMLSelectElement>('[data-pv="active"]');
  const name = pick<HTMLInputElement>('[data-pv="name"]');
  const nameRow = pick('[data-row="name"]');
  const base = pick<HTMLInputElement>('[data-pv="base"]');
  const model = pick<HTMLInputElement>('[data-pv="model"]');
  const models = pick<HTMLDataListElement>('datalist');
  const key = pick<HTMLInputElement>('[data-pv="key"]');
  const keyNote = pick('[data-note="key"]');
  const modelsNote = pick('[data-note="models"]');
  const kept = pick('[data-note="kept"]');
  const remove = pick<HTMLButtonElement>('[data-act="remove"]');
  let view: ProvidersView | null = null;

  const current = (): Provider | undefined => (view ? activeProvider(view) : undefined);

  const paint = (v: ProvidersView): void => {
    view = v;
    const ids = v.providers.list.map((p) => `${p.id}=${p.name}`).join('|');
    if (active.dataset.ids !== ids) {
      active.dataset.ids = ids;
      active.innerHTML = v.providers.list.map((p) => `<option value="${escapeHtml(p.id)}">${escapeHtml(p.name)}</option>`).join('');
    }
    setValue(active, v.providers.active);
    if (assistant.checked !== v.assistant.enabled) assistant.checked = v.assistant.enabled;
    setText(kept, v.kept);
    const p = activeProvider(v);
    if (!p) return;
    const local = p.kind === 'custom' || !!v.presets.find((x) => x.id === p.id)?.local;
    setValue(base, p.base_url);
    if (base.readOnly === local) base.readOnly = !local;
    setClass(base, 'is-readonly', !local);
    setValue(model, p.model);
    setValue(name, p.name);
    setHidden(nameRow, p.kind !== 'custom');
    setHidden(remove, p.kind !== 'custom');
    const k = v.keys.find((x) => x.id === p.id);
    const to = p.base_url || t('this provider');
    setText(keyNote, k?.error ? k.error : k?.present ? (k.last4 ? fill(fill(t('A key is kept, ending {last4}. It is sent only to {address}.'), 'last4', k.last4), 'address', to) : fill(t('A key is kept. It is sent only to {address}.'), 'address', to)) : local ? t('No key: a server on your device or network usually needs none.') : t('No key yet. Paste it here and press Save key.'));
  };

  const run = async (step: () => Promise<ProvidersView>): Promise<void> => {
    try {
      paint(await step());
    } catch (err) {
      toast(message(err), 'error');
      const had = heldProviders();
      if (had) paint(had);
    }
  };

  const change = (patch: Partial<ProvidersView['providers']>): Promise<void> => {
    const v = view;
    return v ? run(() => saveProviders({ providers: { ...v.providers, ...patch } })) : Promise.resolve();
  };

  const edit = (patch: Partial<Provider>): Promise<void> => {
    const v = view;
    const p = current();
    return v && p ? change({ list: v.providers.list.map((x) => (x.id === p.id ? { ...x, ...patch } : x)) }) : Promise.resolve();
  };

  assistant.addEventListener('change', () => { void run(() => saveProviders({ assistant: { enabled: assistant.checked } })); });
  active.addEventListener('change', () => { setText(modelsNote, ' '); models.replaceChildren(); void change({ active: active.value }); });
  name.addEventListener('change', () => { void edit({ name: name.value.trim() }); });
  base.addEventListener('change', () => { void edit({ base_url: base.value.trim() }); });
  model.addEventListener('change', () => { void edit({ model: model.value.trim() }); });
  host.addEventListener('click', (e) => {
    const b = (e.target as HTMLElement).closest<HTMLButtonElement>('button[data-act]');
    const p = current();
    const v = view;
    if (!b || !p || !v) return;
    const act = b.dataset.act;
    if (act === 'key' || act === 'clear') {
      const given = act === 'key' ? key.value : '';
      if (act === 'key' && !given.trim()) return;
      void run(() => saveKey(p.id, given)).then(() => { key.value = ''; });
    } else if (act === 'add') {
      let n = 1;
      while (v.providers.list.some((x) => x.id === `custom-${n}`)) n += 1;
      const id = `custom-${n}`;
      void change({ active: id, list: [...v.providers.list, { id, kind: 'custom', name: fill(t('My provider {n}'), 'n', String(n)), base_url: '', model: '', key_ref: `provider:${id}` }] });
    } else if (act === 'remove' && p.kind === 'custom') {
      void saveKey(p.id, '').catch(() => undefined).then(() => change({ active: 'opencode-zen', list: v.providers.list.filter((x) => x.id !== p.id) }));
    } else if (act === 'models') {
      setDisabled(b, true);
      setText(modelsNote, t('Asking...'));
      listModels(p.id)
        .then((rows) => {
          models.innerHTML = rows.map((m) => `<option value="${escapeHtml(m.id)}"></option>`).join('');
          setText(modelsNote, rows.length ? fill(fill(t('{name} offers {n} models: pick one in Model.'), 'name', p.name), 'n', String(rows.length)) : fill(t('{name} listed no models; type one in Model.'), 'name', p.name));
          if (rows.length) model.focus();
        })
        .catch((err: unknown) => { setText(modelsNote, message(err)); })
        .finally(() => { setDisabled(b, false); });
    }
  });
  watchProviders(paint);
  return host;
}
