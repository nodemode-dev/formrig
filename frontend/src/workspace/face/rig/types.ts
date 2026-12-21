export const POSES = ['smile', 'grin', 'frown', 'surprise', 'fear', 'anger', 'disgust', 'sadness', 'contempt', 'kiss', 'blow', 'wide_open', 'squint', 'blink', 'wink_left', 'wink_right', 'pout', 'sneer_left'];

export const POSE_LABEL: Record<string, string> = {
  smile: 'Smile', grin: 'Grin', frown: 'Frown', surprise: 'Surprise', fear: 'Fear', anger: 'Anger', disgust: 'Disgust', sadness: 'Sadness', contempt: 'Contempt', kiss: 'Kiss', blow: 'Blow',
  wide_open: 'Wide open', squint: 'Squint', blink: 'Blink', wink_left: 'Wink left', wink_right: 'Wink right', pout: 'Pout', sneer_left: 'Sneer left',
};

export interface RigState { ready: boolean; present: number; total: number }

export interface EyeTarget { ready: boolean; warnings: string[] }

export interface EyeOutcome { name: string; blinksPerMinute: number; warnings: string[] }

export interface RigOptions { pose: string; amount: number; mirror: boolean; replace: boolean }

export interface EyeOptions { seed: number; seconds: number; blinkGap: number; lookAway: number; name: string }

export const RIG_DEFAULTS: RigOptions = { pose: 'smile', amount: 1, mirror: false, replace: true };

export const EYE_DEFAULTS: EyeOptions = { seed: 1, seconds: 10, blinkGap: 4.2, lookAway: 0.25, name: '' };

const rec = (v: unknown): Record<string, unknown> => (v && typeof v === 'object' && !Array.isArray(v) ? (v as Record<string, unknown>) : {});
const num = (v: unknown, d = 0): number => (typeof v === 'number' && Number.isFinite(v) ? v : d);
const str = (v: unknown, d = ''): string => (typeof v === 'string' ? v : d);
const strs = (v: unknown): string[] => (Array.isArray(v) ? v.filter((x): x is string => typeof x === 'string') : []);
const within = (v: unknown, lo: number, hi: number, d: number): number => Math.min(hi, Math.max(lo, num(v, d)));

export function readRigOptions(raw: unknown): RigOptions {
  const r = rec(raw);
  const pose = str(r.pose);
  return { pose: POSES.includes(pose) ? pose : RIG_DEFAULTS.pose, amount: within(r.amount, 0, 4, 1), mirror: r.mirror === true, replace: r.replace !== false };
}

export function readEyeOptions(raw: unknown): EyeOptions {
  const r = rec(raw);
  return {
    seed: Math.round(within(r.seed, 0, 999999, EYE_DEFAULTS.seed)),
    seconds: within(r.seconds, 1, 600, EYE_DEFAULTS.seconds),
    blinkGap: within(r.blinkGap, 1, 30, EYE_DEFAULTS.blinkGap),
    lookAway: within(r.lookAway, 0, 1, EYE_DEFAULTS.lookAway),
    name: str(r.name),
  };
}

export function readRigState(raw: unknown): RigState {
  const r = rec(raw);
  return { ready: r.ready === true, present: num(r.present), total: num(r.total, 72) };
}

export function readEyeTarget(raw: unknown): EyeTarget {
  const r = rec(raw);
  return { ready: r.ready === true, warnings: strs(r.warnings) };
}

export function readEyeOutcome(raw: unknown): EyeOutcome {
  const r = rec(raw);
  return { name: str(r.name), blinksPerMinute: num(r.blinks_per_minute), warnings: strs(r.warnings) };
}
