import * as THREE from 'three';

export const RAMP_STEPS = 33;

const END_COOL: [number, number, number] = [59, 76, 192];
const END_MID: [number, number, number] = [221, 221, 221];
const END_WARM: [number, number, number] = [180, 4, 38];
const WHITE = [0.9505, 1.0, 1.089];

type Msh = { m: number; s: number; h: number };

const toLinear = (c: number): number => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
const toSrgb = (c: number): number => (c <= 0.0031308 ? c * 12.92 : 1.055 * c ** (1 / 2.4) - 0.055);
const lab = (t: number): number => (t > 0.008856 ? Math.cbrt(t) : 7.787 * t + 16 / 116);
const unlab = (t: number): number => (t * t * t > 0.008856 ? t * t * t : (t - 16 / 116) / 7.787);

function rgbToMsh(rgb: [number, number, number]): Msh {
  const [r, g, b] = rgb.map((v) => toLinear(v / 255)) as [number, number, number];
  const x = 0.4124564 * r + 0.3575761 * g + 0.1804375 * b;
  const y = 0.2126729 * r + 0.7151522 * g + 0.072175 * b;
  const z = 0.0193339 * r + 0.119192 * g + 0.9503041 * b;
  const fx = lab(x / (WHITE[0] as number));
  const fy = lab(y / (WHITE[1] as number));
  const fz = lab(z / (WHITE[2] as number));
  const L = 116 * fy - 16;
  const A = 500 * (fx - fy);
  const B = 200 * (fy - fz);
  const m = Math.hypot(L, A, B);
  return { m, s: m > 0.001 ? Math.acos(Math.min(1, Math.max(-1, L / m))) : 0, h: Math.atan2(B, A) };
}

function mshToRgb(c: Msh): [number, number, number] {
  const L = c.m * Math.cos(c.s);
  const A = c.m * Math.sin(c.s) * Math.cos(c.h);
  const B = c.m * Math.sin(c.s) * Math.sin(c.h);
  const fy = (L + 16) / 116;
  const fx = fy + A / 500;
  const fz = fy - B / 200;
  const x = (WHITE[0] as number) * unlab(fx);
  const y = (WHITE[1] as number) * unlab(fy);
  const z = (WHITE[2] as number) * unlab(fz);
  const r = 3.2404542 * x - 1.5371385 * y - 0.4985314 * z;
  const g = -0.969266 * x + 1.8760108 * y + 0.041556 * z;
  const bl = 0.0556434 * x - 0.2040259 * y + 1.0572252 * z;
  return [r, g, bl].map((v) => Math.min(1, Math.max(0, toSrgb(Math.min(1, Math.max(0, v)))))) as [number, number, number];
}

function adjustHue(c: Msh, unsatM: number): number {
  if (c.m >= unsatM - 0.1) return c.h;
  const spin = (c.s * Math.sqrt(unsatM * unsatM - c.m * c.m)) / (c.m * Math.sin(c.s));
  return c.h > -Math.PI / 3 ? c.h + spin : c.h - spin;
}

function blend(a: [number, number, number], b: [number, number, number], at: number): [number, number, number] {
  const c1 = rgbToMsh(a);
  const c2 = rgbToMsh(b);
  let k = at;
  const turn = Math.abs(c1.h - c2.h);
  const gap = Math.min(turn, 2 * Math.PI - turn);
  if (c1.s > 0.05 && c2.s > 0.05 && gap > Math.PI / 3) {
    const mid = Math.max(c1.m, c2.m, 88);
    if (k < 0.5) { c2.m = mid; c2.s = 0; c2.h = 0; k *= 2; } else { c1.m = mid; c1.s = 0; c1.h = 0; k = 2 * k - 1; }
  }
  if (c1.s < 0.05 && c2.s > 0.05) c1.h = adjustHue(c2, c1.m);
  else if (c2.s < 0.05 && c1.s > 0.05) c2.h = adjustHue(c1, c2.m);
  return mshToRgb({ m: (1 - k) * c1.m + k * c2.m, s: (1 - k) * c1.s + k * c2.s, h: (1 - k) * c1.h + k * c2.h });
}

export function buildRamp(): THREE.Vector3[] {
  const out: THREE.Vector3[] = [];
  const c = new THREE.Color();
  for (let i = 0; i < RAMP_STEPS; i++) {
    const x = i / (RAMP_STEPS - 1);
    const rgb = x === 0.5 ? END_MID.map((v) => v / 255) : x < 0.5 ? blend(END_COOL, END_MID, x * 2) : blend(END_MID, END_WARM, x * 2 - 1);
    c.setRGB(rgb[0] as number, rgb[1] as number, rgb[2] as number, THREE.SRGBColorSpace);
    out.push(new THREE.Vector3(c.r, c.g, c.b));
  }
  out[0]?.set(...srgb(END_COOL));
  out[RAMP_STEPS - 1]?.set(...srgb(END_WARM));
  return out;
}

function srgb(rgb: [number, number, number]): [number, number, number] {
  const c = new THREE.Color().setRGB(rgb[0] / 255, rgb[1] / 255, rgb[2] / 255, THREE.SRGBColorSpace);
  return [c.r, c.g, c.b];
}
