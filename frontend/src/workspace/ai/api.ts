import { serviceUrl } from '../../engine/service';
import { readConsent, readJob, readModels, readOptions, readProbe, readRecipes, rec, type ConsentPlan, type JobState, type ModelInfo, type OptionSpec, type Probe, type Recipe } from './types';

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
      const d = rec(body.detail);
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

const post = (path: string, body: object = {}): Promise<Response> => send(path, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) });
const id = encodeURIComponent;

export async function listModels(): Promise<ModelInfo[]> {
  return readModels(await (await send('/api/models')).json());
}

export async function modelConsent(model: string): Promise<ConsentPlan> {
  return readConsent(await (await send(`/api/models/${id(model)}/consent`)).json());
}

export async function listRecipes(): Promise<Recipe[]> {
  return readRecipes(await (await send('/api/models/recipes')).json());
}

export async function modelOptions(model: string): Promise<OptionSpec[]> {
  return readOptions(rec(await (await send(`/api/models/${id(model)}`)).json()).options);
}

export async function probeModel(model: string): Promise<Probe | null> {
  return readProbe(await (await send(`/api/models/${id(model)}/probe`)).json());
}

export async function installModel(model: string, acceptLicence: boolean, acceptConflicts: boolean): Promise<void> {
  await post(`/api/models/${id(model)}/install`, { accept_license: acceptLicence, accept_conflicts: acceptConflicts });
}

export async function installProgress(model: string): Promise<JobState> {
  return { ...readJob(await (await send(`/api/models/${id(model)}/install/progress`)).json()), id: model, model, op: 'install' };
}

export async function runModel(model: string, options: object = {}): Promise<JobState> {
  return readJob(await (await post(`/api/models/${id(model)}/run`, { options, mesh: 'current' })).json());
}

export async function jobState(job: string): Promise<JobState> {
  return readJob(await (await send(`/api/models/jobs/${id(job)}`)).json());
}

export async function cancelJob(job: string): Promise<void> {
  await post(`/api/models/jobs/${id(job)}/cancel`);
}

export async function applyJob(job: string, mode: 'candidate' | 'replace'): Promise<void> {
  await post(`/api/models/jobs/${id(job)}/apply`, { mode });
}

export async function removeModel(model: string): Promise<void> {
  await send(`/api/models/${id(model)}`, { method: 'DELETE' });
}

export async function setLocalOnly(on: boolean): Promise<void> {
  await send('/api/cloud/local-only', { method: 'PUT', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ local_only: on }) });
}

export async function readLocalOnly(): Promise<boolean | null> {
  try {
    const v = rec(await (await send('/api/cloud/local-only')).json());
    return typeof v.local_only === 'boolean' ? v.local_only : null;
  } catch { return null; }
}

export async function keyStatus(): Promise<Record<string, boolean>> {
  const raw = rec(await (await send('/api/cloud/status')).json());
  const out: Record<string, boolean> = {};
  for (const k of Array.isArray(raw.providers) ? raw.providers : []) { const x = rec(k); if (typeof x.id === 'string') out[x.id] = x.configured === true; }
  return out;
}

export async function saveKey(service: string, value: string): Promise<void> {
  await send(`/api/cloud/${id(service)}/key`, { method: 'PUT', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ key: value }) });
}

export async function clearKey(service: string): Promise<void> {
  await send(`/api/cloud/${id(service)}/key`, { method: 'DELETE' });
}
