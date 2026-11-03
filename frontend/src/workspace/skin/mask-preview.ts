import { deformStore, type DeformMethod } from '../deform';

class MaskPreview {
  private back: DeformMethod = 'dqs';

  get painted(): boolean {
    return deformStore.maskPainted;
  }

  get on(): boolean {
    return deformStore.view.method === 'blended';
  }

  set(on: boolean): void {
    if (on === this.on) return;
    if (on) {
      this.back = deformStore.view.method;
      deformStore.setMethod('blended');
    } else {
      deformStore.setMethod(this.back === 'blended' ? 'dqs' : this.back);
    }
  }

  onChange(cb: () => void): void {
    deformStore.onChange(cb);
  }
}

export const previewMask = new MaskPreview();
