import { t } from '../../ui/i18n';
import type { RigMarker } from '../types';

const BASE: Record<string, string> = {
  chin: 'Chin', neck: 'Neck base', pelvis: 'Pelvis', chest: 'Chest', shoulder: 'Shoulder', elbow: 'Elbow', wrist: 'Wrist',
  hip: 'Hip', knee: 'Knee', ankle: 'Ankle', toe: 'Toe', head_top: 'Head top', thumb: 'Thumb tip', fingers: 'Middle fingertip',
  eye: 'Eye', mouth: 'Mouth corner', nose: 'Nose tip', jaw: 'Jaw pivot', brow: 'Brow',
  head: 'Head', snout: 'Snout', tail_tip: 'Tail tip', front_ankle: 'Front ankle', front_toe: 'Front toe', stifle: 'Stifle', hock: 'Hock',
  hind_toe: 'Hind toe', beak: 'Beak tip', wing_root: 'Wing root', wing_elbow: 'Wing elbow', wing_wrist: 'Wing wrist', wing_tip: 'Wing tip',
  ear_base: 'Ear base', ear_tip: 'Ear tip', root: 'Root', tip: 'Tip', body: 'Body',
};

const SERIES: Array<[RegExp, string]> = [
  [/^neck_mid_\d+$/, 'Neck joint'],
  [/^mid_\d+$/, 'Segment'],
  [/^socket_\d+$/, 'Socket'],
  [/^part_\d+$/, 'Part'],
];

const side = (m: RigMarker): string => (m.side === 'left' ? t('Left') : m.side === 'right' ? t('Right') : '');

export function markerLabel(m: RigMarker): string {
  const num = (m.label.match(/\d+/g) ?? []).map(Number);
  const lead = side(m);
  const join = (...parts: string[]): string => parts.filter((p) => p !== '').join(' ');
  const pair = /^(.*)_[lr]$/.exec(m.id);
  const base = BASE[pair?.[1] ?? m.id];
  if (base) return lead ? join(lead, t(base).toLowerCase()) : t(base);
  for (const [re, name] of SERIES) if (re.test(m.id)) return join(t(name), String(num[0] ?? ''));
  if (/^leg_\d+_\d+_[lr]$/.test(m.id)) return join(lead, t('leg').toLowerCase(), String(num[0] ?? ''), num[1] === undefined ? t('attach') : `${t('joint')} ${num[1]}`);
  const piston = /^piston_\d+_(base|rod)$/.exec(m.id);
  if (piston) return join(t('Piston'), String(num[0] ?? ''), t(piston[1] === 'base' ? 'base' : 'rod'));
  const wheel = /^wheel_\d+(_axis)?$/.exec(m.id);
  if (wheel) return join(t('Wheel'), String(num[0] ?? ''), t(wheel[1] ? 'axis' : 'centre'));
  return m.label;
}
