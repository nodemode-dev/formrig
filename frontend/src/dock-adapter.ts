import type { DockAdapter, DockAgentStatus, DockAppTab, DockChannel, DockProgram, DockState, DockTerminal, PtyKind } from './dock/adapter';
import { serviceUrl } from './engine/service';
import { t } from './ui/i18n';
import { isMac } from './ui/dom';

export const DOCK_KEY = 'formrig.dock';
export const DOCK_SIZES = { minHeight: 140, maxHeightShare: 0.7, defaultHeight: 280, minWidth: 460, maxWidthShare: 0.6, defaultWidth: 460, keepWidth: 440 };
const RIGHT_FROM = 900;
export type OwnKind = 'antigravity' | 'grok' | 'opencode' | 'ollama';
const KINDS: Array<PtyKind | OwnKind> = ['shell', 'claude', 'codex', 'opencode', 'grok', 'cursor', 'agent', 'antigravity', 'ollama'];
const LABELS: Record<string, string> = { opencode: 'OpenCode', grok: 'Grok Build', ollama: 'Ollama' };

export interface DockHost {
  context(): string;
  openSettings(): void;
  layerOpen(): boolean;
  firstRun(): boolean;
  ownTabs(): DockAppTab[];
}

export class DockError extends Error {
  constructor(message: string, readonly status: number) { super(message); }
}

async function call<T>(path: string, method = 'GET', body?: unknown): Promise<T> {
  const r = await fetch(serviceUrl(path), body === undefined ? { method } : { method, headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) });
  if (!r.ok) {
    const said = (await r.json().catch(() => ({}))) as { detail?: unknown };
    throw new DockError(typeof said.detail === 'string' ? said.detail : r.statusText, r.status);
  }
  return r.json() as Promise<T>;
}

export function reserveDock(): void {
  const html = document.documentElement;
  let s: Partial<DockState> = {};
  try {
    const raw = localStorage.getItem(DOCK_KEY);
    const own: unknown = raw ? JSON.parse(raw) : null;
    s = own && typeof own === 'object' ? own as Partial<DockState> : {};
  } catch { s = {}; }
  const z = DOCK_SIZES;
  const maxW = Math.min(window.innerWidth * z.maxWidthShare, window.innerWidth - z.keepWidth);
  const h = Math.round(Math.max(z.minHeight, Math.min(window.innerHeight * z.maxHeightShare, typeof s.h === 'number' ? s.h : z.defaultHeight)));
  const w = Math.round(Math.max(z.minWidth, Math.min(maxW, typeof s.w === 'number' ? s.w : z.defaultWidth)));
  const right = s.side === 'right' && window.innerWidth >= RIGHT_FROM && maxW >= z.minWidth;
  const want: Array<[string, string]> = [['data-ft-dock', s.open === true ? 'open' : 'closed'], ['data-ft-dock-side', right ? 'right' : 'bottom'], ['data-ft-dock-h', String(h)], ['data-ft-dock-w', String(w)]];
  for (const [name, value] of want) if (html.getAttribute(name) !== value) html.setAttribute(name, value);
  const sizes: Array<[string, string]> = [['--ft-dock-size', `${h}px`], ['--ft-dock-wsize', `${w}px`]];
  for (const [name, value] of sizes) if (html.style.getPropertyValue(name) !== value) html.style.setProperty(name, value);
}

const text = (v: unknown): string => (typeof v === 'string' ? v : '');
const OFFERED: Array<Exclude<PtyKind, 'agent'> | OwnKind> = ['shell', 'claude', 'codex', 'opencode', 'grok', 'cursor', 'antigravity', 'ollama'];
let offered = [...OFFERED];

export async function dockAvailability(): Promise<boolean> {
  try {
    const said = await call<{ tabs?: unknown }>('/api/dock');
    if (!Array.isArray(said.tabs)) return false;
    const tabs = said.tabs;
    const next = OFFERED.filter((k) => tabs.includes(k));
    if (next.join() === offered.join()) return false;
    offered = next;
    return true;
  } catch { return false; }
}

async function streamTicket(): Promise<string> {
  try {
    const r = await fetch(serviceUrl('/api/window/ticket'), { method: 'POST' });
    if (!r.ok) return '';
    const body = await r.json() as { ticket?: unknown };
    return text(body.ticket);
  } catch { return ''; }
}

function streamUrl(id: string, ticket: string): string {
  const url = new URL(serviceUrl(`/api/terminal/${encodeURIComponent(id)}/stream`), location.href);
  url.protocol = url.protocol === 'https:' ? 'wss:' : 'ws:';
  if (ticket) url.searchParams.set('ticket', ticket);
  return url.href;
}

function socketChannel(socket: WebSocket): DockChannel {
  let data = (_chunk: string | Uint8Array): void => undefined;
  let exit = (): void => undefined;
  let closed = (): void => undefined;
  socket.binaryType = 'arraybuffer';
  socket.addEventListener('message', (msg) => {
    if (typeof msg.data === 'string') { data(msg.data); return; }
    try { if ((JSON.parse(new TextDecoder().decode(msg.data as ArrayBuffer)) as { type?: string }).type === 'exit') exit(); } catch { return; }
  });
  socket.addEventListener('close', () => closed());
  const send = (frame: string): void => {
    if (socket.readyState === WebSocket.OPEN) socket.send(frame);
    else if (socket.readyState === WebSocket.CONNECTING) socket.addEventListener('open', () => socket.send(frame), { once: true });
  };
  return {
    send: (chunk) => send(JSON.stringify({ type: 'input', data: chunk })),
    resize: (cols, rows) => send(JSON.stringify({ type: 'resize', cols, rows })),
    onData: (handler) => { data = handler; },
    onExit: (handler) => { exit = handler; },
    onClose: (handler) => { closed = handler; },
    close: () => socket.close(),
  };
}

