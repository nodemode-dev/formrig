import type * as THREE from 'three';

export type BindMethod = 'voxel' | 'closest' | 'hierarchy' | 'heat';
export type PartMode = 'body' | 'rigid' | 'cloth' | 'hair' | 'ignore';
export type BrushMode = 'replace' | 'add' | 'subtract' | 'scale' | 'smooth' | 'sharpen';
export type FalloffShape = 'smooth' | 'linear' | 'constant';
export type NormalizeMode = 'interactive' | 'post' | 'off';
export type DisplayMode = 'joint' | 'dominant';
export type ReportStatus = 'pass' | 'warn' | 'fail';

export const BIND_METHODS: BindMethod[] = ['voxel', 'closest', 'hierarchy', 'heat'];
export const PART_MODES: PartMode[] = ['body', 'rigid', 'cloth', 'hair', 'ignore'];
export const BRUSH_MODES: BrushMode[] = ['replace', 'add', 'subtract', 'scale', 'smooth', 'sharpen'];
export const FALLOFFS: FalloffShape[] = ['smooth', 'linear', 'constant'];
export const NORMALIZES: NormalizeMode[] = ['interactive', 'post', 'off'];

export interface SkinPart {
  component: number;
  mesh: number | string;
  vertices: number;
  kind: string;
  mode: PartMode;
  joint: number | null;
  reason: string;
}

export interface PartOverride { mode: PartMode; joint: number | null }

export interface BindSettings {
  method: BindMethod;
  max_influences: 4 | 8;
  resolution: number;
  smooth: number;
  prune: number;
}

export interface BindResult {
  method: string;
  seconds: number;
  per_part?: unknown[];
  warnings?: string[];
}

export interface ReportWorst { mesh: number; vertex: number; joint?: number; value: number }

export interface ReportSection {
  id: string;
  title: string;
  status: ReportStatus;
  value: number | string;
  detail: string;
  worst: ReportWorst[];
}

export interface SkinReport {
  score: number;
  sections: ReportSection[];
  poses: number;
  seconds: number;
}

export interface BrushSettings {
  mode: BrushMode;
  value: number;
  radius: number;
  strength: number;
  falloff: FalloffShape;
  mirror: boolean;
  normalize: NormalizeMode;
}

export interface WeightData {
  epoch: number;
  counts: number[];
  data: Float32Array;
}

export interface StrokeMesh { mesh: number; indices: number[]; falloff: number[] }

export interface Hit {
  mesh: number;
  vertex: number;
  point: THREE.Vector3;
  normal: THREE.Vector3;
  t: number;
}

export interface PaintHost {
  canvas: HTMLCanvasElement;
  view: HTMLElement;
  camera: THREE.PerspectiveCamera;
  request(): void;
  setPaintMouse(on: boolean): void;
  frameSphere(center: THREE.Vector3, radius: number): void;
}
