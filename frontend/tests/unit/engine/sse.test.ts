import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { openStream } from '@src/engine/sse';

function sseResponse(chunks: string[], status = 200): Response {
  const encoder = new TextEncoder();
  const body = new ReadableStream<Uint8Array>({
    start(controller) {
      for (const c of chunks) controller.enqueue(encoder.encode(c));
      controller.close();
    },
  });
  return new Response(status === 200 ? body : null, { status });
}

function handlers() {
  return { open: vi.fn(), message: vi.fn(), error: vi.fn() };
}

describe('openStream', () => {
  beforeEach(() => { vi.useFakeTimers(); });
  afterEach(() => { vi.useRealTimers(); vi.unstubAllGlobals(); });

  it('requests the url with the event-stream accept header and no caching', async () => {
    const fetchMock = vi.fn(async () => sseResponse([]));
    vi.stubGlobal('fetch', fetchMock);
    const s = openStream('/api/events', handlers());
    await vi.advanceTimersByTimeAsync(0);
    s.close();
    const [url, init] = fetchMock.mock.calls[0] as unknown as [string, RequestInit];
    expect(url).toBe('/api/events');
    expect(init.cache).toBe('no-store');
    expect((init.headers as Record<string, string>).accept).toBe('text/event-stream');
  });

  it('reports open and delivers each data block as a message', async () => {
    vi.stubGlobal('fetch', vi.fn(async () => sseResponse(['data: one\n\n', 'data: two\n\n'])));
    const h = handlers();
    const s = openStream('/e', h);
    await vi.advanceTimersByTimeAsync(0);
    s.close();
    expect(h.open).toHaveBeenCalledTimes(1);
    expect(h.message.mock.calls.map((c) => c[0])).toEqual(['one', 'two']);
  });

  it('joins multi line data with newlines and strips one leading space only', async () => {
    vi.stubGlobal('fetch', vi.fn(async () => sseResponse(['data: a\ndata:  b\ndata:c\n\n'])));
    const h = handlers();
    const s = openStream('/e', h);
    await vi.advanceTimersByTimeAsync(0);
    s.close();
    expect(h.message).toHaveBeenCalledWith('a\n b\nc');
  });

  it('reassembles a block split across chunks', async () => {
    vi.stubGlobal('fetch', vi.fn(async () => sseResponse(['data: hel', 'lo\n', '\ndata: next\n\n'])));
    const h = handlers();
    const s = openStream('/e', h);
    await vi.advanceTimersByTimeAsync(0);
    s.close();
    expect(h.message.mock.calls.map((c) => c[0])).toEqual(['hello', 'next']);
  });

  it('ignores comment blocks, other fields and empty data', async () => {
    vi.stubGlobal('fetch', vi.fn(async () => sseResponse([': ping\n\n', 'event: x\nid: 4\n\n', 'data:\n\n', 'data: real\n\n'])));
    const h = handlers();
    const s = openStream('/e', h);
    await vi.advanceTimersByTimeAsync(0);
    s.close();
    expect(h.message.mock.calls.map((c) => c[0])).toEqual(['real']);
  });

  it('keeps an incomplete trailing block undelivered', async () => {
    vi.stubGlobal('fetch', vi.fn(async () => sseResponse(['data: done\n\ndata: partial'])));
    const h = handlers();
    const s = openStream('/e', h);
    await vi.advanceTimersByTimeAsync(0);
    s.close();
    expect(h.message.mock.calls.map((c) => c[0])).toEqual(['done']);
  });

  it('reports a refused error for a non ok response and retries after 1500 ms', async () => {
    const fetchMock = vi.fn(async () => sseResponse([], 403));
    vi.stubGlobal('fetch', fetchMock);
    const h = handlers();
    const s = openStream('/e', h);
    await vi.advanceTimersByTimeAsync(0);
    expect(h.error).toHaveBeenCalledWith(true);
    expect(h.open).not.toHaveBeenCalled();
    expect(fetchMock).toHaveBeenCalledTimes(1);
    await vi.advanceTimersByTimeAsync(1499);
    expect(fetchMock).toHaveBeenCalledTimes(1);
    await vi.advanceTimersByTimeAsync(1);
    expect(fetchMock).toHaveBeenCalledTimes(2);
    s.close();
  });

  it('reports a not refused error when the network fails', async () => {
    vi.stubGlobal('fetch', vi.fn(async () => { throw new TypeError('offline'); }));
    const h = handlers();
    const s = openStream('/e', h);
    await vi.advanceTimersByTimeAsync(0);
    s.close();
    expect(h.error).toHaveBeenCalledWith(false);
    expect(h.open).not.toHaveBeenCalled();
  });

  it('reconnects when the server ends the stream', async () => {
    const fetchMock = vi.fn(async () => sseResponse(['data: x\n\n']));
    vi.stubGlobal('fetch', fetchMock);
    const h = handlers();
    const s = openStream('/e', h);
    await vi.advanceTimersByTimeAsync(0);
    expect(h.error).toHaveBeenCalledWith(false);
    await vi.advanceTimersByTimeAsync(1500);
    expect(fetchMock).toHaveBeenCalledTimes(2);
    expect(h.open).toHaveBeenCalledTimes(2);
    s.close();
  });

  it('stops retrying after close', async () => {
    const fetchMock = vi.fn(async () => sseResponse([], 500));
    vi.stubGlobal('fetch', fetchMock);
    const h = handlers();
    const s = openStream('/e', h);
    await vi.advanceTimersByTimeAsync(0);
    s.close();
    await vi.advanceTimersByTimeAsync(10000);
    expect(fetchMock).toHaveBeenCalledTimes(1);
    expect(h.error).toHaveBeenCalledTimes(1);
  });

  it('aborts the pending request on close and stays silent', async () => {
    let signal: AbortSignal | undefined;
    vi.stubGlobal('fetch', vi.fn((_u: string, init: RequestInit) => {
      signal = init.signal as AbortSignal;
      return new Promise<Response>((_res, rej) => signal?.addEventListener('abort', () => rej(new DOMException('aborted', 'AbortError'))));
    }));
    const h = handlers();
    const s = openStream('/e', h);
    await vi.advanceTimersByTimeAsync(0);
    s.close();
    await vi.advanceTimersByTimeAsync(5000);
    expect(signal?.aborted).toBe(true);
    expect(h.error).not.toHaveBeenCalled();
  });
});
