import { activeProvider, askAssistant, loadProviders, watchProviders, type ProvidersView } from '../engine/providers';
import type { Commands } from './commands';
import { escapeHtml, q, setDisabled, setHidden, setText } from './dom';
import { t } from './i18n';
import type { MenuDef, MenuItem } from './menu';

export const ASSISTANT = { id: 'assistant', label: 'Assistant' } as const;

const STEPS = 12;
const KEEP = 80;
const LEFT_OUT = new Set(['app.exit', 'app.assistant', 'app.palette', 'app.settings', 'app.none', 'view.terminal', 'view.new_terminal', 'view.claude_code']);
const fill = (text: string, name: string, value: string): string => text.split(`{${name}}`).join(value);
const T = {
  off: () => t("The Assistant is off. Turn it on in Preferences, Providers, then ask it here in words: it runs FormRig's own commands, the ones in the menus, and you see each change."),
  open: () => t('Open Preferences, Providers'),
  noModel: (name: string) => fill(t('{name} has no model chosen yet. Choose one in Preferences, Providers.'), 'name', name),
  ask: () => t('Ask the Assistant to do something in FormRig'),
  send: () => t('Send'),
  working: () => t('Working...'),
  ran: (label: string) => fill(t('Ran {label}.'), 'label', t(label)),
  blocked: (label: string) => fill(t('{label} is not possible now.'), 'label', t(label)),
  unknown: (name: string) => fill(t('There is no command called {name}.'), 'name', name),
  done: () => t('Done.'),
  tooLong: () => t('Stopped after the most steps one question may take; ask again to go on.'),
};

const toolName = (id: string): string => id.replace(/[^A-Za-z0-9_-]/g, '_').slice(0, 64);

function flatten(menu: string, items: MenuItem[], out: Array<{ menu: string; id: string }>): void {
  for (const item of items) {
    if (item === '-') continue;
    if (typeof item === 'object') flatten(`${menu}, ${item.label}`, item.items, out);
    else out.push({ menu, id: item });
  }
}

function commandTools(commands: Commands, menus: () => MenuDef[]): { ids: Map<string, string>; specs: Array<{ name: string; description: string }> } {
  const listed: Array<{ menu: string; id: string }> = [];
  for (const def of menus()) flatten(def.label, typeof def.items === 'function' ? def.items() : def.items, listed);
  for (const cmd of commands.all()) if (!listed.some((x) => x.id === cmd.id) && cmd.group) listed.push({ menu: cmd.group, id: cmd.id });
  const ids = new Map<string, string>();
  const specs: Array<{ name: string; description: string }> = [];
  for (const { menu, id } of listed) {
    const cmd = commands.get(id);
    if (!cmd || LEFT_OUT.has(id) || id.startsWith('app.recent.') || Object.values(cmd.params ?? {}).some((p) => p.required)) continue;
    const name = toolName(id);
    if (ids.has(name)) continue;
    ids.set(name, id);
    specs.push({ name, description: `${menu}, ${commands.label(cmd)}${cmd.description ? `: ${cmd.description}` : ''}`.slice(0, 1000) });
  }
  return { ids, specs };
}

const say = (err: unknown): string => (err instanceof Error ? err.message : t('Something went wrong'));

export function mountAssistant(host: HTMLElement, commands: Commands, menus: () => MenuDef[], openSettings: () => void): () => void {
  host.innerHTML = `<div class="frg-assist">
<p class="frg-assist-using cv-note" aria-live="polite">&nbsp;</p>
<div class="frg-assist-off" hidden><p class="cv-note">${escapeHtml(T.off())}</p><button class="cv-btn" type="button" data-act="prefs">${escapeHtml(T.open())}</button></div>
<ol class="frg-assist-log" aria-live="polite"></ol>
<form class="frg-assist-ask"><textarea class="cv-input" rows="2" spellcheck="true" aria-label="${escapeHtml(T.ask())}" placeholder="${escapeHtml(T.ask())}"></textarea><button class="cv-btn cv-btn-primary" type="submit">${escapeHtml(T.send())}</button></form>
</div>`;
  const using = q(host, '.frg-assist-using');
  const off = q(host, '.frg-assist-off');
  const log = q(host, '.frg-assist-log');
  const form = q<HTMLFormElement>(host, '.frg-assist-ask');
  const input = q<HTMLTextAreaElement>(form, 'textarea');
  const send = q<HTMLButtonElement>(form, 'button');
  let ready = false;
  let busy = false;

  const line = (who: 'you' | 'it' | 'step' | 'error', text: string): HTMLElement => {
    const li = document.createElement('li');
    li.className = `frg-assist-line is-${who}`;
    li.textContent = text;
    log.append(li);
    while (log.children.length > KEEP) log.firstElementChild?.remove();
    log.scrollTop = log.scrollHeight;
    return li;
  };

  const paintReady = (): void => {
    if (input.disabled !== !ready) input.disabled = !ready;
    setDisabled(send, !ready || busy);
    form.setAttribute('aria-busy', String(busy));
  };

  const paint = (v: ProvidersView): void => {
    const p = activeProvider(v);
    setHidden(off, v.assistant.enabled);
    setText(using, !p ? ' ' : p.model ? `${p.name} · ${p.model}` : T.noModel(p.name));
    ready = v.assistant.enabled && !!p?.model;
    paintReady();
  };

  const ask = async (question: string): Promise<void> => {
    busy = true;
    paintReady();
    line('you', question);
    const wait = line('it', T.working());
    const { ids, specs } = commandTools(commands, menus);
    try {
      let step = await askAssistant({ question, tools: specs });
      for (let i = 0; step.calls.length && i < STEPS; i += 1) {
        if (step.text) line('it', step.text);
        const results = step.calls.map((c) => {
          const id = ids.get(c.name);
          const cmd = id ? commands.get(id) : undefined;
          const label = cmd ? commands.label(cmd) : c.name;
          const text = !cmd || !id ? T.unknown(c.name) : !commands.enabled(cmd) ? T.blocked(label) : (commands.run(id), T.ran(label));
          line('step', text);
          return { id: c.id, text };
        });
        await new Promise((done) => requestAnimationFrame(done));
        step = await askAssistant({ session: step.session, results });
      }
      setText(wait, step.text || (step.calls.length ? T.tooLong() : T.done()));
      wait.title = `${step.provider} · ${step.model}`;
      log.append(wait);
    } catch (err) {
      setText(wait, say(err));
      wait.className = 'frg-assist-line is-error';
    } finally {
      busy = false;
      paintReady();
    }
  };

  q(off, '[data-act="prefs"]').addEventListener('click', openSettings);
  form.addEventListener('submit', (e) => {
    e.preventDefault();
    const question = input.value.trim();
    if (!question || busy || !ready) return;
    input.value = '';
    void ask(question);
  });
  input.addEventListener('keydown', (e) => {
    if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) { e.preventDefault(); form.requestSubmit(); }
  });
  paintReady();
  void loadProviders().catch(() => undefined);
  return watchProviders(paint);
}
