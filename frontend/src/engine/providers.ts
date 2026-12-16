import { serviceUrl } from './service';

export interface Provider { id: string; kind: 'preset' | 'custom'; name: string; base_url: string; model: string; key_ref: string }
export interface ProviderKey { id: string; present: boolean; last4: string | null; error?: string }
export interface Preset { id: string; name: string; base_url: string; local: boolean }
export interface ProvidersView { providers: { active: string; list: Provider[] }; assistant: { enabled: boolean }; keys: ProviderKey[]; presets: Preset[]; kept: string }
export interface AssistantStep { session: string; text: string; calls: Array<{ id: string; name: string }>; provider: string; model: string }

type Listener = (view: ProvidersView) => void;

const ASK_WAIT_MS = 180000;
const listeners = new Set<Listener>();
let held: ProvidersView | null = null;
let asking: Promise<ProvidersView> | null = null;

export class ProviderError extends Error {
  constructor(message: string, readonly status: number) { super(message); }
}

async function send<T>(method: string, path: string, body?: unknown, wait = 30000): Promise<T> {
  const stop = new AbortController();
  const timer = window.setTimeout(() => stop.abort(), wait);
  let r: Response;
  try {
    r = await fetch(serviceUrl(path), { method, signal: stop.signal, cache: 'no-store', ...(body === undefined ? {} : { headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) }) });
  } catch (err) {
    throw new ProviderError(err instanceof DOMException && err.name === 'AbortError' ? 'The engine took too long to answer.' : 'The engine is not running.', 0);
  } finally {
    window.clearTimeout(timer);
  }
  if (!r.ok) {
    const said = (await r.json().catch(() => ({}))) as { detail?: unknown };
    throw new ProviderError(typeof said.detail === 'string' ? said.detail : r.statusText, r.status);
  }
  return r.json() as Promise<T>;
}

function take(view: ProvidersView): ProvidersView {
  held = view;
  for (const fn of listeners) fn(view);
  return view;
}

export function loadProviders(): Promise<ProvidersView> {
  asking ??= send<ProvidersView>('GET', '/api/providers').then(take).finally(() => { asking = null; });
  return asking;
}

export function watchProviders(fn: Listener): () => void {
  listeners.add(fn);
  if (held) fn(held);
  else void loadProviders().catch(() => undefined);
  return () => { listeners.delete(fn); };
}

export const heldProviders = (): ProvidersView | null => held;

export async function saveProviders(patch: { providers?: ProvidersView['providers']; assistant?: { enabled: boolean } }): Promise<ProvidersView> {
  return take(await send<ProvidersView>('PUT', '/api/providers', patch));
}

export async function saveKey(id: string, key: string): Promise<ProvidersView> {
  return take(await send<ProvidersView>('POST', '/api/providers/key', { id, key }));
}

export async function listModels(id: string): Promise<Array<{ id: string; messages: boolean }>> {
  return (await send<{ models: Array<{ id: string; messages: boolean }> }>('POST', '/api/providers/models', { id })).models;
}

export const providerAnswers = (id: string): Promise<{ id: string; address: string; answers: boolean }> => send('POST', '/api/providers/answers', { id });

export function activeProvider(view: ProvidersView): Provider | undefined {
  return view.providers.list.find((p) => p.id === view.providers.active);
}

export const askAssistant = (body: { question?: string; tools?: Array<{ name: string; description: string }>; session?: string; results?: Array<{ id: string; text: string }> }): Promise<AssistantStep> =>
  send<AssistantStep>('POST', '/api/assistant', body, ASK_WAIT_MS);
