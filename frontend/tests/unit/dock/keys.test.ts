import { afterEach, describe, expect, it, vi } from 'vitest';

async function load(platform: string) {
  vi.resetModules();
  vi.stubGlobal('navigator', { platform, userAgent: platform });
  return import('@src/dock/keys');
}

const ev = (init: KeyboardEventInit & { code: string }) => new KeyboardEvent('keydown', { bubbles: true, cancelable: true, ...init });

afterEach(() => { vi.unstubAllGlobals(); document.body.innerHTML = ''; });

describe('dock chord', () => {
  it('is ctrl+J off the Mac', async () => {
    const { isChord, chordLabel } = await load('Linux x86_64');
    expect(isChord({}, ev({ code: 'KeyJ', ctrlKey: true }))).toBe(true);
    expect(isChord({}, ev({ code: 'KeyJ', metaKey: true }))).toBe(false);
    expect(chordLabel({})).toBe('Ctrl+J');
  });

  it('is cmd+J on the Mac', async () => {
    const { isChord, chordLabel } = await load('MacIntel');
    expect(isChord({}, ev({ code: 'KeyJ', metaKey: true }))).toBe(true);
    expect(isChord({}, ev({ code: 'KeyJ', ctrlKey: true }))).toBe(false);
    expect(chordLabel({})).toBe('Cmd+J');
  });

  it('rejects extra shift or alt and other letters', async () => {
    const { isChord } = await load('Linux x86_64');
    expect(isChord({}, ev({ code: 'KeyJ', ctrlKey: true, shiftKey: true }))).toBe(false);
    expect(isChord({}, ev({ code: 'KeyJ', ctrlKey: true, altKey: true }))).toBe(false);
    expect(isChord({}, ev({ code: 'KeyK', ctrlKey: true }))).toBe(false);
  });

  it('defers to the adapter chord and label when given', async () => {
    const { isChord, chordLabel } = await load('Linux x86_64');
    const a = { isDockChord: (e: KeyboardEvent) => e.code === 'Backquote', chordLabel: () => 'Ctrl+`' };
    expect(isChord(a, ev({ code: 'Backquote' }))).toBe(true);
    expect(isChord(a, ev({ code: 'KeyJ', ctrlKey: true }))).toBe(false);
    expect(chordLabel(a)).toBe('Ctrl+`');
  });
});

describe('leaves and contain', () => {
  it('lets the chord and pass keys leave the dock', async () => {
    const { leaves } = await load('Linux x86_64');
    const a = { passKey: (e: KeyboardEvent) => e.code === 'F1' };
    expect(leaves(a, ev({ code: 'KeyJ', ctrlKey: true }))).toBe(true);
    expect(leaves(a, ev({ code: 'F1' }))).toBe(true);
    expect(leaves(a, ev({ code: 'KeyA' }))).toBe(false);
  });

  it('stops key events at the node except chords', async () => {
    const { contain } = await load('Linux x86_64');
    const outer = document.createElement('div');
    const inner = document.createElement('input');
    outer.append(inner);
    document.body.append(outer);
    contain(inner, {});
    const seen = vi.fn();
    outer.addEventListener('keydown', seen);
    inner.dispatchEvent(ev({ code: 'KeyA' }));
    expect(seen).not.toHaveBeenCalled();
    inner.dispatchEvent(ev({ code: 'KeyJ', ctrlKey: true }));
    expect(seen).toHaveBeenCalledTimes(1);
  });

  it('also contains keypress and keyup', async () => {
    const { contain } = await load('Linux x86_64');
    const outer = document.createElement('div');
    const inner = document.createElement('input');
    outer.append(inner);
    contain(inner, {});
    const seen = vi.fn();
    outer.addEventListener('keyup', seen);
    outer.addEventListener('keypress', seen);
    inner.dispatchEvent(new KeyboardEvent('keyup', { bubbles: true, code: 'KeyA' }));
    inner.dispatchEvent(new KeyboardEvent('keypress', { bubbles: true, code: 'KeyA' }));
    expect(seen).not.toHaveBeenCalled();
  });
});

describe('ownsEvent and keeps', () => {
  it('owns events from inside dock, consent and tour roots only', async () => {
    const { ownsEvent } = await load('Linux x86_64');
    const mk = (cls: string) => {
      const root = document.createElement('div');
      root.className = cls;
      const child = document.createElement('button');
      root.append(child);
      document.body.append(root);
      let got: Event | null = null;
      child.addEventListener('click', (e) => { got = e; });
      child.click();
      return got as unknown as Event;
    };
    expect(ownsEvent(mk('ft-dock'))).toBe(true);
    expect(ownsEvent(mk('ft-consent'))).toBe(true);
    expect(ownsEvent(mk('ft-tour'))).toBe(true);
    expect(ownsEvent(mk('other'))).toBe(false);
    expect(ownsEvent(new Event('click'))).toBe(false);
  });

  it('keeps owned key events except the chord', async () => {
    const { keeps } = await load('Linux x86_64');
    const root = document.createElement('div');
    root.className = 'ft-dock';
    document.body.append(root);
    const grab = (init: KeyboardEventInit & { code: string }): KeyboardEvent => {
      let got!: KeyboardEvent;
      root.addEventListener('keydown', (e) => { got = e; }, { once: true });
      root.dispatchEvent(ev(init));
      return got;
    };
    expect(keeps({}, grab({ code: 'KeyA' }))).toBe(true);
    expect(keeps({}, grab({ code: 'KeyJ', ctrlKey: true }))).toBe(false);
  });
});
