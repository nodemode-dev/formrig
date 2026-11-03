import type { Vec3 } from '../types';
import { readLicenceParts, type LicencePart } from './licence-parts';

export const ROLES = ['skin', 'eyeball_l', 'eyeball_r', 'teeth_upper', 'teeth_lower', 'tongue', 'lashes', 'brows', 'hair', 'other'] as const;
export type Role = (typeof ROLES)[number];

export const ROLE_LABEL: Record<Role, string> = {
  skin: 'Skin',
  eyeball_l: 'Left eyeball',
  eyeball_r: 'Right eyeball',
  teeth_upper: 'Upper teeth',
  teeth_lower: 'Lower teeth',
  tongue: 'Tongue',
  lashes: 'Lashes',
  brows: 'Brows',
  hair: 'Hair',
  other: 'Other',
};

export const TIERS = ['core', 'standard', 'rich'] as const;
export type Tier = (typeof TIERS)[number];

export const TIER_LABEL: Record<Tier, string> = { core: 'Core', standard: 'Standard', rich: 'Rich' };
export const TIER_NOTE: Record<Tier, string> = {
  core: 'Jaw and both eyes',
  standard: 'Adds eyelids, tongue and teeth',
  rich: 'Adds lip, brow, cheek and nostril joints',
};

export const LANDMARK_NAMES = [
  'head_top', 'forehead',
  'brow_l_inner', 'brow_l_mid', 'brow_l_outer', 'brow_r_inner', 'brow_r_mid', 'brow_r_outer',
  'eye_l_inner', 'eye_l_outer', 'eye_l_upper', 'eye_l_lower', 'eye_l_center',
  'eye_r_inner', 'eye_r_outer', 'eye_r_upper', 'eye_r_lower', 'eye_r_center',
  'nose_bridge', 'nose_tip', 'nose_base', 'nostril_l', 'nostril_r',
  'cheek_l', 'cheek_r',
  'mouth_l', 'mouth_r', 'mouth_center',
  'lip_upper_mid', 'lip_lower_mid', 'lip_upper_l', 'lip_upper_r', 'lip_lower_l', 'lip_lower_r',
  'chin', 'jaw_l', 'jaw_r', 'jaw_pivot_l', 'jaw_pivot_r',
  'ear_l', 'ear_r',
] as const;

export const INTERIOR = /(^eye_[lr]_center$|^jaw_pivot_[lr]$)/;

export interface FacePart { mesh: number; component: number | null; role: string; auto: boolean; name?: string; vertices?: number }
export interface FaceLandmark { p: Vec3; confidence: number; source: string }
export interface FaceInfo {
  parts: FacePart[];
  landmarks: Map<string, FaceLandmark>;
  tier: Tier | null;
  joints: string[];
  target: Vec3 | null;
  lookType: LookType | null;
  mouth: MouthInfo | null;
}

export type LookType = 'bone' | 'expression';
export const LOOK_TYPES: Array<[LookType, string]> = [['bone', 'Eye joints'], ['expression', 'Look shapes']];

export type Stylized = 'auto' | 'off' | 'force';
export const STYLIZED: Array<[Stylized, string]> = [['auto', 'Auto'], ['off', 'Off'], ['force', 'On']];

export interface MouthInfo { source: string; lipsPresent: boolean; confidence: number; needsManual: boolean }

export const EMPTY_FACE: FaceInfo = { parts: [], landmarks: new Map(), tier: null, joints: [], target: null, lookType: null, mouth: null };

const isRecord = (v: unknown): v is Record<string, unknown> => typeof v === 'object' && v !== null && !Array.isArray(v);

function vec(v: unknown): Vec3 | null {
  if (!Array.isArray(v) || v.length < 3) return null;
  const a = [Number(v[0]), Number(v[1]), Number(v[2])];
  return a.every((n) => Number.isFinite(n)) ? [a[0] as number, a[1] as number, a[2] as number] : null;
}

export function readParts(raw: unknown): FacePart[] {
  const list = Array.isArray(raw) ? raw : isRecord(raw) && Array.isArray(raw.parts) ? raw.parts : [];
  const out: FacePart[] = [];
  for (const p of list) {
    if (!isRecord(p) || typeof p.mesh !== 'number') continue;
    out.push({
      mesh: p.mesh,
      component: typeof p.component === 'number' ? p.component : null,
      role: typeof p.role === 'string' ? p.role : 'other',
      auto: p.auto === true,
      name: typeof p.name === 'string' ? p.name : undefined,
      vertices: typeof p.vertices === 'number' ? p.vertices : undefined,
    });
  }
  return out;
}

export function readFace(raw: unknown): FaceInfo {
  const root = isRecord(raw) && isRecord(raw.face) ? raw.face : raw;
  if (!isRecord(root)) return { ...EMPTY_FACE, parts: [], landmarks: new Map(), joints: [] };
  const landmarks = new Map<string, FaceLandmark>();
  if (isRecord(root.landmarks)) {
    for (const [name, v] of Object.entries(root.landmarks)) {
      if (!isRecord(v)) continue;
      const p = vec(v.p);
      if (p) landmarks.set(name, { p, confidence: typeof v.confidence === 'number' ? v.confidence : 1, source: typeof v.source === 'string' ? v.source : 'geometric' });
    }
  }
  const tier = typeof root.tier === 'string' && (TIERS as readonly string[]).includes(root.tier) ? (root.tier as Tier) : null;
  const joints = Array.isArray(root.joints) ? root.joints.filter((j): j is string => typeof j === 'string') : [];
  const look = isRecord(root.lookat) ? vec(root.lookat.target) : null;
  const lt = isRecord(root.lookat) ? root.lookat.type : null;
  return { parts: readParts(root), landmarks, tier, joints, target: look, lookType: lt === 'bone' || lt === 'expression' ? lt : null, mouth: readMouth(root.mouth ?? (isRecord(root.landmarks) ? root.landmarks.mouth : null)) };
}

export function readMouth(raw: unknown): MouthInfo | null {
  if (!isRecord(raw)) return null;
  return {
    source: typeof raw.source === 'string' ? raw.source : '',
    lipsPresent: raw.lipsPresent !== false,
    confidence: typeof raw.confidence === 'number' && Number.isFinite(raw.confidence) ? raw.confidence : 1,
    needsManual: raw.needs_manual === true,
  };
}

export interface AddonInfo {
  id: string;
  name: string;
  license: string;
  licenseUrl: string;
  parts?: LicencePart[];
  sizeMb: number | null;
  installed: boolean;
  available: boolean;
  message: string;
  note?: string;
}

export function readAddon(raw: unknown): AddonInfo | null {
  if (!isRecord(raw) || typeof raw.id !== 'string') return null;
  const st = isRecord(raw.status) ? raw.status : raw;
  const state = typeof st.state === 'string' ? st.state : typeof raw.status === 'string' ? raw.status : '';
  const size = Number(raw.size_mb);
  return {
    id: raw.id,
    name: typeof raw.name === 'string' ? raw.name : raw.id,
    license: typeof raw.license_name === 'string' ? raw.license_name : typeof raw.license === 'string' ? raw.license : '',
    licenseUrl: typeof raw.license_url === 'string' ? raw.license_url : '',
    parts: readLicenceParts(raw.license_parts),
    sizeMb: Number.isFinite(size) && size > 0 ? size : null,
    installed: st.installed === true || state === 'installed',
    available: st.installable !== false,
    message: typeof st.message === 'string' ? st.message : '',
    note: typeof st.note === 'string' ? st.note : '',
  };
}
