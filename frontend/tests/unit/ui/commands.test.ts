import { afterEach, describe, expect, it, vi } from 'vitest';
import type { Catalogue } from '@src/engine/service';

async function load(platform: string) {
  vi.resetModules();
  vi.stubGlobal('navigator', { platform, userAgent: platform });
  return import('@src/ui/commands');
}

function key(code: string, init: KeyboardEventInit = {}): KeyboardEvent {
  return new KeyboardEvent('keydown', { code, key: init.key ?? '', ...init });
}

afterEach(() => { vi.unstubAllGlobals(); });

describe('comboOf', () => {
  it('names letter, digit and numpad digit keys by their code', async () => {
    const { comboOf } = await load('Linux x86_64');
    expect(comboOf(key('KeyZ'))).toBe('Z');
    expect(comboOf(key('Digit4'))).toBe('4');
    expect(comboOf(key('Numpad7'))).toBe('7');
  });

  it('maps punctuation and navigation codes to short names', async () => {
    const { comboOf } = await load('Linux x86_64');
    expect(comboOf(key('BracketLeft'))).toBe('[');
    expect(comboOf(key('NumpadAdd'))).toBe('=');
    expect(comboOf(key('NumpadSubtract'))).toBe('-');
    expect(comboOf(key('ArrowLeft'))).toBe('Left');
    expect(comboOf(key('Slash'))).toBe('/');
  });

  it('falls back to the key value for unknown codes', async () => {
    const { comboOf } = await load('Linux x86_64');
    expect(comboOf(key('F5', { key: 'F5' }))).toBe('F5');
  });

  it('puts Mod, Alt and Shift in that order', async () => {
    const { comboOf } = await load('Linux x86_64');
    expect(comboOf(key('KeyS', { ctrlKey: true, altKey: true, shiftKey: true }))).toBe('Mod+Alt+Shift+S');
    expect(comboOf(key('KeyS', { shiftKey: true }))).toBe('Shift+S');
  });

  it('uses ctrl as Mod off the Mac and ignores meta there', async () => {
    const { comboOf } = await load('Linux x86_64');
    expect(comboOf(key('KeyS', { ctrlKey: true }))).toBe('Mod+S');
    expect(comboOf(key('KeyS', { metaKey: true }))).toBe('S');
  });

  it('uses meta as Mod on the Mac and ignores ctrl there', async () => {
    const { comboOf } = await load('MacIntel');
    expect(comboOf(key('KeyS', { metaKey: true }))).toBe('Mod+S');
    expect(comboOf(key('KeyS', { ctrlKey: true }))).toBe('S');
  });
});

describe('formatKeys', () => {
  it('shows Ctrl and plus joined names off the Mac', async () => {
    const { formatKeys } = await load('Win32');
    expect(formatKeys('Mod+Shift+Z')).toBe('Ctrl+Shift+Z');
    expect(formatKeys('Up')).toBe('Up');
  });

  it('shows glyphs without separators on the Mac', async () => {
    const { formatKeys } = await load('MacIntel');
    expect(formatKeys('Mod+Shift+Z')).toBe('\u2318\u21e7Z');
    expect(formatKeys('Mod+Backspace')).toBe('\u2318\u232b');
  });

  it('keeps a trailing plus as the key itself', async () => {
    const { formatKeys } = await load('Win32');
    expect(formatKeys('Mod++')).toBe('Ctrl++');
  });
});

describe('normalizeCombo', () => {
  it('rewrites modifier aliases to Mod case insensitively', async () => {
    const { normalizeCombo } = await load('Win32');
    expect(normalizeCombo('Ctrl+S')).toBe('Mod+S');
    expect(normalizeCombo('cmd+shift+z')).toBe('Mod+shift+z');
    expect(normalizeCombo('META+K')).toBe('Mod+K');
    expect(normalizeCombo('Control+Alt+X')).toBe('Mod+Alt+X');
  });

  it('leaves other combos untouched', async () => {
    const { normalizeCombo } = await load('Win32');
    expect(normalizeCombo('Alt+Shift+Q')).toBe('Alt+Shift+Q');
  });
});

