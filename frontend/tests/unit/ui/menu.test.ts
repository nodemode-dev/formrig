import { afterEach, describe, expect, it, vi } from 'vitest';

async function setup(kept: (e: Event) => boolean) {
  vi.resetModules();
  vi.stubGlobal('navigator', { platform: 'Linux x86_64', userAgent: 'Linux x86_64', language: 'en-US', languages: ['en-US'] });
  document.body.innerHTML = '<div class="cv-menubar"></div><div class="ft-dock"><textarea class="term"></textarea></div><input class="field">';
  const { MenuBar } = await import('@src/ui/menu');
  const { Commands } = await import('@src/ui/commands');
  const commands = new Commands();
  commands.add({ id: 'file.open', label: 'Open', run: () => undefined }, { id: 'edit.undo', label: 'Undo', run: () => undefined });
  const host = document.querySelector<HTMLElement>('.cv-menubar')!;
  const bar = new MenuBar(host, commands, [{ label: 'File', items: ['file.open'] }, { label: 'Edit', items: ['edit.undo'] }], kept);
  return { bar, term: document.querySelector<HTMLElement>('.term')!, field: document.querySelector<HTMLElement>('.field')! };
}

const inDock = (e: Event): boolean => e.target instanceof Element && e.target.closest('.ft-dock') !== null;

function press(target: HTMLElement, init: KeyboardEventInit): KeyboardEvent {
  const e = new KeyboardEvent('keydown', { bubbles: true, cancelable: true, ...init });
  target.dispatchEvent(e);
  return e;
}

function release(target: HTMLElement, init: KeyboardEventInit): KeyboardEvent {
  const e = new KeyboardEvent('keyup', { bubbles: true, cancelable: true, ...init });
  target.dispatchEvent(e);
  return e;
}

afterEach(() => { vi.unstubAllGlobals(); document.body.innerHTML = ''; });

describe('MenuBar keys and the dock', () => {
  it('opens the menu named by Alt and a letter outside the dock', async () => {
    const { bar, field } = await setup(inDock);
    const e = press(field, { key: 'e', code: 'KeyE', altKey: true });
    expect(e.defaultPrevented).toBe(true);
    expect(bar.isOpen).toBe(true);
  });

  it('leaves Alt and a letter typed in a dock terminal alone', async () => {
    const { bar, term } = await setup(inDock);
    const e = press(term, { key: 'e', code: 'KeyE', altKey: true });
    expect(e.defaultPrevented).toBe(false);
    expect(bar.isOpen).toBe(false);
  });

  it('opens the first menu on F10 outside the dock but not inside it', async () => {
    const { bar, term, field } = await setup(inDock);
    const inside = press(term, { key: 'F10', code: 'F10' });
    expect(inside.defaultPrevented).toBe(false);
    expect(bar.isOpen).toBe(false);
    press(field, { key: 'F10', code: 'F10' });
    expect(bar.isOpen).toBe(true);
  });

  it('does not move focus to the menu bar after a lone Alt in the dock', async () => {
    const { term } = await setup(inDock);
    term.focus();
    press(term, { key: 'Alt', code: 'AltLeft', altKey: true });
    expect(document.documentElement.classList.contains('is-menu-mnemonics')).toBe(false);
    const up = release(term, { key: 'Alt', code: 'AltLeft' });
    expect(up.defaultPrevented).toBe(false);
    expect(document.activeElement).toBe(term);
  });

  it('moves focus to the menu bar after a lone Alt outside the dock', async () => {
    const { field } = await setup(inDock);
    field.focus();
    press(field, { key: 'Alt', code: 'AltLeft', altKey: true });
    release(field, { key: 'Alt', code: 'AltLeft' });
    expect((document.activeElement as HTMLElement | null)?.classList.contains('cv-menu-btn')).toBe(true);
  });

  it('keeps the old behaviour when no dock is given', async () => {
    const { bar, term } = await setup(() => false);
    press(term, { key: 'f', code: 'KeyF', altKey: true });
    expect(bar.isOpen).toBe(true);
  });
});
