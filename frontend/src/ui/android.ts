export type FormFactor = 'desktop' | 'tablet' | 'phone';

interface Platform { os?: string; form?: string; keyboard?: boolean }

interface Bridge {
  save(token: string, path: string, name: string, mime: string): void;
  termuxProbe(token: string): void;
  termuxAllow(token: string): void;
  termuxStart(token: string, id: string): void;
}

type Win = Window & {
  __FORM_PLATFORM__?: Platform;
  FormrigAndroid?: Bridge;
  __formrigAndroidDone?: (token: string, text: string) => void;
  __formrigOpen?: (paths: string[]) => void;
};

const WAIT_MS = 120000;
const waiting = new Map<string, (text: string) => void>();
let serial = 0;

const platform = (): Platform | undefined => (window as Win).__FORM_PLATFORM__;

export const onAndroid = (): boolean => platform()?.os === 'android';

export function formFactor(): FormFactor {
  const form = platform()?.form;
  return form === 'desktop' || form === 'tablet' ? form : 'phone';
}

export const bridge = (): Bridge | undefined => (window as Win).FormrigAndroid;

export function ask(send: (token: string) => void, wait = WAIT_MS): Promise<string> {
  const token = `t${++serial}`;
  return new Promise((done) => {
    const timer = window.setTimeout(() => { waiting.delete(token); done(''); }, wait);
    waiting.set(token, (text) => { window.clearTimeout(timer); done(text); });
    send(token);
  });
}

const MIME: Record<string, string> = { frig: 'application/x-formrig', glb: 'model/gltf-binary', gltf: 'model/gltf+json', vrm: 'model/vrm', fbx: 'model/vnd.fbx', bvh: 'application/octet-stream', usd: 'application/octet-stream', usda: 'text/plain', usdc: 'application/octet-stream' };

export async function saveToDevice(path: string): Promise<string> {
  const b = bridge();
  if (!b) return '';
  const name = path.split(/[\\/]/).pop() ?? path;
  return ask((t) => b.save(t, path, name, MIME[name.split('.').pop()?.toLowerCase() ?? ''] ?? 'application/octet-stream'));
}

function paint(): void {
  const root = document.documentElement;
  const form = formFactor();
  if (root.getAttribute('data-platform') !== 'android') root.setAttribute('data-platform', 'android');
  if (root.getAttribute('data-form') !== form) root.setAttribute('data-form', form);
  root.toggleAttribute('data-keys', platform()?.keyboard === true);
}

export function mountAndroid(open: (path: string) => void): void {
  if (!onAndroid()) return;
  const w = window as Win;
  w.__formrigAndroidDone = (token, text) => {
    const cb = waiting.get(token);
    waiting.delete(token);
    cb?.(text);
  };
  w.__formrigOpen = (paths) => { for (const path of paths) open(path); };
  paint();
  window.addEventListener('form-platform', paint);
}
