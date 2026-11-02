import { serviceUrl } from '../../engine/service';
import type { WeightData } from './types';

export async function fetchWeights(joint: number): Promise<WeightData | null> {
  const response = await fetch(serviceUrl(`/api/engine/weights?joint=${joint}`), { cache: 'no-store' });
  if (response.status === 204) return null;
  if (!response.ok) throw new Error(`weights ${response.status}`);
  const bytes = await response.arrayBuffer();
  if (bytes.byteLength === 0 || bytes.byteLength % 4 !== 0) return null;
  const counts = (response.headers.get('x-frg-counts') ?? '').split(',').filter(Boolean).map(Number);
  return { epoch: Number(response.headers.get('x-frg-epoch') ?? 0), counts, data: new Float32Array(bytes) };
}
