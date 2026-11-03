export type DeformMethod = 'lbs' | 'dqs' | 'blended' | 'delta_mush';

export interface ViewState {
  method: DeformMethod;
  heat: boolean;
}

export interface DeformSettings {
  iterations: number;
  step: number;
}

export type DeformNotice = 'none' | 'preparing' | 'no_float' | 'mismatch' | 'failed';

export const ITERATION_RANGE: [number, number] = [1, 30];
export const STEP_RANGE: [number, number] = [0.1, 1];
export const HEAT_LIMIT = Math.log2(1.5);

type Listener = () => void;

class DeformStore {
  view: ViewState = { method: 'lbs', heat: false };
  settings: DeformSettings = { iterations: 10, step: 0.5 };
  floatTargets = true;
  scaledBones = 0;
  maskPainted = false;
  notice: DeformNotice = 'none';
  available = false;
  private readonly listeners = new Set<Listener>();
  private readonly sizes = new Set<Listener>();

  onChange(cb: Listener): () => void {
    this.listeners.add(cb);
    return () => { this.listeners.delete(cb); };
  }

  onSettings(cb: Listener): () => void {
    this.sizes.add(cb);
    return () => { this.sizes.delete(cb); };
  }

  private emit(): void {
    for (const cb of this.listeners) cb();
  }

  setMethod(method: DeformMethod): void {
    if (method === this.view.method) return;
    this.view = { ...this.view, method };
    this.emit();
  }

  setHeat(on: boolean): void {
    if (on === this.view.heat) return;
    this.view = { ...this.view, heat: on };
    this.emit();
  }

  setSettings(next: Partial<DeformSettings>): void {
    const iterations = Math.round(Math.min(ITERATION_RANGE[1], Math.max(ITERATION_RANGE[0], next.iterations ?? this.settings.iterations)));
    const step = Math.round(Math.min(STEP_RANGE[1], Math.max(STEP_RANGE[0], next.step ?? this.settings.step)) * 100) / 100;
    if (iterations === this.settings.iterations && step === this.settings.step) return;
    this.settings = { iterations, step };
    for (const cb of this.sizes) cb();
    this.emit();
  }

  report(patch: { floatTargets?: boolean; scaledBones?: number; notice?: DeformNotice; available?: boolean; maskPainted?: boolean }): void {
    const f = patch.floatTargets ?? this.floatTargets;
    const s = patch.scaledBones ?? this.scaledBones;
    const n = patch.notice ?? this.notice;
    const a = patch.available ?? this.available;
    const m = patch.maskPainted ?? this.maskPainted;
    if (f === this.floatTargets && s === this.scaledBones && n === this.notice && a === this.available && m === this.maskPainted) return;
    this.maskPainted = m;
    this.floatTargets = f;
    this.scaledBones = s;
    this.notice = n;
    this.available = a;
    this.emit();
  }
}

export const deformStore = new DeformStore();
