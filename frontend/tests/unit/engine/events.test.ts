import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

interface Captured { url: string; handlers: { open(): void; message(d: string): void; error(r: boolean): void }; close: ReturnType<typeof vi.fn> }

let opened: Captured[] = [];

vi.mock('@src/engine/sse', () => ({
  openStream: (url: string, handlers: Captured['handlers']) => {
    const close = vi.fn();
    opened.push({ url, handlers, close });
    return { close };
  },
}));

async function fresh() {
  vi.resetModules();
  opened = [];
  return import('@src/engine/events');
}

describe('engine events', () => {
  beforeEach(() => { opened = []; });
  afterEach(() => { delete (window as unknown as { __FRG_ENGINE__?: string }).__FRG_ENGINE__; });

  it('does not open a stream until someone listens', async () => {
    await fresh();
    expect(opened).toHaveLength(0);
  });

  it('opens one stream for several listeners', async () => {
    const m = await fresh();
    m.onEngineChanged(() => undefined);
    m.onEngineChanged(() => undefined);
    m.onEngineLink(() => undefined);
    expect(opened).toHaveLength(1);
    expect(opened[0].url).toBe('/api/events');
  });

  it('prefixes the url with the injected engine address without a trailing slash', async () => {
    (window as unknown as { __FRG_ENGINE__?: string }).__FRG_ENGINE__ = 'http://127.0.0.1:8270/';
    const m = await fresh();
    m.onEngineChanged(() => undefined);
    expect(opened[0].url).toBe('http://127.0.0.1:8270/api/events');
  });

  it('delivers engine.changed messages with epoch and name', async () => {
    const m = await fresh();
    const cb = vi.fn();
    m.onEngineChanged(cb);
    opened[0].handlers.message(JSON.stringify({ type: 'engine.changed', epoch: 7, name: 'rig.add' }));
    expect(cb).toHaveBeenCalledWith({ type: 'engine.changed', epoch: 7, name: 'rig.add' });
  });

  it('defaults a missing epoch to 0 and a missing name to empty', async () => {
    const m = await fresh();
    const cb = vi.fn();
    m.onEngineChanged(cb);
    opened[0].handlers.message(JSON.stringify({ type: 'engine.changed' }));
    expect(cb).toHaveBeenCalledWith({ type: 'engine.changed', epoch: 0, name: '' });
  });

  it('coerces a string epoch to a number', async () => {
    const m = await fresh();
    const cb = vi.fn();
    m.onEngineChanged(cb);
    opened[0].handlers.message(JSON.stringify({ type: 'engine.changed', epoch: '12', name: 3 }));
    expect(cb).toHaveBeenCalledWith({ type: 'engine.changed', epoch: 12, name: '3' });
  });

  it('ignores other event types and malformed json', async () => {
    const m = await fresh();
    const cb = vi.fn();
    m.onEngineChanged(cb);
    opened[0].handlers.message(JSON.stringify({ type: 'ping' }));
    opened[0].handlers.message('not json');
    expect(cb).not.toHaveBeenCalled();
  });

  it('stops delivering to an unsubscribed listener', async () => {
    const m = await fresh();
    const a = vi.fn();
    const b = vi.fn();
    const off = m.onEngineChanged(a);
    m.onEngineChanged(b);
    off();
    opened[0].handlers.message(JSON.stringify({ type: 'engine.changed', epoch: 1, name: 'x' }));
    expect(a).not.toHaveBeenCalled();
    expect(b).toHaveBeenCalledTimes(1);
  });

  it('reports the current link state to a new link listener at once', async () => {
    const m = await fresh();
    const cb = vi.fn();
    m.onEngineLink(cb);
    expect(cb).toHaveBeenCalledWith('connecting');
  });

  it('moves the link to up on open and to down on a refusal', async () => {
    const m = await fresh();
    const cb = vi.fn();
    m.onEngineLink(cb);
    opened[0].handlers.open();
    opened[0].handlers.error(true);
    expect(cb.mock.calls.map((c) => c[0])).toEqual(['connecting', 'up', 'down']);
  });

  it('moves the link back to connecting on a transient error', async () => {
    const m = await fresh();
    const cb = vi.fn();
    m.onEngineLink(cb);
    opened[0].handlers.open();
    opened[0].handlers.error(false);
    expect(cb.mock.calls.map((c) => c[0])).toEqual(['connecting', 'up', 'connecting']);
  });

  it('does not repeat a link state it is already in', async () => {
    const m = await fresh();
    const cb = vi.fn();
    m.onEngineLink(cb);
    opened[0].handlers.open();
    opened[0].handlers.open();
    opened[0].handlers.message(JSON.stringify({ type: 'other' }));
    expect(cb.mock.calls.map((c) => c[0])).toEqual(['connecting', 'up']);
  });

  it('marks the link up when any message arrives', async () => {
    const m = await fresh();
    const cb = vi.fn();
    m.onEngineLink(cb);
    opened[0].handlers.message('garbage');
    expect(cb).toHaveBeenLastCalledWith('up');
  });

  it('gives a late link listener the state reached so far', async () => {
    const m = await fresh();
    m.onEngineChanged(() => undefined);
    opened[0].handlers.error(true);
    const late = vi.fn();
    m.onEngineLink(late);
    expect(late).toHaveBeenCalledWith('down');
    expect(opened).toHaveLength(1);
  });
});
