export type PaintChannel = 'weights' | 'mask' | 'blend';

export const CHANNELS: PaintChannel[] = ['weights', 'mask', 'blend'];
export const CHANNEL_LABEL: Record<PaintChannel, string> = { weights: 'Weights', mask: 'Layer mask', blend: 'Blend mask' };

export const BASE_LAYER = -1;

export type LayerMode = 'over' | 'add' | 'replace_influences';

export const MODES: Array<[LayerMode, string]> = [['over', 'Over'], ['add', 'Add'], ['replace_influences', 'Replace influences']];

export interface LayerRow {
  index: number;
  name: string;
  enabled: boolean;
  opacity: number;
  mode: string;
  locked: number[];
  influences: number[];
  hasMask: boolean;
  hasBlend: boolean;
  coverage: number;
}

export interface MeshLayers {
  mesh: number;
  vertices: number;
  active: number;
  layers: LayerRow[];
  blendPainted: boolean;
}

type Rec = Record<string, unknown>;

const rec = (v: unknown): Rec => (v && typeof v === 'object' && !Array.isArray(v) ? (v as Rec) : {});
const num = (v: unknown, d = 0): number => (typeof v === 'number' && Number.isFinite(v) ? v : d);
const str = (v: unknown, d = ''): string => (typeof v === 'string' ? v : d);

export function readMeshLayers(raw: unknown): MeshLayers | null {
  const r = rec(raw);
  if (typeof r.mesh !== 'number') return null;
  const layers = (Array.isArray(r.layers) ? r.layers : []).map((item, i): LayerRow => {
    const l = rec(item);
    return {
      index: num(l.index, i),
      name: str(l.name),
      enabled: l.enabled !== false,
      opacity: num(l.opacity, 1),
      mode: str(l.mode, 'over'),
      locked: (Array.isArray(l.locked_influences) ? l.locked_influences : []).filter((x): x is number => typeof x === 'number'),
      influences: (Array.isArray(l.influences) ? l.influences : []).filter((x): x is number => typeof x === 'number'),
      hasMask: l.has_mask === true,
      hasBlend: l.has_blend === true,
      coverage: num(l.coverage),
    };
  });
  return { mesh: r.mesh, vertices: num(r.vertices), active: num(r.active, BASE_LAYER), layers, blendPainted: r.blend_painted === true };
}

export function readLayerList(raw: unknown): MeshLayers[] {
  const list = rec(raw).meshes;
  if (!Array.isArray(list)) return [];
  return list.map(readMeshLayers).filter((x): x is MeshLayers => x !== null);
}

export function readReply(raw: unknown): MeshLayers | null {
  return readMeshLayers(rec(raw).layers);
}

export function decodeMask(b64: string): Float32Array | null {
  try {
    const bin = atob(b64);
    if (bin.length === 0 || bin.length % 4 !== 0) return null;
    const bytes = new Uint8Array(bin.length);
    for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
    return new Float32Array(bytes.buffer);
  } catch { return null; }
}