describe('Commands registry', () => {
  const make = async () => {
    const m = await load('Win32');
    return { ...m, reg: new m.Commands() };
  };

  it('rejects a duplicate id', async () => {
    const { reg } = await make();
    reg.add({ id: 'a', label: 'A', run: () => undefined });
    expect(() => reg.add({ id: 'a', label: 'A2', run: () => undefined })).toThrow('duplicate command: a');
  });

  it('looks commands up by id and by combo', async () => {
    const { reg } = await make();
    reg.add({ id: 'a', label: 'A', keys: ['Mod+A'], run: () => undefined });
    expect(reg.get('a')?.id).toBe('a');
    expect(reg.forCombo('Mod+A')?.id).toBe('a');
    expect(reg.forCombo('Mod+B')).toBeUndefined();
    expect(reg.all().map((c) => c.id)).toEqual(['a']);
  });

  it('notifies on add and remove', async () => {
    const { reg } = await make();
    const spy = vi.fn();
    reg.onChange = spy;
    reg.add({ id: 'a', label: 'A', run: () => undefined });
    reg.remove('a');
    reg.remove('missing');
    expect(spy).toHaveBeenCalledTimes(2);
    expect(reg.get('a')).toBeUndefined();
  });

  it('frees the key binding of a removed command', async () => {
    const { reg } = await make();
    reg.add({ id: 'a', label: 'A', keys: ['Mod+A'], run: () => undefined });
    reg.remove('a');
    expect(reg.forCombo('Mod+A')).toBeUndefined();
  });

  it('resolves a function label', async () => {
    const { reg } = await make();
    let n = 0;
    const cmd = { id: 'a', label: () => `Run ${++n}`, run: () => undefined };
    reg.add(cmd);
    expect(reg.label(cmd)).toBe('Run 1');
    expect(reg.label(cmd)).toBe('Run 2');
  });

  it('runs an enabled command with params and reports the label through onRun', async () => {
    const { reg } = await make();
    const run = vi.fn();
    const onRun = vi.fn();
    reg.onRun = onRun;
    reg.add({ id: 'a', label: 'Alpha', run });
    expect(reg.run('a', { n: 2 })).toBe(true);
    expect(run).toHaveBeenCalledWith({ n: 2 });
    expect(onRun).toHaveBeenCalledWith(expect.objectContaining({ id: 'a' }), 'Alpha');
  });

  it('refuses an unknown id', async () => {
    const { reg } = await make();
    expect(reg.run('nope')).toBe(false);
  });

  it('refuses a command whose enabled check is false', async () => {
    const { reg } = await make();
    const run = vi.fn();
    reg.add({ id: 'a', label: 'A', enabled: () => false, run });
    expect(reg.run('a')).toBe(false);
    expect(run).not.toHaveBeenCalled();
  });

  it('refuses a command the gate rejects', async () => {
    const { reg } = await make();
    const run = vi.fn();
    reg.add({ id: 'a', label: 'A', run }, { id: 'b', label: 'B', run });
    reg.gate = (c) => c.id !== 'a';
    expect(reg.run('a')).toBe(false);
    expect(reg.run('b')).toBe(true);
    expect(run).toHaveBeenCalledTimes(1);
  });

  it('refuses a blocked command and gives the reason', async () => {
    const { reg } = await make();
    const run = vi.fn();
    reg.add({ id: 'a', label: 'A', run });
    reg.blocked = () => 'busy';
    const cmd = reg.get('a')!;
    expect(reg.why(cmd)).toBe('busy');
    expect(reg.enabled(cmd)).toBe(false);
    expect(reg.run('a')).toBe(false);
    reg.blocked = () => '';
    expect(reg.run('a')).toBe(true);
  });

  it('call returns the awaited result', async () => {
    const { reg } = await make();
    const onRun = vi.fn();
    reg.onRun = onRun;
    reg.add({ id: 'a', label: 'A', run: async (p) => ({ got: p }) });
    await expect(reg.call('a', { x: 1 })).resolves.toEqual({ ran: true, result: { got: { x: 1 } } });
    expect(onRun).toHaveBeenCalledTimes(1);
  });

  it('call reports not run for unknown or disabled commands', async () => {
    const { reg } = await make();
    reg.add({ id: 'a', label: 'A', enabled: () => false, run: () => 1 });
    await expect(reg.call('a')).resolves.toEqual({ ran: false });
    await expect(reg.call('zz')).resolves.toEqual({ ran: false });
  });

  it('call does not report onRun when the command rejects', async () => {
    const { reg } = await make();
    const onRun = vi.fn();
    reg.onRun = onRun;
    reg.add({ id: 'a', label: 'A', run: async () => { throw new Error('boom'); } });
    await expect(reg.call('a')).rejects.toThrow('boom');
    expect(onRun).not.toHaveBeenCalled();
  });

  it('shows the first key as the key label', async () => {
    const { reg } = await make();
    reg.add({ id: 'a', label: 'A', keys: ['Mod+S', 'Mod+Shift+S'], run: () => undefined }, { id: 'b', label: 'B', run: () => undefined });
    expect(reg.keyLabel(reg.get('a')!)).toBe('Ctrl+S');
    expect(reg.keyLabel(reg.get('b')!)).toBe('');
  });

  it('finds a command for a keyboard event', async () => {
    const { reg } = await make();
    reg.add({ id: 'a', label: 'A', keys: ['Mod+K'], run: () => undefined });
    expect(reg.forEvent(key('KeyK', { ctrlKey: true }))?.id).toBe('a');
    expect(reg.forEvent(key('KeyK'))).toBeUndefined();
  });

  describe('rebinding', () => {
    it('moves a binding and records it as an override', async () => {
      const { reg } = await make();
      reg.add({ id: 'a', label: 'A', keys: ['Mod+A'], run: () => undefined });
      reg.setKeys('a', ['Mod+Q']);
      expect(reg.forCombo('Mod+A')).toBeUndefined();
      expect(reg.forCombo('Mod+Q')?.id).toBe('a');
      expect(reg.overrides()).toEqual({ a: ['Mod+Q'] });
      expect(reg.defaultKeys('a')).toEqual(['Mod+A']);
    });

    it('takes a key from the command that held it', async () => {
      const { reg } = await make();
      reg.add({ id: 'a', label: 'A', keys: ['Mod+A'], run: () => undefined }, { id: 'b', label: 'B', keys: ['Mod+B', 'Mod+X'], run: () => undefined });
      reg.setKeys('a', ['Mod+X']);
      expect(reg.forCombo('Mod+X')?.id).toBe('a');
      expect(reg.get('b')?.keys).toEqual(['Mod+B']);
      expect(reg.overrides()).toEqual({ a: ['Mod+X'], b: ['Mod+B'] });
    });

    it('ignores an unknown id', async () => {
      const { reg } = await make();
      reg.setKeys('ghost', ['Mod+Q']);
      expect(reg.forCombo('Mod+Q')).toBeUndefined();
    });

    it('reports no overrides when keys equal the defaults', async () => {
      const { reg } = await make();
      reg.add({ id: 'a', label: 'A', keys: ['Mod+A'], run: () => undefined });
      reg.setKeys('a', ['Mod+A']);
      expect(reg.overrides()).toEqual({});
    });

    it('records clearing all keys as an override with an empty list', async () => {
      const { reg } = await make();
      reg.add({ id: 'a', label: 'A', keys: ['Mod+A'], run: () => undefined });
      reg.setKeys('a', []);
      expect(reg.overrides()).toEqual({ a: [] });
      expect(reg.forCombo('Mod+A')).toBeUndefined();
    });

    it('resets every binding to its default', async () => {
      const { reg } = await make();
      reg.add({ id: 'a', label: 'A', keys: ['Mod+A'], run: () => undefined }, { id: 'b', label: 'B', keys: ['Mod+B'], run: () => undefined });
      reg.setKeys('a', ['Mod+B']);
      reg.resetKeys();
      expect(reg.overrides()).toEqual({});
      expect(reg.forCombo('Mod+A')?.id).toBe('a');
      expect(reg.forCombo('Mod+B')?.id).toBe('b');
    });

    it('returns a copy of the default keys', async () => {
      const { reg } = await make();
      reg.add({ id: 'a', label: 'A', keys: ['Mod+A'], run: () => undefined });
      reg.defaultKeys('a').push('Mod+Z');
      expect(reg.defaultKeys('a')).toEqual(['Mod+A']);
      expect(reg.defaultKeys('none')).toEqual([]);
    });
  });
});

