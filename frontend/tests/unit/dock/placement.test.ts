import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { placementFor } from '@src/dock/placement';
import type { DockSizes } from '@src/dock/adapter';

const sizes = (extra: Partial<DockSizes> = {}): DockSizes => ({
  minHeight: 100, minWidth: 200, defaultHeight: 300, defaultWidth: 400, maxHeightShare: 0.5, maxWidthShare: 0.5, ...extra,
});

const own = (extra: Partial<DockSizes> = {}, canDockRight?: () => boolean, legacy?: string[]) =>
  placementFor({ placement: { mode: 'own', storage: { key: 'dock.test', legacy }, sizes: sizes(extra), canDockRight } } as unknown as Parameters<typeof placementFor>[0]);

const html = document.documentElement;
const attr = (n: string) => html.getAttribute(n);

function reset(): void {
  for (const n of ['data-ft-dock', 'data-ft-dock-side', 'data-ft-dock-h', 'data-ft-dock-w']) html.removeAttribute(n);
  html.style.removeProperty('--ft-dock-size');
  html.style.removeProperty('--ft-dock-wsize');
  localStorage.clear();
}

const added: Array<[string, EventListenerOrEventListenerObject]> = [];

beforeEach(() => {
  reset();
  const real = window.addEventListener.bind(window);
  vi.spyOn(window, 'addEventListener').mockImplementation(((type: string, fn: EventListenerOrEventListenerObject, opts?: boolean | AddEventListenerOptions) => {
    if (type === 'resize') added.push([type, fn]);
    real(type, fn, opts);
  }) as typeof window.addEventListener);
  Object.defineProperty(window, 'innerWidth', { value: 1000, configurable: true, writable: true });
  Object.defineProperty(window, 'innerHeight', { value: 800, configurable: true, writable: true });
});
afterEach(() => {
  for (const [type, fn] of added.splice(0)) window.removeEventListener(type, fn);
  reset();
  vi.restoreAllMocks();
});

const hooks = () => ({ changed: vi.fn(), resizing: vi.fn(), settled: vi.fn() });

