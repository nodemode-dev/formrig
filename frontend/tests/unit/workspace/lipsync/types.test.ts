import { describe, expect, it } from 'vitest';
import { baseName, readAddons, readCues, readTracks, seconds, trackFor, type Track } from '@src/workspace/lipsync/types';

function track(clip: number): Track {
  return { clip, audio: '', offset: 0, source: 'basic', cues: [] };
}

describe('readCues', () => {
  it('reads start, end and value', () => {
    expect(readCues([{ start: 0, end: 0.5, value: 'A' }])).toEqual([{ start: 0, end: 0.5, value: 'A' }]);
  });

  it('uses X when the value is missing', () => {
    expect(readCues([{ start: 1, end: 2 }])[0]?.value).toBe('X');
    expect(readCues([{ start: 1, end: 2, value: 4 }])[0]?.value).toBe('X');
  });

  it('skips cues without a finite start and end', () => {
    expect(readCues([{ start: 1 }, { end: 1 }, { start: NaN, end: 1 }, { start: '1', end: 2 }, { start: 0, end: Infinity }, null])).toEqual([]);
  });

  it('keeps zero length and negative cues that have finite times', () => {
    expect(readCues([{ start: 1, end: 1 }, { start: -1, end: 0 }])).toHaveLength(2);
  });

  it('returns nothing when the input is not an array', () => {
    expect(readCues(null)).toEqual([]);
    expect(readCues({ start: 0, end: 1 })).toEqual([]);
  });
});

describe('readTracks', () => {
  it('accepts a bare array or an object with tracks', () => {
    expect(readTracks([{ clip: 1 }])).toHaveLength(1);
    expect(readTracks({ tracks: [{ clip: 1 }, { clip: 2 }] })).toHaveLength(2);
  });

  it('applies defaults', () => {
    expect(readTracks([{ clip: 3 }])[0]).toEqual({ clip: 3, audio: '', offset: 0, source: 'basic', cues: [] });
  });

  it('reads the full record including cues', () => {
    const out = readTracks([{ clip: 0, audio: 'a/b.wav', offset: -0.25, source: 'rhubarb', cues: [{ start: 0, end: 1, value: 'B' }, { start: 'x' }] }]);
    expect(out[0]).toEqual({ clip: 0, audio: 'a/b.wav', offset: -0.25, source: 'rhubarb', cues: [{ start: 0, end: 1, value: 'B' }] });
  });

  it('skips tracks without a numeric clip', () => {
    expect(readTracks([{ clip: '1' }, {}, null, { clip: 0 }]).map((t) => t.clip)).toEqual([0]);
  });

  it('returns nothing for invalid input', () => {
    expect(readTracks(null)).toEqual([]);
    expect(readTracks({ tracks: 'x' })).toEqual([]);
    expect(readTracks(7)).toEqual([]);
  });
});