describe('schema helpers', () => {
  it('derives params with type, required flag, bounds and enum', async () => {
    const { paramsOf } = await load('Win32');
    const out = paramsOf({
      type: 'object',
      required: ['name'],
      properties: {
        name: { type: 'string', description: 'bone name' },
        count: { type: 'integer', minimum: 1, maximum: 9 },
        mode: { type: 'string', enum: ['a', 'b'] },
      },
    });
    expect(out.name).toMatchObject({ type: 'string', required: true, description: 'bone name' });
    expect(out.count).toMatchObject({ type: 'integer', required: false, min: 1, max: 9 });
    expect(out.mode.enum).toEqual(['a', 'b']);
  });

  it('uses the first entry of a type list and defaults unknown types to string', async () => {
    const { paramsOf } = await load('Win32');
    const out = paramsOf({ properties: { a: { type: ['number', 'null'] }, b: { type: 'null' }, c: {}, d: { type: 'object' }, e: { type: 'array' }, f: { type: 'boolean' } } });
    expect(out.a.type).toBe('number');
    expect(out.b.type).toBe('string');
    expect(out.c.type).toBe('string');
    expect(out.d.type).toBe('object');
    expect(out.e.type).toBe('array');
    expect(out.f.type).toBe('boolean');
  });

  it('returns no params for a missing schema', async () => {
    const { paramsOf } = await load('Win32');
    expect(paramsOf(undefined)).toEqual({});
    expect(paramsOf({})).toEqual({});
  });

  it('detects required properties', async () => {
    const { hasRequired } = await load('Win32');
    expect(hasRequired(undefined)).toBe(false);
    expect(hasRequired({ required: [] })).toBe(false);
    expect(hasRequired({ required: ['x'] })).toBe(true);
  });
});

