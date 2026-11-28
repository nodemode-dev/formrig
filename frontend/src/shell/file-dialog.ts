import { serviceUrl } from '../engine/service';

export type PathKind = 'project' | 'model' | 'glb' | 'gltf' | 'vrm' | 'bvh' | 'fbx' | 'usd' | 'weights' | 'mayaxml' | 'mayajson';

const FILTERS: Record<PathKind, Array<{ name: string; extensions: string[] }>> = {
  project: [{ name: 'FormRig project', extensions: ['frig'] }],
  model: [{ name: 'Character or mesh', extensions: ['glb', 'gltf', 'fbx', 'obj', 'vrm', 'ply', 'stl'] }, { name: 'BVH motion for Retarget', extensions: ['bvh'] }],
  glb: [{ name: 'GLB', extensions: ['glb'] }],
  gltf: [{ name: 'glTF', extensions: ['gltf'] }],
  vrm: [{ name: 'VRM', extensions: ['vrm'] }],
  bvh: [{ name: 'BVH', extensions: ['bvh'] }],
  fbx: [{ name: 'FBX', extensions: ['fbx'] }],
  usd: [{ name: 'OpenUSD', extensions: ['usd', 'usdc', 'usda'] }],
  weights: [{ name: 'Weight file', extensions: ['json', 'xml'] }],
  mayaxml: [{ name: 'Maya XML weights', extensions: ['xml'] }],
  mayajson: [{ name: 'Maya JSON weights', extensions: ['json'] }],
};

const SUFFIX: Partial<Record<PathKind, string>> = { project: '.frig', glb: '.glb', gltf: '.gltf', vrm: '.vrm', bvh: '.bvh', fbx: '.fbx', weights: '.frweights.json', mayaxml: '.xml', mayajson: '.json' };

export const MODEL_EXT = /\.(glb|gltf|fbx|obj|vrm|ply|stl)$/i;
export const PROJECT_EXT = /\.frig$/i;
export const MOTION_EXT = /\.bvh$/i;
export const nativeDialogs = (): boolean => '__TAURI_INTERNALS__' in window;

async function invoke<T>(cmd: string, args: Record<string, unknown>): Promise<T> {
  const core = await import('@tauri-apps/api/core');
  return core.invoke<T>(cmd, args);
}

export async function pickOpen(kind: 'project' | 'model' | 'weights'):Promise<string | null> {
  const chosen = await invoke<string | null>('plugin:dialog|open', { options: { multiple: false, directory: false, filters: FILTERS[kind] } });
  return typeof chosen === 'string' ? chosen : null;
}

export async function pickSave(kind: Exclude<PathKind, 'model'>, current: string | null, fallback: string): Promise<string | null> {
  const chosen = await invoke<string | null>('plugin:dialog|save', { options: { filters: FILTERS[kind], defaultPath: current ?? fallback } });
  if (typeof chosen !== 'string' || !chosen) return null;
  const suffix = SUFFIX[kind] ?? '';
  return suffix && !chosen.toLowerCase().endsWith(suffix) ? `${chosen}${suffix}` : chosen;
}

export function pickBrowserFile(accept: string): Promise<File | null> {
  return new Promise((resolve) => {
    const input = document.createElement('input');
    input.type = 'file';
    input.accept = accept;
    input.addEventListener('change', () => resolve(input.files?.[0] ?? null), { once: true });
    input.addEventListener('cancel', () => resolve(null), { once: true });
    input.click();
  });
}

let dataDir: Promise<string> | null = null;

export function exportFolder(): Promise<string> {
  dataDir ??= fetch(serviceUrl('/api/capabilities'), { cache: 'no-store' })
    .then((r) => (r.ok ? (r.json() as Promise<{ dataDir?: string }>) : {}))
    .then((b) => ((b as { dataDir?: string }).dataDir ?? ''))
    .catch(() => '');
  return dataDir.then((d) => {
    if (!d) return '';
    return `${d.replace(/[\\/]$/, '')}${d.includes('\\') ? '\\' : '/'}Exports${d.includes('\\') ? '\\' : '/'}`;
  });
}
