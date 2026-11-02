import * as THREE from 'three';
import type { Collider } from './types';

const SEG = 28;
const ARC = 14;

function ring(out: number[], c: THREE.Vector3, u: THREE.Vector3, v: THREE.Vector3, r: number): void {
  for (let i = 0; i < SEG; i++) {
    const a = (i / SEG) * Math.PI * 2;
    const b = ((i + 1) / SEG) * Math.PI * 2;
    out.push(
      c.x + (u.x * Math.cos(a) + v.x * Math.sin(a)) * r, c.y + (u.y * Math.cos(a) + v.y * Math.sin(a)) * r, c.z + (u.z * Math.cos(a) + v.z * Math.sin(a)) * r,
      c.x + (u.x * Math.cos(b) + v.x * Math.sin(b)) * r, c.y + (u.y * Math.cos(b) + v.y * Math.sin(b)) * r, c.z + (u.z * Math.cos(b) + v.z * Math.sin(b)) * r,
    );
  }
}

function arc(out: number[], c: THREE.Vector3, u: THREE.Vector3, d: THREE.Vector3, r: number, sign: number): void {
  for (let i = 0; i < ARC; i++) {
    const a = (i / ARC) * Math.PI;
    const b = ((i + 1) / ARC) * Math.PI;
    out.push(
      c.x + (u.x * Math.cos(a) + d.x * Math.sin(a) * sign) * r, c.y + (u.y * Math.cos(a) + d.y * Math.sin(a) * sign) * r, c.z + (u.z * Math.cos(a) + d.z * Math.sin(a) * sign) * r,
      c.x + (u.x * Math.cos(b) + d.x * Math.sin(b) * sign) * r, c.y + (u.y * Math.cos(b) + d.y * Math.sin(b) * sign) * r, c.z + (u.z * Math.cos(b) + d.z * Math.sin(b) * sign) * r,
    );
  }
}

export function colliderVerts(c: Collider): Float32Array {
  const out: number[] = [];
  const a = new THREE.Vector3(...(c.shape.offset as [number, number, number]));
  const r = Math.max(c.shape.radius, 1e-4);
  const x = new THREE.Vector3(1, 0, 0);
  const y = new THREE.Vector3(0, 1, 0);
  const z = new THREE.Vector3(0, 0, 1);
  if (c.shape.kind === 'sphere') {
    ring(out, a, x, y, r);
    ring(out, a, y, z, r);
    ring(out, a, z, x, r);
    return new Float32Array(out);
  }
  const b = new THREE.Vector3(...(c.shape.tail as [number, number, number]));
  const d = b.clone().sub(a);
  if (d.length() < 1e-6) {
    ring(out, a, x, y, r);
    ring(out, a, y, z, r);
    ring(out, a, z, x, r);
    return new Float32Array(out);
  }
  d.normalize();
  const helper = Math.abs(d.y) < 0.9 ? y : x;
  const u = new THREE.Vector3().crossVectors(d, helper).normalize();
  const v = new THREE.Vector3().crossVectors(d, u).normalize();
  ring(out, a, u, v, r);
  ring(out, b, u, v, r);
  for (const dir of [u, v]) {
    for (const s of [1, -1]) {
      const p = dir.clone().multiplyScalar(r * s);
      out.push(a.x + p.x, a.y + p.y, a.z + p.z, b.x + p.x, b.y + p.y, b.z + p.z);
    }
  }
  const back = d.clone().negate();
  arc(out, a, u, back, r, 1);
  arc(out, a, v, back, r, 1);
  arc(out, b, u, d, r, 1);
  arc(out, b, v, d, r, 1);
  return new Float32Array(out);
}

interface Drawn { line: THREE.LineSegments; key: string; parent: THREE.Object3D }

export class ColliderOverlay {
  private readonly drawn = new Map<string, Drawn>();
  private readonly probe: HTMLElement;
  private color = new THREE.Color();
  private visible = true;
  private dirty = true;

  constructor(view: HTMLElement, private readonly request: () => void) {
    this.probe = document.createElement('span');
    this.probe.hidden = true;
    view.appendChild(this.probe);
    new MutationObserver(() => { this.dirty = true; this.request(); }).observe(document.documentElement, { attributes: true, attributeFilter: ['class', 'style', 'data-theme'] });
  }

  private token(name: string): THREE.Color {
    this.probe.style.color = '';
    this.probe.style.color = `var(${name})`;
    const raw = getComputedStyle(this.probe).color;
    const parts = raw.replace(/^(rgba?|color)\(/, '').replace(/\)$/, '').replace('srgb', '').split(/[\s,/]+/).filter(Boolean).map(Number);
    const c = new THREE.Color();
    if (parts.length >= 3 && parts.slice(0, 3).every((n) => Number.isFinite(n))) {
      const scale = raw.startsWith('color(') ? 1 : 255;
      c.setRGB((parts[0] ?? 0) / scale, (parts[1] ?? 0) / scale, (parts[2] ?? 0) / scale, THREE.SRGBColorSpace);
    }
    return c;
  }

  private paintColor(): void {
    this.dirty = false;
    this.color = this.token('--warn');
    for (const d of this.drawn.values()) (d.line.material as THREE.LineBasicMaterial).color.copy(this.color);
  }

  forget(): void {
    this.drawn.clear();
  }

  sync(root: THREE.Object3D | null, colliders: Collider[], bones: Map<string, THREE.Object3D>, show: boolean): void {
    this.visible = show;
    const seen = new Set<string>();
    if (root) {
      for (const c of colliders) {
        const bone = bones.get(c.joint);
        if (!bone) continue;
        seen.add(c.name);
        const key = `${c.joint}|${c.shape.kind}|${c.shape.offset.join(',')}|${'tail' in c.shape ? c.shape.tail.join(',') : ''}|${c.shape.radius}`;
        const have = this.drawn.get(c.name);
        if (have && have.key === key && have.parent === bone) { have.line.visible = show; continue; }
        if (have) this.drop(have);
        const geo = new THREE.BufferGeometry().setAttribute('position', new THREE.BufferAttribute(colliderVerts(c), 3));
        const mat = new THREE.LineBasicMaterial({ transparent: true, opacity: 0.9, depthTest: false });
        const line = new THREE.LineSegments(geo, mat);
        line.renderOrder = 12;
        line.frustumCulled = false;
        line.name = `frg-collider-${c.name}`;
        line.visible = show;
        bone.updateWorldMatrix(true, false);
        const ws = bone.getWorldScale(new THREE.Vector3());
        line.scale.set(1 / Math.max(ws.x, 1e-6), 1 / Math.max(ws.y, 1e-6), 1 / Math.max(ws.z, 1e-6));
        bone.add(line);
        this.drawn.set(c.name, { line, key, parent: bone });
        this.dirty = true;
      }
    }
    for (const [name, d] of this.drawn) {
      if (seen.has(name)) continue;
      this.drop(d);
      this.drawn.delete(name);
    }
    if (this.dirty) this.paintColor();
    this.request();
  }

  beforeRender(): void {
    if (this.dirty && this.drawn.size) this.paintColor();
  }

  private drop(d: Drawn): void {
    d.parent.remove(d.line);
    d.line.geometry.dispose();
    (d.line.material as THREE.Material).dispose();
  }

  get shown(): boolean { return this.visible; }
}
