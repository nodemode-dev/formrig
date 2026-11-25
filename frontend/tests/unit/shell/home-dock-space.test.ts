import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

const css = readFileSync(resolve(dirname(fileURLToPath(import.meta.url)), '../../../src/styles/terminal.css'), 'utf-8');

function rule(selector: string): string {
  const at = css.split('\n').find((line) => line.startsWith(`${selector} {`));
  return at ? at.slice(selector.length + 2, at.lastIndexOf('}')).trim() : '';
}

describe('Home and the open dock', () => {
  it('ends Home above a dock open at the bottom and the status bar', () => {
    expect(rule(':root[data-ft-dock="open"]:not([data-ft-dock-side="right"]) .cv-home')).toBe('bottom: calc(var(--ft-dock-h) + var(--cv-status-h));');
  });

  it('ends Home left of a dock open at the right and above the status bar', () => {
    expect(rule(':root[data-ft-dock="open"][data-ft-dock-side="right"] .cv-home')).toBe('right: var(--ft-dock-w); bottom: var(--cv-status-h);');
  });

  it('leaves Home over the whole window below the title bar while the dock is closed', () => {
    expect(css).not.toMatch(/:not\(\[data-ft-dock="open"\]\)[^{]*\.cv-home/);
  });
});
