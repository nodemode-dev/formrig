import { el, patchList, q, setClass, setHidden, setStyleVar, setTitle } from '../../ui/dom';
import { jointPosition, type JointInfo } from '../types';
import type { ControlsController } from './controller';
import type { ControlInfo } from './types';

const W = 100;
const H = 125;
const PAD = 8;
const SVG = 'http://www.w3.org/2000/svg';

interface Frame { side: boolean; cx: number; cy: number; scale: number }

export class ControlPicker {
  private readonly bones: SVGGElement;
  private readonly dots: HTMLElement;
  private frame: Frame = { side: false, cx: 0, cy: 0, scale: 1 };
  private boneKey = '';

  constructor(root: HTMLElement, private readonly ctl: ControlsController) {
    root.insertAdjacentHTML('beforeend',
      `<div class="frg-ws-picker"><svg class="frg-ws-picker-svg" viewBox="0 0 ${W} ${H}" preserveAspectRatio="xMidYMid meet" aria-hidden="true"><g class="frg-ws-picker-bones"></g></svg><div class="frg-ws-picker-dots"></div></div>`);
    this.bones = q<SVGGElement>(root, '.frg-ws-picker-bones');
    this.dots = q(root, '.frg-ws-picker-dots');
    this.dots.addEventListener('click', (e) => {
      const b = (e.target as HTMLElement).closest<HTMLElement>('.frg-ws-pdot');
      if (b?.dataset.key) ctl.select(b.dataset.key === ctl.selected ? null : b.dataset.key);
    });
    this.dots.addEventListener('pointerover', (e) => {
      const b = (e.target as HTMLElement).closest<HTMLElement>('.frg-ws-pdot');
      ctl.overlay?.setHoverName(b?.dataset.key ?? null);
    });
    this.dots.addEventListener('pointerleave', () => ctl.overlay?.setHoverName(null));
    ctl.onChange(() => this.paint());
    this.paint();
  }

  private layout(joints: JointInfo[]): void {
    const pts = joints.map(jointPosition);
    const ext = (i: number): [number, number] => {
      let lo = Infinity;
      let hi = -Infinity;
      for (const p of pts) { const v = p[i] ?? 0; lo = Math.min(lo, v); hi = Math.max(hi, v); }
      return pts.length ? [lo, hi] : [0, 1];
    };
    const [x0, x1] = ext(0);
    const [y0, y1] = ext(1);
    const [z0, z1] = ext(2);
    const side = z1 - z0 > (x1 - x0) * 1.2;
    const [h0, h1] = side ? [z0, z1] : [x0, x1];
    const w = Math.max(h1 - h0, 1e-3);
    const h = Math.max(y1 - y0, 1e-3);
    const scale = Math.min((W - PAD * 2) / w, (H - PAD * 2) / h);
    this.frame = { side, cx: (h0 + h1) / 2, cy: (y0 + y1) / 2, scale };
  }

  private project(x: number, y: number, z: number): [number, number] {
    const f = this.frame;
    return [W / 2 + ((f.side ? z : x) - f.cx) * f.scale, H / 2 - (y - f.cy) * f.scale];
  }

  private paintBones(joints: JointInfo[]): void {
    const key = joints.map((j) => `${j.name}:${j.parent}:${j.world[12]?.toFixed(2)}:${j.world[13]?.toFixed(2)}`).join('|');
    if (key === this.boneKey) return;
    this.boneKey = key;
    this.layout(joints);
    this.bones.replaceChildren();
    for (const j of joints) {
      if (j.parent === null) continue;
      const p = joints[j.parent];
      if (!p) continue;
      const a = jointPosition(p);
      const b = jointPosition(j);
      const [ax, ay] = this.project(a[0], a[1], a[2]);
      const [bx, by] = this.project(b[0], b[1], b[2]);
      const line = document.createElementNS(SVG, 'line');
      line.setAttribute('x1', ax.toFixed(2));
      line.setAttribute('y1', ay.toFixed(2));
      line.setAttribute('x2', bx.toFixed(2));
      line.setAttribute('y2', by.toFixed(2));
      this.bones.appendChild(line);
    }
  }

  private paint(): void {
    const c = this.ctl;
    this.paintBones(c.joints);
    const layerOn = new Map(c.state.layers.map((l) => [l.name, l.visible]));
    const rank = (k: string): number => (k === 'props' ? 0 : k === 'ik' || k === 'pole' ? 2 : k === 'root' || k === 'master' ? 3 : 1);
    const list = c.state.controls.filter((x) => c.restWorlds.has(x.name)).sort((a, b) => rank(a.kind) - rank(b.kind));
    const placed = new Map<string, [number, number]>();
    const taken: Array<[number, number]> = [];
    const STEP = 8;
    const dirs: Array<[number, number]> = [[1, 0], [-1, 0], [0, 1], [0, -1], [1, 1], [-1, -1], [1, -1], [-1, 1]];
    for (const x of list) {
      const w = c.restWorlds.get(x.name) ?? [];
      const base = this.project(w[12] ?? 0, w[13] ?? 0, w[14] ?? 0);
      let at = base;
      for (let ring = 1; ring < 4 && taken.some((p) => Math.hypot(p[0] - at[0], p[1] - at[1]) < STEP * 0.8); ring++) {
        const free = dirs.map((d): [number, number] => [base[0] + d[0] * STEP * ring, base[1] + d[1] * STEP * ring]).find((cand) => !taken.some((p) => Math.hypot(p[0] - cand[0], p[1] - cand[1]) < STEP * 0.8));
        if (free) { at = free; break; }
      }
      taken.push(at);
      placed.set(x.name, at);
    }
    patchList(this.dots, list, {
      key: (x) => x.name,
      create: () => el('<button type="button" class="frg-ws-pdot" tabindex="-1"></button>'),
      update: (node, x: ControlInfo) => {
        const [px, py] = placed.get(x.name) ?? [0, 0];
        setStyleVar(node, '--x', `${((px / W) * 100).toFixed(2)}%`);
        setStyleVar(node, '--y', `${((py / H) * 100).toFixed(2)}%`);
        node.dataset.side = x.side;
        node.dataset.kind = x.kind;
        setTitle(node, x.name);
        setClass(node, 'is-selected', x.name === c.selected);
        setHidden(node, layerOn.get(x.layer) === false);
      },
    });
  }
}
