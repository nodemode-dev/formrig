import { serviceUrl } from '../../engine/service';

export interface Job { state: string; fraction: number; message: string; error: string | null; openUrl: string | null }

export interface Stored { path: string; name: string; bytes: number; duration: number | null }

export class HttpError extends Error {
  constructor(readonly status: number, message: string, readonly detail: unknown = null) {
    super(message);
    this.name = 'HttpError';
  }
}

async function failure(response: Response): Promise<HttpError> {
  let message = response.statusText;
  let detail: unknown = null;
  try {
    const body = (await response.json()) as { detail?: unknown };
    detail = body.detail ?? null;
    if (typeof body.detail === 'string') message = body.detail;
    else if (body.detail && typeof body.detail === 'object') {
      const d = body.detail as { message?: unknown; error?: unknown };
      message = typeof d.message === 'string' ? d.message : typeof d.error === 'string' ? d.error : message;
    }
  } catch { return new HttpError(response.status, message, detail); }
  return new HttpError(response.status, message, detail);
}

async function send(path: string, init?: RequestInit): Promise<Response> {
  let response: Response;
  try { response = await fetch(serviceUrl(path), { cache: 'no-store', ...init }); } catch (err) { throw new HttpError(0, err instanceof Error ? err.message : String(err)); }
  if (!response.ok) throw await failure(response);
  return response;
}

const rec = (v: unknown): Record<string, unknown> => (v && typeof v === 'object' ? (v as Record<string, unknown>) : {});

export function readJob(raw: unknown): Job {
  const r = rec(raw);
  const job = rec(r.job ?? raw);
  return {
    state: typeof job.state === 'string' ? job.state : 'idle',
    fraction: typeof job.fraction === 'number' ? job.fraction : 0,
    message: typeof job.message === 'string' ? job.message : '',
    error: typeof job.error === 'string' ? job.error : null,
    openUrl: typeof job.open_url === 'string' ? job.open_url : null,
  };
}

export async function listAddons(): Promise<unknown> {
  return (await send('/api/addons/')).json();
}

export async function installAddon(id: string): Promise<Job> {
  const r = await send(`/api/addons/${encodeURIComponent(id)}/install`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ accept_license: true }) });
  return readJob(await r.json());
}

export async function addonProgress(id: string): Promise<Job> {
  return readJob(await (await send(`/api/addons/${encodeURIComponent(id)}/progress`)).json());
}

export async function removeAddon(id: string): Promise<void> {
  await send(`/api/addons/${encodeURIComponent(id)}`, { method: 'DELETE' });
}

function storedFrom(raw: unknown, fallback: string): Stored {
  const r = rec(raw);
  const inner = rec(r.result ?? raw);
  const path = typeof inner.path === 'string' ? inner.path : typeof inner.audio === 'string' ? inner.audio : '';
  return {
    path,
    name: typeof inner.name === 'string' ? inner.name : fallback,
    bytes: typeof inner.bytes === 'number' ? inner.bytes : 0,
    duration: typeof inner.duration === 'number' ? inner.duration : null,
  };
}

export async function uploadAudio(file: File): Promise<Stored> {
  const form = new FormData();
  form.append('file', file, file.name);
  const stored = storedFrom(await (await send('/api/files/store?kind=audio', { method: 'POST', body: form })).json(), file.name);
  if (!stored.path) throw new HttpError(500, 'the audio route did not return a path');
  return stored;
}

export async function fetchAudio(path: string): Promise<Blob> {
  const cut = Math.max(path.lastIndexOf('/'), path.lastIndexOf('\\'));
  const name = cut >= 0 ? path.slice(cut + 1) : path;
  return (await send(`/api/audio/${encodeURIComponent(name)}`)).blob();
}

export interface LipsyncArgs { audio: string; text: string; name: string; fps: number; smoothing: number }

export interface LipsyncReply { source: string; duration: number; cues: number; applied: { clip?: number; name?: string; driven?: unknown; missing?: unknown } }

export async function runLipsync(method: 'basic' | 'rhubarb', a: LipsyncArgs): Promise<LipsyncReply> {
  const body: Record<string, unknown> = { audio: a.audio, name: a.name, fps: a.fps, smoothing: a.smoothing };
  if (method === 'rhubarb' && a.text) body.dialog = a.text;
  const r = await send(`/api/lipsync/${method}`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) });
  return (await r.json()) as LipsyncReply;
}
