import { serviceUrl } from '../../engine/service';

export interface StoredFile { name: string; path: string; bytes: number }

let picker: HTMLInputElement | null = null;

export function pickFiles(multiple: boolean, accept: string): Promise<File[]> {
  return new Promise((resolve) => {
    const input = picker ?? (picker = document.createElement('input'));
    input.type = 'file';
    input.hidden = true;
    input.accept = accept;
    input.multiple = multiple;
    input.value = '';
    input.onchange = () => resolve(Array.from(input.files ?? []));
    input.oncancel = () => resolve([]);
    input.click();
  });
}

export async function storeFile(file: File, kind: 'motion' | 'audio' | 'weights' = 'motion'): Promise<StoredFile> {
  const form = new FormData();
  form.append('file', file, file.name);
  let response: Response;
  try { response = await fetch(serviceUrl(`/api/files/store?kind=${kind}`), { method: 'POST', body: form }); } catch (err) { throw new Error(err instanceof Error ? err.message : String(err)); }
  let body: { detail?: unknown; path?: unknown; name?: unknown; bytes?: unknown } = {};
  try { body = (await response.json()) as typeof body; } catch { body = {}; }
  if (!response.ok) throw new Error(typeof body.detail === 'string' ? body.detail : response.statusText);
  if (typeof body.path !== 'string' || !body.path) throw new Error('the service did not return a path');
  return { name: typeof body.name === 'string' ? body.name : file.name, path: body.path, bytes: typeof body.bytes === 'number' ? body.bytes : file.size };
}