describe('readAddons', () => {
  it('accepts a bare array, addons or items', () => {
    expect(readAddons([{ id: 'a' }])).toHaveLength(1);
    expect(readAddons({ addons: [{ id: 'a' }] })).toHaveLength(1);
    expect(readAddons({ items: [{ id: 'a' }] })).toHaveLength(1);
  });

  it('skips entries without an id', () => {
    expect(readAddons([{ name: 'x' }, { id: '' }, { id: 'ok' }]).map((a) => a.id)).toEqual(['ok']);
  });

  it('uses the id as the name when there is none', () => {
    expect(readAddons([{ id: 'rhubarb' }])[0]?.name).toBe('rhubarb');
    expect(readAddons([{ id: 'rhubarb', name: 'Rhubarb Lip Sync' }])[0]?.name).toBe('Rhubarb Lip Sync');
  });

  it('reads installed and available from the status record', () => {
    const out = readAddons([{ id: 'a', status: { installed: true, installable: false } }])[0];
    expect(out?.installed).toBe(true);
    expect(out?.available).toBe(false);
  });

  it('falls back to flat fields and the state text', () => {
    expect(readAddons([{ id: 'a', installed: true }])[0]?.installed).toBe(true);
    expect(readAddons([{ id: 'a', status: { state: 'installed' } }])[0]?.installed).toBe(true);
    expect(readAddons([{ id: 'a', status: 'installed' }])[0]?.installed).toBe(true);
    expect(readAddons([{ id: 'a' }])[0]?.installed).toBe(false);
  });

  it('is available unless it says otherwise', () => {
    expect(readAddons([{ id: 'a' }])[0]?.available).toBe(true);
    expect(readAddons([{ id: 'a', available: false }])[0]?.available).toBe(false);
    expect(readAddons([{ id: 'a', status: { available: false } }])[0]?.available).toBe(false);
  });

  it('works out readiness', () => {
    expect(readAddons([{ id: 'a', status: { ready: false } }])[0]?.ready).toBe(false);
    expect(readAddons([{ id: 'a', ready: true }])[0]?.ready).toBe(true);
    expect(readAddons([{ id: 'a', status: { installed: true, message: 'ready' } }])[0]?.ready).toBe(true);
    expect(readAddons([{ id: 'a', status: { installed: false, message: 'ready' } }])[0]?.ready).toBeNull();
    expect(readAddons([{ id: 'a' }])[0]?.ready).toBeNull();
  });

  it('reads licence, size and note from the alternative field names', () => {
    const a = readAddons([{ id: 'a', license_name: 'MIT', license_url: 'u1', size_mb: 12, status: { message: 'hello' } }])[0];
    expect(a).toMatchObject({ licenseName: 'MIT', licenseUrl: 'u1', sizeMb: 12, note: 'hello' });
    const b = readAddons([{ id: 'b', licenseName: 'GPL', licenseUrl: 'u2', sizeMb: 3, message: 'm' }])[0];
    expect(b).toMatchObject({ licenseName: 'GPL', licenseUrl: 'u2', sizeMb: 3, note: 'm' });
    expect(readAddons([{ id: 'c', license: 'Apache' }])[0]?.licenseName).toBe('Apache');
  });

  it('reads licence parts and drops empty ones', () => {
    const out = readAddons([{ id: 'a', license_parts: [{ name: 'Engine', spdx: 'MIT', url: 'https://x', scope: 'code' }, { url: 'only' }] }])[0];
    expect(out?.parts).toEqual([{ name: 'Engine', spdx: 'MIT', url: 'https://x', scope: 'code' }]);
  });

  it('returns nothing for invalid input', () => {
    expect(readAddons(null)).toEqual([]);
    expect(readAddons({})).toEqual([]);
    expect(readAddons('x')).toEqual([]);
  });
});

describe('trackFor', () => {
  const tracks = [track(0), track(3), track(3)];

  it('finds the track for a clip', () => {
    expect(trackFor(tracks, 0)).toBe(tracks[0]);
    expect(trackFor(tracks, 3)).toBe(tracks[1]);
  });

  it('returns null for an unknown or negative clip', () => {
    expect(trackFor(tracks, 9)).toBeNull();
    expect(trackFor(tracks, -1)).toBeNull();
    expect(trackFor([], 0)).toBeNull();
  });
});

describe('baseName', () => {
  it('takes the last segment of a posix path', () => {
    expect(baseName('/a/b/voice.wav')).toBe('voice.wav');
  });

  it('takes the last segment of a windows path', () => {
    expect(baseName('C:\\audio\\voice.wav')).toBe('voice.wav');
  });

  it('handles mixed separators', () => {
    expect(baseName('a\\b/c.wav')).toBe('c.wav');
    expect(baseName('a/b\\c.wav')).toBe('c.wav');
  });

  it('returns a bare name unchanged and an empty tail for a trailing slash', () => {
    expect(baseName('voice.wav')).toBe('voice.wav');
    expect(baseName('dir/')).toBe('');
    expect(baseName('')).toBe('');
  });
});

describe('seconds', () => {
  it('formats with two decimals and a unit', () => {
    expect(seconds(1.234)).toBe('1.23 s');
    expect(seconds(0)).toBe('0.00 s');
    expect(seconds(-0.5)).toBe('-0.50 s');
    expect(seconds(12)).toBe('12.00 s');
  });
});
