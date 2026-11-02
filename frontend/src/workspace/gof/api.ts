import { serviceUrl } from '../../engine/service';
import { readSent, readState, type GofState, type SendReply } from './types';

export class GofError extends Error {
  constructor(readonly status: number, message: string) {
    super(message);
    this.name = 'GofError';
  }
}

async function request(path: string, init?: RequestInit): Promise<unknown> {
  let response: Response;
  try { response = await fetch(serviceUrl(path), { cache: 'no-store', ...init }); } catch (err) { throw new GofError(0, err instanceof Error ? err.message : String(err)); }
  if (!response.ok) {
    let message = response.statusText;
    try {
      const body = (await response.json()) as { detail?: unknown };
      if (typeof body.detail === 'string') message = body.detail;
    } catch { message = response.statusText; }
    throw new GofError(response.status, message);
  }
  return response.json();
}

const post = (path: string, body: object): Promise<unknown> => request(path, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) });

export async function fetchGof(): Promise<GofState> {
  return readState(await request('/api/gof'));
}

export async function sendTo(target: string, name?: string): Promise<SendReply> {
  return readSent(await post('/api/gof/send', name ? { target, name } : { target }));
}

export async function takeReceived<T>(file: string): Promise<T> {
  const reply = (await post('/api/gof/import', { file })) as { summary?: T };
  if (!reply.summary) throw new GofError(0, 'The engine did not report the imported file');
  return reply.summary;
}
