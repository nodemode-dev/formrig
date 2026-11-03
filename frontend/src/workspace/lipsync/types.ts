import { readLicenceParts, type LicencePart } from '../face/licence-parts';

export type Method = 'basic' | 'rhubarb' | 'audio2face';

export const METHODS: Method[] = ['basic', 'rhubarb', 'audio2face'];

export const METHOD_LABEL: Record<Method, string> = { basic: 'Basic', rhubarb: 'Rhubarb', audio2face: 'Audio2Face-3D' };

export const METHOD_ADDON: Record<Method, string | null> = { basic: null, rhubarb: 'rhubarb', audio2face: 'audio2face' };

export interface Cue { start: number; end: number; value: string }

export interface Track { clip: number; audio: string; offset: number; source: string; cues: Cue[] }

export interface AddonInfo {
  id: string;
  name: string;
  licenseName: string;
  licenseUrl: string;
  parts: LicencePart[];
  sizeMb: number;
  installed: boolean;
  available: boolean;
  ready: boolean | null;
  note: string;
}

export interface ClipRow { index: number; name: string; duration: number }

const num = (v: unknown, d = 0): number => (typeof v === 'number' && Number.isFinite(v) ? v : d);
const str = (v: unknown, d = ''): string => (typeof v === 'string' ? v : d);
const rec = (v: unknown): Record<string, unknown> => (v && typeof v === 'object' ? (v as Record<string, unknown>) : {});

export function readCues(raw: unknown): Cue[] {
  if (!Array.isArray(raw)) return [];
  const out: Cue[] = [];
  for (const c of raw) {
    const r = rec(c);
    const start = num(r.start, NaN);
    const end = num(r.end, NaN);
    if (!Number.isFinite(start) || !Number.isFinite(end)) continue;
    out.push({ start, end, value: str(r.value, 'X') });
  }
  return out;
}

export function readTracks(raw: unknown): Track[] {
  const list = Array.isArray(raw) ? raw : rec(raw).tracks;
  if (!Array.isArray(list)) return [];
  const out: Track[] = [];
  for (const item of list) {
    const r = rec(item);
    if (typeof r.clip !== 'number') continue;
    out.push({ clip: r.clip, audio: str(r.audio), offset: num(r.offset), source: str(r.source, 'basic'), cues: readCues(r.cues) });
  }
  return out;
}

export function readAddons(raw: unknown): AddonInfo[] {
  const list = Array.isArray(raw) ? raw : rec(raw).addons ?? rec(raw).items;
  if (!Array.isArray(list)) return [];
  const out: AddonInfo[] = [];
  for (const item of list) {
    const r = rec(item);
    const s = rec(r.status);
    const id = str(r.id);
    if (!id) continue;
    const installed = typeof s.installed === 'boolean' ? s.installed : r.installed === true || s.state === 'installed' || r.status === 'installed';
    const available = typeof s.installable === 'boolean' ? s.installable : typeof s.available === 'boolean' ? s.available : r.available !== false;
    out.push({
      id,
      name: str(r.name, id),
      licenseName: str(r.license_name ?? r.licenseName ?? r.license),
      licenseUrl: str(r.license_url ?? r.licenseUrl),
      parts: readLicenceParts(r.license_parts),
      sizeMb: num(r.size_mb ?? r.sizeMb),
      installed,
      available,
      ready: typeof s.ready === 'boolean' ? s.ready : typeof r.ready === 'boolean' ? r.ready : installed && s.message === 'ready' ? true : null,
      note: str(s.message ?? s.note ?? s.detail ?? r.message),
    });
  }
  return out;
}

export function trackFor(tracks: Track[], clip: number): Track | null {
  return clip < 0 ? null : tracks.find((tr) => tr.clip === clip) ?? null;
}

export function baseName(path: string): string {
  const cut = Math.max(path.lastIndexOf('/'), path.lastIndexOf('\\'));
  return cut >= 0 ? path.slice(cut + 1) : path;
}

export function seconds(v: number): string {
  return `${v.toFixed(2)} s`;
}
