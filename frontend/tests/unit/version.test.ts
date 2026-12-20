import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { VERSION } from '@src/version';

const REPO = resolve(dirname(fileURLToPath(import.meta.url)), '../../..');
const read = (relative: string): string => readFileSync(resolve(REPO, relative), 'utf-8');
const escaped = (): string => VERSION.replace(/\./g, '\\.');

const lockVersions = (lock: string, matches: (name: string) => boolean): string[] =>
  lock
    .split(/\n\[\[package\]\]\n/)
    .map((block) => ({ name: /^name = "([^"]+)"$/m.exec(block)?.[1], version: /^version = "([^"]+)"$/m.exec(block)?.[1] }))
    .filter((entry) => entry.name !== undefined && matches(entry.name))
    .map((entry) => `${entry.name} ${entry.version}`);

describe('the version sites', () => {
  it('is three dot separated integers', () => {
    expect(VERSION).toMatch(/^\d+\.\d+\.\d+$/);
  });

  it('is the same in the interface, its package file and its lock file', () => {
    const pkg = JSON.parse(read('frontend/package.json'));
    const lock = JSON.parse(read('frontend/package-lock.json'));
    expect(pkg.version).toBe(VERSION);
    expect(lock.version).toBe(VERSION);
    expect(lock.packages[''].version).toBe(VERSION);
  });

  it('is the same in the service and the desktop shell', () => {
    expect(read('backend/app/__init__.py')).toContain(`__version__ = "${VERSION}"`);
    expect(JSON.parse(read('src-tauri/tauri.conf.json')).version).toBe(VERSION);
    expect(read('src-tauri/Cargo.toml')).toMatch(new RegExp(`^version = "${escaped()}"$`, 'm'));
    const shell = lockVersions(read('src-tauri/Cargo.lock'), (name) => name === 'formrig');
    expect(shell).toEqual([`formrig ${VERSION}`]);
  });

  it('is the same in the engine workspace and every engine crate in its lock file', () => {
    const manifest = read('native/Cargo.toml');
    const workspace = /\[workspace\.package\]([\s\S]*?)(?:\n\[|$)/.exec(manifest)?.[1] ?? '';
    expect(workspace).toMatch(new RegExp(`^version = "${escaped()}"$`, 'm'));
    const pack = Object.keys(JSON.parse(read('native/form3d.json')).crates);
    const crates = lockVersions(read('native/Cargo.lock'), (name) => name.startsWith('frg-') && !pack.includes(name));
    expect(crates.length).toBeGreaterThan(0);
    for (const entry of crates) expect(entry).toMatch(new RegExp(` ${escaped()}$`));
  });

  it('heads the changelog and the README badge', () => {
    expect(read('CHANGELOG.md')).toMatch(new RegExp(`^## ${escaped()} `, 'm'));
    expect(read('README.md')).toContain(`version-${VERSION}-`);
  });
});
