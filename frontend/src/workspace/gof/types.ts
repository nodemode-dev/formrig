import { readReturns, type Returned } from './returns';

export interface Target {
  id: string;
  label: string;
  format: 'glb' | 'fbx';
  port: number | null;
}

export const TARGETS: Target[] = [
  { id: 'formcraft', label: 'formcraft', format: 'glb', port: 8290 },
  { id: 'formfabric', label: 'formfabric', format: 'glb', port: 8280 },
  { id: 'formsurface', label: 'formsurface', format: 'glb', port: 8766 },
  { id: 'blender', label: 'Blender', format: 'glb', port: null },
  { id: 'unity', label: 'Unity', format: 'fbx', port: null },
  { id: 'unreal', label: 'Unreal', format: 'fbx', port: null },
  { id: 'any', label: 'Any app', format: 'glb', port: null },
];

export interface Received {
  file: string;
  name: string;
  format: string;
  target: string;
  sent: number;
  vertices: number;
  triangles: number;
  present: boolean;
  imported: boolean;
}

export interface GofState {
  folder: string;
  exists: boolean;
  received: Received[];
  sendFolder: string;
  formats: Record<string, 'glb' | 'fbx'>;
  running: Record<string, boolean>;
  installed: Record<string, boolean>;
  returns: Returned[];
}

export interface SendReply { path: string; file: string; format: string; skin: boolean; joints: number; fixed: string[] }

const rec = (v: unknown): Record<string, unknown> => (v && typeof v === 'object' && !Array.isArray(v) ? (v as Record<string, unknown>) : {});
const str = (v: unknown, d = ''): string => (typeof v === 'string' ? v : d);
const num = (v: unknown): number => (typeof v === 'number' && Number.isFinite(v) ? v : 0);

export function readState(raw: unknown): GofState {
  const r = rec(raw);
  const inbox = rec(r.receive);
  const outbox = rec(r.send);
  const entries = Array.isArray(inbox.entries) ? inbox.entries : [];
  const received: Received[] = [];
  for (const item of entries) {
    const e = rec(item);
    const file = str(e.file);
    if (!file) continue;
    received.push({
      file,
      name: str(e.name, file.replace(/\.[^.]+$/, '')),
      format: str(e.format, file.split('.').pop() ?? '').toLowerCase(),
      target: str(e.target),
      sent: num(e.sent),
      vertices: num(e.vertices),
      triangles: num(e.triangles),
      present: e.present !== false,
      imported: e.imported === true,
    });
  }
  const formats: Record<string, 'glb' | 'fbx'> = {};
  const running: Record<string, boolean> = {};
  const installed: Record<string, boolean> = {};
  for (const item of Array.isArray(r.targets) ? r.targets : []) {
    const t = rec(item);
    const id = str(t.id);
    if (!id) continue;
    formats[id] = str(t.format) === 'fbx' ? 'fbx' : 'glb';
    if (typeof t.running === 'boolean') running[id] = t.running;
    if (typeof t.installed === 'boolean') installed[id] = t.installed;
  }
  return { folder: str(inbox.folder), exists: inbox.exists !== false, received, sendFolder: str(outbox.folder), formats, running, installed, returns: readReturns(r.returns) };
}

export function readSent(raw: unknown): SendReply {
  const r = rec(raw);
  const e = rec(r.entry);
  return {
    path: str(r.path),
    file: str(e.file),
    format: str(e.format),
    skin: e.skin === true,
    joints: num(e.joints),
    fixed: Array.isArray(r.fixed) ? r.fixed.filter((x): x is string => typeof x === 'string') : [],
  };
}
