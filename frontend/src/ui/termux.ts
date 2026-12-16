import { ask, bridge } from './android';
import { escapeHtml, q, setHidden, setText } from './dom';
import { t } from './i18n';

export const TERMUX = { id: 'termux', label: 'Termux' } as const;

const fill = (text: string, name: string, value: string): string => text.split(`{${name}}`).join(value);
const TX = {
  lead: () => t('Claude Code, Codex, OpenCode and Grok Build run on this device inside Termux. Each one Termux has gets a Start button here and opens in a Termux session. The Assistant tab works without Termux, with the provider chosen in Preferences, Providers.'),
  checking: () => t('Asking Termux which agents it has.'),
  none: () => t('Termux answered, and none of Claude Code, Codex, OpenCode or Grok Build is installed in it. Install one inside Termux (for example pkg install nodejs, then npm install -g @anthropic-ai/claude-code), then Check again.'),
  noTermux: () => t('Termux is not installed. Install it from F-Droid or GitHub, then come back.'),
  noBridge: () => t('This window is not inside FormRig for Android.'),
  allow: () => t('Allow running commands in Termux'),
  again: () => t('Check again'),
};

interface Agent { id: string; program: string; label: string }
interface State { installed: boolean; permitted: boolean; answered: boolean; agents: Agent[]; steps: string[]; note: string }

function syncList<T>(parent: HTMLElement, items: T[], key: (item: T) => string, make: (item: T) => HTMLElement): void {
  const have = new Map([...parent.children].map((n) => [(n as HTMLElement).dataset.key ?? '', n as HTMLElement]));
  let at = parent.firstElementChild;
  const keep = new Set<string>();
  for (const item of items) {
    const k = key(item);
    keep.add(k);
    let node = have.get(k);
    if (!node) {
      node = make(item);
      node.dataset.key = k;
    }
    if (node === at) at = at.nextElementSibling;
    else parent.insertBefore(node, at);
  }
  for (const [k, node] of have) if (!keep.has(k)) node.remove();
}

export function mountTermux(host: HTMLElement): void {
  host.innerHTML = `<div class="frg-termux">
<p class="cv-note">${escapeHtml(TX.lead())}</p>
<p class="cv-note" data-t="said" role="status">&nbsp;</p>
<ol class="frg-termux-steps" hidden></ol>
<div class="frg-termux-acts"><button type="button" class="cv-btn" data-a="allow" hidden>${escapeHtml(TX.allow())}</button><button type="button" class="cv-btn" data-a="again">${escapeHtml(TX.again())}</button></div>
<div class="frg-termux-acts" data-t="agents"></div>
</div>`;
  const said = q(host, '[data-t="said"]');
  const steps = q<HTMLOListElement>(host, '.frg-termux-steps');
  const allow = q<HTMLButtonElement>(host, '[data-a="allow"]');
  const again = q<HTMLButtonElement>(host, '[data-a="again"]');
  const list = q(host, '[data-t="agents"]');
  const b = bridge();

  const paint = (st: State | null): void => {
    if (!st) {
      setText(said, b ? TX.checking() : TX.noBridge());
      return;
    }
    setText(said, !st.installed ? TX.noTermux() : st.note ? t(st.note) : st.answered && !st.agents.length ? TX.none() : ' ');
    setHidden(steps, !st.installed || !st.steps.length);
    syncList(steps, st.steps, (s) => s, (s) => {
      const li = document.createElement('li');
      li.textContent = t(s);
      return li;
    });
    setHidden(allow, !st.installed || st.permitted);
    syncList(list, st.agents, (a) => a.id, (a) => {
      const go = document.createElement('button');
      go.type = 'button';
      go.className = 'cv-btn cv-btn-primary';
      go.textContent = fill(t('Start {name}'), 'name', a.label);
      go.addEventListener('click', () => {
        if (b) void ask((token) => b.termuxStart(token, a.id), 20000).then((ok) => setText(said, fill(ok ? t('{name} opened in Termux.') : t('Termux did not start {name}.'), 'name', a.label)));
      });
      return go;
    });
  };

  const probe = (): void => {
    paint(null);
    if (!b) return;
    void ask((t) => b.termuxProbe(t), 20000).then((text) => {
      try {
        paint(JSON.parse(text) as State);
      } catch {
        paint({ installed: true, permitted: true, answered: false, agents: [], steps: [], note: 'Termux did not answer the check.' });
      }
    });
  };
  allow.addEventListener('click', () => { if (b) void ask((t) => b.termuxAllow(t)).then(probe); });
  again.addEventListener('click', probe);
  probe();
}