describe('own placement', () => {
  it('starts closed at the bottom with default sizes written to the root', () => {
    const p = own();
    p.start(document.createElement('div'), document.createElement('div'), hooks());
    expect(p.isOpen()).toBe(false);
    expect(attr('data-ft-dock')).toBe('closed');
    expect(attr('data-ft-dock-side')).toBe('bottom');
    expect(attr('data-ft-dock-h')).toBe('300');
    expect(attr('data-ft-dock-w')).toBe('400');
    expect(html.style.getPropertyValue('--ft-dock-size')).toBe('300px');
    expect(html.style.getPropertyValue('--ft-dock-wsize')).toBe('400px');
  });

  it('opens and closes through the root attribute', () => {
    const p = own();
    p.start(document.createElement('div'), document.createElement('div'), hooks());
    p.setOpen(true);
    expect(attr('data-ft-dock')).toBe('open');
    expect(p.isOpen()).toBe(true);
    p.setOpen(false);
    expect(attr('data-ft-dock')).toBe('closed');
    expect(p.isOpen()).toBe(false);
  });

  it('treats an open attribute set by someone else as open', () => {
    html.setAttribute('data-ft-dock', 'open');
    const p = own();
    expect(p.isOpen()).toBe(true);
  });

  it('clamps a stored height above the share limit', () => {
    localStorage.setItem('dock.test', JSON.stringify({ h: 5000, w: 9000 }));
    const p = own();
    p.start(document.createElement('div'), document.createElement('div'), hooks());
    expect(attr('data-ft-dock-h')).toBe('400');
    expect(attr('data-ft-dock-w')).toBe('500');
  });

  it('clamps a stored size below the minimum', () => {
    localStorage.setItem('dock.test', JSON.stringify({ h: 1, w: 1 }));
    const p = own();
    p.start(document.createElement('div'), document.createElement('div'), hooks());
    expect(attr('data-ft-dock-h')).toBe('100');
    expect(attr('data-ft-dock-w')).toBe('200');
  });

  it('keeps room for the rest of the window and falls back to the minimum', () => {
    localStorage.setItem('dock.test', JSON.stringify({ h: 5000, w: 5000 }));
    const p = own({ maxHeightShare: 1, maxWidthShare: 1, keepHeight: 700, keepWidth: 900, maxHeight: () => 150, maxWidth: () => 250 });
    p.start(document.createElement('div'), document.createElement('div'), hooks());
    expect(attr('data-ft-dock-h')).toBe('100');
    expect(attr('data-ft-dock-w')).toBe('200');
  });

  it('applies the custom maximum when it is the smallest bound', () => {
    localStorage.setItem('dock.test', JSON.stringify({ h: 5000, w: 5000 }));
    const p = own({ maxHeightShare: 1, maxWidthShare: 1, maxHeight: () => 250, maxWidth: () => 333 });
    p.start(document.createElement('div'), document.createElement('div'), hooks());
    expect(attr('data-ft-dock-h')).toBe('250');
    expect(attr('data-ft-dock-w')).toBe('333');
  });

  it('can dock right by default and uses the right side once chosen', () => {
    const p = own();
    p.start(document.createElement('div'), document.createElement('div'), hooks());
    expect(p.canRight()).toBe(true);
    p.setSide('right');
    expect(p.side()).toBe('right');
    expect(attr('data-ft-dock-side')).toBe('right');
  });

  it('falls back to the bottom but remembers the chosen side when right is not allowed', () => {
    const p = own({}, () => false);
    p.start(document.createElement('div'), document.createElement('div'), hooks());
    p.setSide('right');
    expect(p.canRight()).toBe(false);
    expect(p.side()).toBe('bottom');
    expect(p.storedSide()).toBe('right');
    expect(attr('data-ft-dock-side')).toBe('bottom');
  });

  it('refuses the right side when the window is narrower than the minimum width', () => {
    Object.defineProperty(window, 'innerWidth', { value: 300, configurable: true, writable: true });
    const p = own({ keepWidth: 250 });
    expect(p.canRight()).toBe(false);
  });

  it('persists open state, side and tab with keep and restores them', () => {
    const a = own();
    a.start(document.createElement('div'), document.createElement('div'), hooks());
    a.setOpen(true);
    a.setSide('right');
    a.keep('chat');
    html.removeAttribute('data-ft-dock');
    const b = own();
    expect(b.savedTab()).toBe('chat');
    expect(b.storedSide()).toBe('right');
    expect(b.isOpen()).toBe(true);
  });

  it('does not overwrite the saved tab when keep gets null', () => {
    const a = own();
    a.keep('term');
    a.keep(null);
    expect(a.savedTab()).toBe('term');
  });

  it('records seen only after markSeen and keeps it across keep', () => {
    const a = own();
    expect(a.seen()).toBe(false);
    a.markSeen();
    expect(a.seen()).toBe(true);
    a.keep('x');
    expect(a.seen()).toBe(true);
    expect(own().seen()).toBe(true);
  });

  it('migrates legacy keys into the own key', () => {
    localStorage.setItem('old.dock', JSON.stringify({ open: false, side: 'right', tab: 'legacytab' }));
    const p = own({}, undefined, ['old.dock']);
    expect(p.savedTab()).toBe('legacytab');
    expect(localStorage.getItem('old.dock')).toBeNull();
    expect(localStorage.getItem('dock.test')).not.toBeNull();
  });

  it('notifies changed on window resize only when the clamped values change', () => {
    localStorage.setItem('dock.test', JSON.stringify({ h: 5000, w: 5000 }));
    const h = hooks();
    const p = own();
    p.start(document.createElement('div'), document.createElement('div'), h);
    window.dispatchEvent(new Event('resize'));
    expect(h.changed).not.toHaveBeenCalled();
    Object.defineProperty(window, 'innerHeight', { value: 400, configurable: true, writable: true });
    window.dispatchEvent(new Event('resize'));
    expect(h.changed).toHaveBeenCalledTimes(1);
    expect(attr('data-ft-dock-h')).toBe('200');
  });

  it('is a no-op for shown', () => {
    const p = own();
    p.shown(true);
    expect(p.isOpen()).toBe(false);
  });
});