describe('engineCommands', () => {
  const cat: Catalogue = {
    engine: 'e',
    version: 'v',
    commands: [
      {
        id: 'rig.add', name: 'rig_add', group: 'Rig', label: 'Add bone', description: 'adds', keys: ['Ctrl+B'],
        annotations: { readOnlyHint: false, destructiveHint: false, idempotentHint: false, openWorldHint: false },
        inputSchema: { type: 'object', required: ['name'], properties: { name: { type: 'string' } } },
      },
      {
        id: 'doc.clear', name: 'doc_clear', group: 'Doc', label: 'Clear', description: 'clears', keys: [],
        annotations: { readOnlyHint: false, destructiveHint: true, idempotentHint: true, openWorldHint: false },
        inputSchema: { type: 'object' },
      },
      {
        id: 'doc.info', name: 'doc_info', group: 'Doc', label: 'Info', description: 'reads', keys: [],
        annotations: { readOnlyHint: true, destructiveHint: false, idempotentHint: true, openWorldHint: false },
        inputSchema: { type: 'object' },
      },
    ],
  };

  it('maps catalogue entries to commands with normalized keys', async () => {
    const { engineCommands } = await load('Win32');
    const cmds = engineCommands(cat, () => undefined);
    expect(cmds.map((c) => c.id)).toEqual(['rig.add', 'doc.clear', 'doc.info']);
    expect(cmds[0].keys).toEqual(['Mod+B']);
    expect(cmds[0].group).toBe('Rig');
    expect(cmds[0].params?.name.required).toBe(true);
  });

  it('flags mutating and risky commands from the annotations', async () => {
    const { engineCommands } = await load('Win32');
    const [add, clear, info] = engineCommands(cat, () => undefined);
    expect([add.mutates, add.risky]).toEqual([true, false]);
    expect([clear.mutates, clear.risky]).toEqual([true, true]);
    expect([info.mutates, info.risky]).toEqual([false, false]);
  });

  it('runs through the invoker with the catalogue entry and params', async () => {
    const { engineCommands } = await load('Win32');
    const invoke = vi.fn(() => 'done');
    const cmds = engineCommands(cat, invoke);
    expect(cmds[0].run({ name: 'arm' })).toBe('done');
    expect(invoke).toHaveBeenCalledWith(cat.commands[0], { name: 'arm' });
  });
});
