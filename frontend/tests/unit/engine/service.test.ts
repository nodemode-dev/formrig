import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('@src/engine/events', () => ({ onEngineChanged: vi.fn(), onEngineLink: vi.fn() }));

type Win = { __FRG_ENGINE__?: string; __FRG_WINDOW__?: unknown };

function json(body: unknown, status = 200, headers: Record<string, string> = {}): Response {
  return new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json', ...headers } });
}

async function load() {
  vi.resetModules();
  return import('@src/engine/service');
}

describe('engine service client', () => {
  const nativeFetch = window.fetch;

  beforeEach(() => { delete (window as unknown as Win).__FRG_ENGINE__; delete (window as unknown as Win).__FRG_WINDOW__; });
  afterEach(() => {
    window.fetch = nativeFetch;
    vi.unstubAllGlobals();
    delete (window as unknown as Win).__FRG_ENGINE__;
    delete (window as unknown as Win).__FRG_WINDOW__;
  });

  describe('call', () => {
    it('posts the command name and arguments as json', async () => {
      const fetchMock = vi.fn(async () => json({ ok: true, result: { n: 1 } }));
      vi.stubGlobal('fetch', fetchMock);
      const m = await load();
      const out = await m.call<{ n: number }>('rig.add', { bone: 'a' });
      expect(out).toEqual({ n: 1 });
      const [url, init] = fetchMock.mock.calls[0] as unknown as [string, RequestInit];
      expect(url).toBe('/api/engine/dispatch');
      expect(init.method).toBe('POST');
      expect(JSON.parse(init.body as string)).toEqual({ name: 'rig.add', args: { bone: 'a' } });
    });

    it('sends empty arguments by default', async () => {
      const fetchMock = vi.fn(async () => json({ ok: true, result: null }));
      vi.stubGlobal('fetch', fetchMock);
      const m = await load();
      await m.call('doc.new');
      const init = (fetchMock.mock.calls[0] as unknown as [string, RequestInit])[1];
      expect(JSON.parse(init.body as string)).toEqual({ name: 'doc.new', args: {} });
    });

    it('uses the injected engine address and trims one trailing slash', async () => {
      (window as unknown as Win).__FRG_ENGINE__ = 'http://127.0.0.1:9000/';
      const fetchMock = vi.fn(async () => json({ ok: true, result: 1 }));
      vi.stubGlobal('fetch', fetchMock);
      const m = await load();
      await m.call('x');
      expect((fetchMock.mock.calls[0] as unknown as [string])[0]).toBe('http://127.0.0.1:9000/api/engine/dispatch');
    });

    it('throws an EngineError carrying the code and message of a failed reply', async () => {
      vi.stubGlobal('fetch', vi.fn(async () => json({ ok: false, error: { code: 'bad_arg', message: 'bone missing' } })));
      const m = await load();
      const err = await m.call('rig.add').catch((e: unknown) => e);
      expect(err).toBeInstanceOf(m.EngineError);
      expect((err as InstanceType<typeof m.EngineError>).code).toBe('bad_arg');
      expect((err as Error).message).toBe('bone missing');
      expect((err as Error).name).toBe('EngineError');
    });

    it('maps an http error with a detail string to http_<status>', async () => {
      vi.stubGlobal('fetch', vi.fn(async () => json({ detail: 'window key missing' }, 403)));
      const m = await load();
      const err = (await m.call('x').catch((e: unknown) => e)) as InstanceType<typeof m.EngineError>;
      expect(err.code).toBe('http_403');
      expect(err.message).toBe('window key missing');
    });

    it('keeps the raw body as the message when the detail is not a string', async () => {
      vi.stubGlobal('fetch', vi.fn(async () => json({ detail: [{ msg: 'x' }] }, 422)));
      const m = await load();
      const err = (await m.call('x').catch((e: unknown) => e)) as InstanceType<typeof m.EngineError>;
      expect(err.code).toBe('http_422');
      expect(err.message).toContain('msg');
    });

    it('keeps a plain text body as the message', async () => {
      vi.stubGlobal('fetch', vi.fn(async () => new Response('upstream down', { status: 502 })));
      const m = await load();
      const err = (await m.call('x').catch((e: unknown) => e)) as InstanceType<typeof m.EngineError>;
      expect(err.code).toBe('http_502');
      expect(err.message).toBe('upstream down');
    });

    it('reports unreachable when the network fails', async () => {
      vi.stubGlobal('fetch', vi.fn(async () => { throw new TypeError('connection refused'); }));
      const m = await load();
      const err = (await m.call('x').catch((e: unknown) => e)) as InstanceType<typeof m.EngineError>;
      expect(err.code).toBe('unreachable');
      expect(err.message).toBe('connection refused');
    });
  });

  describe('catalogue', () => {
    const cat = { engine: 'e', version: '1', commands: [] };

    it('caches the first result and fetches once', async () => {
      const fetchMock = vi.fn(async () => json(cat));
      vi.stubGlobal('fetch', fetchMock);
      const m = await load();
      const a = await m.catalogue();
      const b = await m.catalogue();
      expect(a).toEqual(cat);
      expect(b).toBe(a);
      expect(fetchMock).toHaveBeenCalledTimes(1);
    });

    it('refetches when asked for a fresh copy', async () => {
      const fetchMock = vi.fn(async () => json(cat));
      vi.stubGlobal('fetch', fetchMock);
      const m = await load();
      await m.catalogue();
      await m.catalogue(true);
      expect(fetchMock).toHaveBeenCalledTimes(2);
    });

    it('drops a failed fetch from the cache so the next call retries', async () => {
      const fetchMock = vi.fn()
        .mockRejectedValueOnce(new TypeError('down'))
        .mockResolvedValueOnce(json(cat));
      vi.stubGlobal('fetch', fetchMock);
      const m = await load();
      await expect(m.catalogue()).rejects.toMatchObject({ code: 'unreachable' });
      await new Promise((r) => setTimeout(r, 0));
      await expect(m.catalogue()).resolves.toEqual(cat);
      expect(fetchMock).toHaveBeenCalledTimes(2);
    });

    it('raises an http error for a non ok catalogue response', async () => {
      vi.stubGlobal('fetch', vi.fn(async () => json({ detail: 'nope' }, 401)));
      const m = await load();
      await expect(m.catalogue()).rejects.toMatchObject({ code: 'http_401', message: 'nope' });
    });
  });

  describe('fetchGlb', () => {
    it('returns null for 204', async () => {
      vi.stubGlobal('fetch', vi.fn(async () => new Response(null, { status: 204 })));
      const m = await load();
      expect(await m.fetchGlb()).toBeNull();
    });

    it('returns null for an empty body', async () => {
      vi.stubGlobal('fetch', vi.fn(async () => new Response(new Uint8Array(0), { status: 200 })));
      const m = await load();
      expect(await m.fetchGlb()).toBeNull();
    });

    it('returns the bytes with the epoch header', async () => {
      vi.stubGlobal('fetch', vi.fn(async () => new Response(new Uint8Array([1, 2, 3]), { status: 200, headers: { 'x-frg-epoch': '42' } })));
      const m = await load();
      const out = await m.fetchGlb();
      expect(out?.epoch).toBe(42);
      expect(Array.from(new Uint8Array(out!.bytes))).toEqual([1, 2, 3]);
    });

    it('defaults the epoch to 0 without the header', async () => {
      vi.stubGlobal('fetch', vi.fn(async () => new Response(new Uint8Array([9]), { status: 200 })));
      const m = await load();
      expect((await m.fetchGlb())?.epoch).toBe(0);
    });

    it('raises on an error status', async () => {
      vi.stubGlobal('fetch', vi.fn(async () => new Response('x', { status: 500 })));
      const m = await load();
      await expect(m.fetchGlb()).rejects.toMatchObject({ code: 'http_500' });
    });
  });

  describe('upload', () => {
    it('posts the file as form data with the purpose', async () => {
      const fetchMock = vi.fn(async () => json({ ok: true, result: { path: 'a' } }));
      vi.stubGlobal('fetch', fetchMock);
      const m = await load();
      const out = await m.upload(new File(['abc'], 'rig.frg'), 'clip');
      expect(out).toEqual({ path: 'a' });
      const [url, init] = fetchMock.mock.calls[0] as unknown as [string, RequestInit];
      expect(url).toBe('/api/engine/upload?purpose=clip');
      expect(init.method).toBe('POST');
      expect((init.body as FormData).get('file')).toBeInstanceOf(File);
      expect(((init.body as FormData).get('file') as File).name).toBe('rig.frg');
    });

    it('defaults the purpose to open', async () => {
      const fetchMock = vi.fn(async () => json({ ok: true, result: null }));
      vi.stubGlobal('fetch', fetchMock);
      const m = await load();
      await m.upload(new File(['x'], 'a.bin'));
      expect((fetchMock.mock.calls[0] as unknown as [string])[0]).toContain('purpose=open');
    });
  });

  describe('recent and version', () => {
    it('returns the recent items', async () => {
      const items = [{ path: 'a', name: 'a', kind: 'model', time: 1 }];
      vi.stubGlobal('fetch', vi.fn(async () => json({ items })));
      const m = await load();
      expect(await m.recent()).toEqual(items);
    });

    it('returns an empty list on failure, a bad status or a bad shape', async () => {
      const m = await load();
      vi.stubGlobal('fetch', vi.fn(async () => { throw new Error('x'); }));
      expect(await m.recent()).toEqual([]);
      vi.stubGlobal('fetch', vi.fn(async () => json({}, 500)));
      expect(await m.recent()).toEqual([]);
      vi.stubGlobal('fetch', vi.fn(async () => json({ items: 'nope' })));
      expect(await m.recent()).toEqual([]);
    });

    it('returns the version or null when unavailable', async () => {
      const m = await load();
      vi.stubGlobal('fetch', vi.fn(async () => json({ app: 'FormRig', version: '1.2.3' })));
      expect(await m.fetchVersion()).toEqual({ app: 'FormRig', version: '1.2.3' });
      vi.stubGlobal('fetch', vi.fn(async () => json({}, 500)));
      expect(await m.fetchVersion()).toBeNull();
      vi.stubGlobal('fetch', vi.fn(async () => { throw new Error('x'); }));
      expect(await m.fetchVersion()).toBeNull();
    });

    it('builds service urls from the injected base', async () => {
      (window as unknown as Win).__FRG_ENGINE__ = 'http://h:1/';
      const m = await load();
      expect(m.serviceUrl('/api/x')).toBe('http://h:1/api/x');
    });
  });

  describe('window token', () => {
    function installNative() {
      const native = vi.fn(async (_i: RequestInfo | URL, _init?: RequestInit) => json({ ok: true, result: null }));
      window.fetch = native as unknown as typeof window.fetch;
      return native;
    }

    it('adds the window header to same origin api requests', async () => {
      (window as unknown as Win).__FRG_WINDOW__ = 'tok123';
      const native = installNative();
      await load();
      await window.fetch('/api/version');
      const init = native.mock.calls[0][1] as RequestInit;
      expect(new Headers(init.headers).get('x-frg-window')).toBe('tok123');
    });

    it('keeps headers already on the request', async () => {
      (window as unknown as Win).__FRG_WINDOW__ = 'tok';
      const native = installNative();
      await load();
      await window.fetch('/api/x', { headers: { 'content-type': 'application/json' } });
      const h = new Headers((native.mock.calls[0][1] as RequestInit).headers);
      expect(h.get('content-type')).toBe('application/json');
      expect(h.get('x-frg-window')).toBe('tok');
    });

    it('does not attach the key to other origins', async () => {
      (window as unknown as Win).__FRG_WINDOW__ = 'tok';
      const native = installNative();
      await load();
      await window.fetch('https://example.org/api/x');
      expect(native.mock.calls[0][1]).toBeUndefined();
    });

    it('does not attach the key to paths outside api', async () => {
      (window as unknown as Win).__FRG_WINDOW__ = 'tok';
      const native = installNative();
      await load();
      await window.fetch('/assets/app.js');
      expect(native.mock.calls[0][1]).toBeUndefined();
    });

    it('leaves fetch alone without a token or with a non string token', async () => {
      const native = installNative();
      const before = window.fetch;
      await load();
      expect(window.fetch).toBe(before);
      (window as unknown as Win).__FRG_WINDOW__ = 5;
      await load();
      expect(window.fetch).toBe(before);
      (window as unknown as Win).__FRG_WINDOW__ = '';
      await load();
      expect(window.fetch).toBe(before);
      expect(native).not.toHaveBeenCalled();
    });
  });
});