describe('own placement drag', () => {
  function setup(side: 'bottom' | 'right') {
    const grip = document.createElement('div');
    (grip as unknown as { setPointerCapture: () => void }).setPointerCapture = () => undefined;
    const h = hooks();
    const p = own();
    p.start(document.createElement('div'), grip, h);
    if (side === 'right') p.setSide('right');
    return { grip, h, p };
  }
  const ptr = (type: string, init: { clientX?: number; clientY?: number; button?: number }) => {
    const e = new Event(type, { bubbles: true, cancelable: true }) as Event & Record<string, unknown>;
    e.button = init.button ?? 0;
    e.clientX = init.clientX ?? 0;
    e.clientY = init.clientY ?? 0;
    e.pointerId = 1;
    return e;
  };

  it('grows the height when dragging up and settles on release', () => {
    const { grip, h } = setup('bottom');
    grip.dispatchEvent(ptr('pointerdown', { clientY: 500 }));
    expect(grip.classList.contains('is-dragging')).toBe(true);
    grip.dispatchEvent(ptr('pointermove', { clientY: 450 }));
    expect(attr('data-ft-dock-h')).toBe('350');
    expect(h.resizing).toHaveBeenCalled();
    grip.dispatchEvent(ptr('pointerup', {}));
    expect(grip.classList.contains('is-dragging')).toBe(false);
    expect(h.settled).toHaveBeenCalledTimes(1);
  });

  it('clamps the dragged height to the limits', () => {
    const { grip } = setup('bottom');
    grip.dispatchEvent(ptr('pointerdown', { clientY: 500 }));
    grip.dispatchEvent(ptr('pointermove', { clientY: -9999 }));
    expect(attr('data-ft-dock-h')).toBe('400');
    grip.dispatchEvent(ptr('pointermove', { clientY: 9999 }));
    expect(attr('data-ft-dock-h')).toBe('100');
  });

  it('resizes the width when docked right', () => {
    const { grip } = setup('right');
    grip.dispatchEvent(ptr('pointerdown', { clientX: 600 }));
    grip.dispatchEvent(ptr('pointermove', { clientX: 550 }));
    expect(attr('data-ft-dock-w')).toBe('450');
    expect(attr('data-ft-dock-h')).toBe('300');
  });

  it('ignores a non primary button and stops listening after release', () => {
    const { grip, h } = setup('bottom');
    grip.dispatchEvent(ptr('pointerdown', { clientY: 500, button: 2 }));
    grip.dispatchEvent(ptr('pointermove', { clientY: 450 }));
    expect(attr('data-ft-dock-h')).toBe('300');
    grip.dispatchEvent(ptr('pointerdown', { clientY: 500 }));
    grip.dispatchEvent(ptr('pointerup', {}));
    grip.dispatchEvent(ptr('pointermove', { clientY: 400 }));
    expect(attr('data-ft-dock-h')).toBe('300');
    expect(h.resizing).not.toHaveBeenCalled();
  });
});

describe('hosted placement', () => {
  const hosted = () => placementFor({ placement: { mode: 'hosted' } } as unknown as Parameters<typeof placementFor>[0]);

  it('marks the root as hosted and starts closed at the bottom', () => {
    const root = document.createElement('div');
    const p = hosted();
    p.start(root, document.createElement('div'), hooks());
    expect(p.hosted).toBe(true);
    expect(root.classList.contains('is-hosted')).toBe(true);
    expect(p.isOpen()).toBe(false);
    expect(p.side()).toBe('bottom');
    expect(p.canRight()).toBe(false);
  });

  it('follows the host through shown and ignores setOpen and setSide', () => {
    const p = hosted();
    p.setOpen(true);
    p.setSide('right');
    expect(p.isOpen()).toBe(false);
    expect(p.storedSide()).toBe('bottom');
    p.shown(true);
    expect(p.isOpen()).toBe(true);
    p.shown(false);
    expect(p.isOpen()).toBe(false);
  });

  it('keeps the tab in memory only and counts as seen', () => {
    const p = hosted();
    p.keep('a');
    p.keep(null);
    expect(p.savedTab()).toBe('a');
    expect(p.seen()).toBe(true);
    expect(localStorage.length).toBe(0);
  });
});
