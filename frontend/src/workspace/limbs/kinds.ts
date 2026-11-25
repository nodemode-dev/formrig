import type { RigTemplate } from '../types';

export interface NumField { id: 'spine' | 'neck' | 'tail' | 'legs' | 'segments'; label: string; min: number; max: number }
export type ToggleId = 'face' | 'digitigrade' | 'ears' | 'jaw';

export interface KindSpec {
  fingers: boolean;
  nums: NumField[];
  toggles: Array<{ id: ToggleId; label: string }>;
  parts: boolean;
  defaults: Partial<RigTemplate>;
}

const spine: NumField = { id: 'spine', label: 'Spine', min: 1, max: 64 };
const neck: NumField = { id: 'neck', label: 'Neck', min: 1, max: 4 };
const neckLong: NumField = { id: 'neck', label: 'Neck', min: 1, max: 12 };
const tail: NumField = { id: 'tail', label: 'Tail', min: 0, max: 32 };

export const KIND_SPEC: Record<string, KindSpec> = {
  humanoid: { fingers: true, nums: [spine, neck, tail], toggles: [{ id: 'face', label: 'Face' }], parts: false, defaults: { fingers: 5, spine: 3, neck: 1, tail: 0 } },
  quadruped: {
    fingers: false,
    nums: [spine, neckLong, tail],
    toggles: [{ id: 'digitigrade', label: 'Digitigrade' }, { id: 'ears', label: 'Ears' }, { id: 'jaw', label: 'Jaw' }],
    parts: false,
    defaults: { fingers: 0, spine: 3, neck: 2, tail: 6, digitigrade: true, ears: false, jaw: true },
  },
  bird: { fingers: false, nums: [spine, neckLong, tail], toggles: [{ id: 'jaw', label: 'Jaw' }], parts: false, defaults: { fingers: 0, spine: 3, neck: 5, tail: 1, jaw: true } },
  multileg: {
    fingers: false,
    nums: [spine, { id: 'legs', label: 'Leg pairs', min: 2, max: 8 }, { id: 'segments', label: 'Leg segments', min: 3, max: 4 }, tail],
    toggles: [],
    parts: false,
    defaults: { fingers: 0, spine: 3, tail: 0, legs: 3, segments: 3 },
  },
  tentacle: { fingers: false, nums: [{ id: 'segments', label: 'Segments', min: 2, max: 64 }], toggles: [], parts: false, defaults: { fingers: 0, segments: 8 } },
  prop: { fingers: false, nums: [{ id: 'segments', label: 'Sockets', min: 0, max: 32 }], toggles: [], parts: false, defaults: { fingers: 0, segments: 2 } },
  mechanical: {
    fingers: false,
    nums: [{ id: 'legs', label: 'Pistons', min: 0, max: 16 }, { id: 'segments', label: 'Parts', min: 0, max: 32 }, { id: 'tail', label: 'Wheels', min: 0, max: 16 }],
    toggles: [],
    parts: true,
    defaults: { fingers: 0, segments: 3, legs: 0, tail: 0 },
  },
};

export const KIND_KEYS = Object.keys(KIND_SPEC);

export function specOf(kind: string): KindSpec {
  return Object.hasOwn(KIND_SPEC, kind) ? KIND_SPEC[kind] : KIND_SPEC.humanoid;
}

export function templateFor(kind: string, extra?: Partial<RigTemplate>): RigTemplate {
  const base: RigTemplate = { kind, fingers: 5, spine: 3, neck: 1, tail: 0, face: false };
  return { ...base, ...specOf(kind).defaults, ...extra, kind };
}
