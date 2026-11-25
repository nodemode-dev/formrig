import { describe, expect, it } from 'vitest';
import { BASE_LAYER, decodeMask, readLayerList, readMeshLayers, readReply } from '@src/workspace/skin/layers';

function b64(bytes: Uint8Array): string {
  let s = '';
  for (const b of bytes) s += String.fromCharCode(b);
  return btoa(s);
}

describe('readMeshLayers', () => {
  it('rejects anything without a numeric mesh', () => {
    expect(readMeshLayers(null)).toBeNull();
    expect(readMeshLayers(undefined)).toBeNull();
    expect(readMeshLayers('x')).toBeNull();
    expect(readMeshLayers([])).toBeNull();
    expect(readMeshLayers({ mesh: '1' })).toBeNull();
    expect(readMeshLayers({ layers: [] })).toBeNull();
  });

  it('applies defaults to a bare mesh record', () => {
    expect(readMeshLayers({ mesh: 2 })).toEqual({ mesh: 2, vertices: 0, active: BASE_LAYER, layers: [], blendPainted: false });
  });

  it('reads a full layer row', () => {
    const out = readMeshLayers({
      mesh: 1, vertices: 120, active: 0, blend_painted: true,
      layers: [{
        index: 4, name: 'Cloth', enabled: false, opacity: 0.4, mode: 'add',
        locked_influences: [1, 2], influences: [3], has_mask: true, has_blend: true, coverage: 0.75,
      }],
    });
    expect(out).toEqual({
      mesh: 1, vertices: 120, active: 0, blendPainted: true,
      layers: [{ index: 4, name: 'Cloth', enabled: false, opacity: 0.4, mode: 'add', locked: [1, 2], influences: [3], hasMask: true, hasBlend: true, coverage: 0.75 }],
    });
  });

  it('fills missing layer fields with defaults and falls back to the array position as index', () => {
    const out = readMeshLayers({ mesh: 0, layers: [{}, { name: 'B' }] });
    expect(out?.layers[0]).toEqual({ index: 0, name: '', enabled: true, opacity: 1, mode: 'over', locked: [], influences: [], hasMask: false, hasBlend: false, coverage: 0 });
    expect(out?.layers[1]?.index).toBe(1);
    expect(out?.layers[1]?.name).toBe('B');
  });

  it('keeps a layer enabled unless it is explicitly false', () => {
    const out = readMeshLayers({ mesh: 0, layers: [{ enabled: 0 }, { enabled: null }, { enabled: false }] });
    expect(out?.layers.map((l) => l.enabled)).toEqual([true, true, false]);
  });

  it('only treats real true as a mask or blend flag', () => {
    const out = readMeshLayers({ mesh: 0, layers: [{ has_mask: 1, has_blend: 'yes' }], blend_painted: 1 });
    expect(out?.layers[0]?.hasMask).toBe(false);
    expect(out?.layers[0]?.hasBlend).toBe(false);
    expect(out?.blendPainted).toBe(false);
  });

  it('drops non numeric entries from the joint lists', () => {
    const out = readMeshLayers({ mesh: 0, layers: [{ locked_influences: [1, '2', null, 3], influences: [4, {}, 5] }] });
    expect(out?.layers[0]?.locked).toEqual([1, 3]);
    expect(out?.layers[0]?.influences).toEqual([4, 5]);
  });

  it('replaces non finite numbers with the defaults', () => {
    const out = readMeshLayers({ mesh: 0, vertices: NaN, active: Infinity, layers: [{ opacity: NaN, coverage: Infinity }] });
    expect(out?.vertices).toBe(0);
    expect(out?.active).toBe(BASE_LAYER);
    expect(out?.layers[0]?.opacity).toBe(1);
    expect(out?.layers[0]?.coverage).toBe(0);
  });

  it('treats a layers value that is not an array as no layers', () => {
    expect(readMeshLayers({ mesh: 0, layers: { 0: {} } })?.layers).toEqual([]);
  });

  it('keeps layer order', () => {
    const out = readMeshLayers({ mesh: 0, layers: [{ name: 'a' }, { name: 'b' }, { name: 'c' }] });
    expect(out?.layers.map((l) => l.name)).toEqual(['a', 'b', 'c']);
  });
});

describe('readLayerList', () => {
  it('returns an empty list when meshes is missing or not an array', () => {
    expect(readLayerList(null)).toEqual([]);
    expect(readLayerList({})).toEqual([]);
    expect(readLayerList({ meshes: 'x' })).toEqual([]);
  });

  it('skips entries that are not valid meshes and keeps the rest in order', () => {
    const out = readLayerList({ meshes: [{ mesh: 3 }, { mesh: 'bad' }, null, { mesh: 1 }] });
    expect(out.map((m) => m.mesh)).toEqual([3, 1]);
  });
});

describe('readReply', () => {
  it('reads the layers record inside a reply', () => {
    expect(readReply({ layers: { mesh: 5, vertices: 9 } })?.vertices).toBe(9);
  });

  it('returns null when the reply carries no layers record', () => {
    expect(readReply({})).toBeNull();
    expect(readReply(null)).toBeNull();
    expect(readReply({ layers: { mesh: 'x' } })).toBeNull();
  });
});

describe('decodeMask', () => {
  it('decodes little endian floats', () => {
    const f = new Float32Array([0, 0.5, 1, -1]);
    const out = decodeMask(b64(new Uint8Array(f.buffer)));
    expect(Array.from(out ?? [])).toEqual([0, 0.5, 1, -1]);
  });

  it('returns null for empty text', () => {
    expect(decodeMask('')).toBeNull();
  });

  it('returns null when the byte count is not a multiple of four', () => {
    expect(decodeMask(b64(new Uint8Array([1, 2, 3])))).toBeNull();
    expect(decodeMask(b64(new Uint8Array(5)))).toBeNull();
  });

  it('returns null for text that is not base64', () => {
    expect(decodeMask('!!!')).toBeNull();
  });
});
