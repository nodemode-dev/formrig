import * as THREE from 'three';
import { BoneFollow } from './follow';
import type { JointInfo } from '../types';

export interface ClipMeta { fps: number; frames: number }

export interface PlayerState {
  clip: string | null;
  time: number;
  playing: boolean;
  speed: number;
  loop: boolean;
}

const EDGE = 1e-4;

export class Player {
  readonly state: PlayerState = { clip: null, time: 0, playing: false, speed: 1, loop: true };
  clips: THREE.AnimationClip[] = [];
  meta: ClipMeta[] = [];
  follow: BoneFollow | null = null;
  pending: string | null = null;
  private root: THREE.Object3D | null = null;
  private mixer: THREE.AnimationMixer | null = null;
  private action: THREE.AnimationAction | null = null;
  private last = 0;
  private chosen = -1;
  private onLive: (pos: Float32Array | null) => void = () => undefined;
  private onChange: () => void = () => undefined;

  bind(onLive: (pos: Float32Array | null) => void, onChange: () => void): void {
    this.onLive = onLive;
    this.onChange = onChange;
  }

  get index(): number {
    return this.state.clip === null ? -1 : this.chosen;
  }

  private find(name: string, at: number): number {
    return [at, at - 1].find((i) => this.clips[i]?.name === name) ?? this.clips.findIndex((c) => c.name === name);
  }

  get duration(): number {
    return this.action ? this.action.getClip().duration : 0;
  }

  get active(): boolean {
    return this.action !== null;
  }

  attach(root: THREE.Object3D | null, clips: THREE.AnimationClip[], joints: JointInfo[]): void {
    this.release();
    this.root = root;
    this.clips = clips;
    this.follow = root && joints.length ? new BoneFollow(root, joints) : null;
    this.mixer = root && clips.length ? new THREE.AnimationMixer(root) : null;
    const want = this.pending ?? this.state.clip;
    const keepTime = this.pending === null;
    const index = want === null ? -1 : this.find(want, this.pending === null ? this.chosen : -1);
    if (index < 0) {
      this.state.clip = null;
      this.state.playing = false;
      this.state.time = 0;
    } else {
      if (!keepTime) { this.state.time = 0; this.state.playing = true; }
      this.start(index);
    }
    this.pending = null;
    this.last = performance.now();
    this.publish();
    this.onChange();
  }

  private release(): void {
    if (this.mixer) {
      this.mixer.stopAllAction();
      if (this.root) this.mixer.uncacheRoot(this.root);
    }
    this.mixer = null;
    this.action = null;
  }

  private start(index: number): void {
    const clip = this.clips[index];
    if (!clip || !this.mixer) return;
    this.mixer.stopAllAction();
    const action = this.mixer.clipAction(clip);
    action.setLoop(THREE.LoopRepeat, Infinity);
    action.enabled = true;
    action.play();
    this.action = action;
    this.chosen = index;
    this.state.clip = clip.name;
    this.state.time = Math.min(Math.max(0, this.state.time), clip.duration);
    this.apply();
  }

  select(index: number, play: boolean): void {
    if (index < 0 || index >= this.clips.length) {
      this.stop();
      return;
    }
    this.state.time = 0;
    this.state.playing = play;
    this.last = performance.now();
    this.start(index);
    this.publish();
    this.onChange();
  }

  request(name: string, at = -1): boolean {
    const index = this.find(name, at);
    if (index < 0) { this.pending = name; return false; }
    this.select(index, true);
    return true;
  }

  private apply(): void {
    if (!this.action || !this.mixer) return;
    const d = this.action.getClip().duration;
    this.action.time = Math.min(this.state.time, Math.max(0, d - EDGE));
    this.mixer.update(0);
  }

  private publish(): void {
    this.onLive(this.action && this.follow ? this.follow.update() : null);
  }

  play(): void {
    if (!this.action) return;
    if (!this.state.loop && this.state.time >= this.duration - EDGE) this.state.time = 0;
    this.state.playing = true;
    this.last = performance.now();
    this.apply();
    this.publish();
    this.onChange();
  }

  pause(): void {
    if (!this.state.playing) return;
    this.state.playing = false;
    this.onChange();
  }

  toggle(): void {
    if (this.state.playing) this.pause();
    else this.play();
  }

  stop(): void {
    this.state.playing = false;
    this.state.time = 0;
    this.state.clip = null;
    if (this.mixer) this.mixer.stopAllAction();
    this.action = null;
    this.onLive(null);
    this.onChange();
  }

  seek(time: number): void {
    if (!this.action) return;
    this.state.time = Math.min(Math.max(0, time), this.duration);
    this.apply();
    this.publish();
    this.onChange();
  }

  setSpeed(speed: number): void {
    this.state.speed = speed;
    this.onChange();
  }

  setLoop(loop: boolean): void {
    this.state.loop = loop;
    this.onChange();
  }

  tick(): boolean {
    const now = performance.now();
    const dt = Math.min(0.1, Math.max(0, (now - this.last) / 1000));
    this.last = now;
    if (!this.action || !this.state.playing) return false;
    const d = this.duration;
    let time = this.state.time + dt * this.state.speed;
    if (d <= 0) return false;
    if (time >= d) {
      if (this.state.loop) time %= d;
      else { time = d; this.state.playing = false; }
    }
    this.state.time = time;
    this.apply();
    this.publish();
    this.onChange();
    return this.state.playing;
  }
}
