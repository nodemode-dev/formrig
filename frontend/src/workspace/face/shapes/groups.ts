export type GroupId = 'eyes' | 'jaw' | 'mouth' | 'brow' | 'cheek' | 'nose' | 'tongue' | 'custom' | 'corrective';

export const GROUP_ORDER: GroupId[] = ['eyes', 'jaw', 'mouth', 'brow', 'cheek', 'nose', 'tongue', 'custom', 'corrective'];

export const GROUP_LABEL: Record<GroupId, string> = {
  eyes: 'Eyes',
  jaw: 'Jaw',
  mouth: 'Mouth',
  brow: 'Brow',
  cheek: 'Cheek',
  nose: 'Nose',
  tongue: 'Tongue',
  custom: 'Custom',
  corrective: 'Corrective',
};

const SIDED = (base: string[]): string[] => base.flatMap((b) => [`${b}Left`, `${b}Right`]);

const ARKIT: Record<Exclude<GroupId, 'custom' | 'corrective'>, string[]> = {
  eyes: SIDED(['eyeBlink', 'eyeLookDown', 'eyeLookIn', 'eyeLookOut', 'eyeLookUp', 'eyeSquint', 'eyeWide']),
  jaw: ['jawForward', 'jawLeft', 'jawRight', 'jawOpen'],
  mouth: [
    'mouthClose', 'mouthFunnel', 'mouthPucker', 'mouthLeft', 'mouthRight',
    ...SIDED(['mouthSmile', 'mouthFrown', 'mouthDimple', 'mouthStretch']),
    'mouthRollLower', 'mouthRollUpper', 'mouthShrugLower', 'mouthShrugUpper',
    ...SIDED(['mouthPress', 'mouthLowerDown', 'mouthUpperUp']),
  ],
  brow: [...SIDED(['browDown']), 'browInnerUp', ...SIDED(['browOuterUp'])],
  cheek: ['cheekPuff', ...SIDED(['cheekSquint'])],
  nose: SIDED(['noseSneer']),
  tongue: ['tongueOut'],
};

const LOOKUP = new Map<string, GroupId>();
const RANK = new Map<string, number>();
for (const id of Object.keys(ARKIT) as Array<keyof typeof ARKIT>) {
  ARKIT[id].forEach((n, i) => { LOOKUP.set(n, id); RANK.set(n, i); });
}

export function groupOf(name: string): GroupId {
  const hit = LOOKUP.get(name);
  if (hit) return hit;
  return name.startsWith('corr_') ? 'corrective' : 'custom';
}

export function rankOf(name: string): number {
  return RANK.get(name) ?? Number.MAX_SAFE_INTEGER;
}

export const ARKIT_COUNT = LOOKUP.size;