interface EngineTerminal { id: string; title: string; kind?: string; alive?: boolean; tip?: string }
const record = (x: EngineTerminal): DockTerminal<OwnKind> => ({ id: x.id, title: x.title, alive: x.alive !== false, kind: KINDS.find((k) => k === x.kind) ?? 'shell', ...(text(x.tip) ? { tip: text(x.tip) } : {}) });
const mod = (e: KeyboardEvent): boolean => (isMac ? e.metaKey && !e.ctrlKey : e.ctrlKey && !e.metaKey);
const inDock = (e: KeyboardEvent): boolean => e.target instanceof Element && e.target.closest('.ft-dock') !== null;

export function formrigDock(host: DockHost): DockAdapter<OwnKind> {
  const words = { app: 'FormRig', noun: 'character', start: './formrig' };
  return {
    words: { ...words, example: 'build the skeleton from the markers', lead: 'Chat with an assistant about this character' },
    strings: { grok: 'Grok Build', tourClose: 'Skip' },
    placement: {
      mode: 'own',
      storage: { key: DOCK_KEY },
      sizes: DOCK_SIZES,
      canDockRight: () => window.innerWidth >= RIGHT_FROM,
    },
    isDockChord: (e) => mod(e) && !e.altKey && !e.shiftKey && (e.code === 'Backquote' || e.code === 'KeyJ') && !(host.layerOpen() && !inDock(e)),
    chordLabel: () => `${isMac ? 'Cmd' : 'Ctrl'}+J`,
    passKey: (e) => mod(e) && e.shiftKey && !e.altKey && e.code === 'Backquote',
    tabs: () => ({ builtin: [...offered], own: host.ownTabs() }),
    classes: { iconButton: 'cv-tt-btn', button: 'cv-btn', primaryButton: 'cv-btn-primary', input: 'cv-input', select: 'cv-input', note: 'cv-note' },
    t: (_key, english) => t(english.replace(/\{(app|noun|start)\}/g, (_m, name: 'app' | 'noun' | 'start') => words[name])),
    onTheme: (handler) => { document.addEventListener('nm:ui-settings-changed', handler); },
    errors: {
      message: (err) => (err instanceof DockError ? err.message : null),
      kind: (err) => {
        if (err instanceof TypeError) return 'unreachable';
        if (!(err instanceof DockError)) return null;
        if (err.status === 403) return 'refused';
        if (err.status === 409) return 'notInstalled';
        if (err.status === 404 || err.status === 405) return 'oldEngine';
        return err.status === 502 || err.status === 503 || err.status === 504 ? 'unreachable' : null;
      },
    },
    firstRun: () => host.firstRun(),
    terminal: {
      list: async () => (await call<{ terminals: EngineTerminal[] }>('/api/terminal')).terminals.map(record),
      open: async (kind, o) => {
        const size = { cols: o.cols, rows: o.rows };
        if (kind === 'shell') return record(await call<EngineTerminal>('/api/terminal', 'POST', size));
        if (kind !== 'claude') return record(await call<EngineTerminal>(`/api/agent/${kind}/open`, 'POST', size));
        const extra = o.prompt ? host.context() : '';
        const prompt = o.prompt && extra ? `${o.prompt} (${extra})` : o.prompt;
        return record(await call<EngineTerminal>('/api/agent/claude/open', 'POST', { ...size, ...(prompt ? { prompt } : {}), ...(o.resume ? { resume: o.resume } : {}) }));
      },
      restart: async (id) => { await call<EngineTerminal>(`/api/terminal/${encodeURIComponent(id)}/restart`, 'POST', {}); },
      close: async (id) => { await call<{ ok: boolean }>(`/api/terminal/${encodeURIComponent(id)}`, 'DELETE'); },
      channel: async (id) => socketChannel(new WebSocket(streamUrl(id, await streamTicket()))),
    },
    agentStatus: async () => {
      let said: Partial<Record<DockProgram | OwnKind, { installed?: unknown; version?: unknown; install?: unknown; signedIn?: unknown; said?: unknown }>>;
      try { said = await call('/api/agent/status'); } catch { return null; }
      const out: DockAgentStatus<OwnKind> = {};
      for (const kind of ['claude', 'codex', 'opencode', 'grok', 'cursor', 'antigravity', 'ollama'] as const) {
        const s = said[kind];
        if (s) out[kind] = { installed: s.installed === true, version: text(s.version) || null, install: text(s.install), signedIn: typeof s.signedIn === 'boolean' ? s.signedIn : null, ...(LABELS[kind] ? { label: LABELS[kind] } : {}), ...(s.installed !== true && text(s.said) ? { note: text(s.said) } : {}) };
      }
      return out;
    },
    install: async (kind, o) => record(await call<EngineTerminal>('/api/agents/install', 'POST', { kind, cols: o.cols, rows: o.rows })),
    openSettings: () => host.openSettings(),
  };
}
