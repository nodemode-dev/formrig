import { pendingClass, q, setClass, setText, setTitle, type Disposer } from '../ui/dom';
import { icon } from '../ui/icons';
import { onLanguage, t } from '../ui/i18n';
import type { Link } from '../engine/service';
import { JobsList, type Job } from './jobs-list';

const SERVICE_NOTE = 'The engine is not running. Start it with ./formrig';
const count = (n: number): string => n.toLocaleString('en-US');

export class StatusBar {
  private readonly engine: HTMLElement;
  private readonly gpu: HTMLElement;
  private readonly doc: HTMLElement;
  private readonly joints: HTMLElement;
  private readonly tris: HTMLElement;
  private readonly stage: HTMLElement;
  private readonly selected: HTMLElement;
  private readonly hint: HTMLElement;
  private readonly busy: HTMLButtonElement;
  private readonly list: JobsList;
  private readonly running = new Map<number, Job>();
  private hintTimer = 0;
  private nextJob = 1;
  private version = '';
  private link: Link = 'connecting';
  private gpuName = '';
  private docName: string | null = null;
  private jointCount: number | null = null;
  private triCount: number | null = null;
  private pick: string | null = null;
  private stageName: string | null = null;

  constructor(root: HTMLElement) {
    root.insertAdjacentHTML('beforeend',
      '<span class="cv-st-engine"></span><span class="cv-st-gpu"></span>' +
      '<span class="cv-st-doc"></span><span class="cv-st-joints"></span><span class="cv-st-tris"></span><span class="cv-st-stage"></span><span class="cv-st-sel"></span>' +
      '<span class="cv-st-hint"></span>' +
      `<button class="cv-st-busy" type="button" title="Jobs" aria-label="Jobs">${icon('loading', 12)}<span class="cv-st-busy-text"></span></button>`);
    this.engine = q(root, '.cv-st-engine');
    this.gpu = q(root, '.cv-st-gpu');
    this.doc = q(root, '.cv-st-doc');
    this.joints = q(root, '.cv-st-joints');
    this.tris = q(root, '.cv-st-tris');
    this.selected = q(root, '.cv-st-sel');
    this.stage = q(root, '.cv-st-stage');
    this.hint = q(root, '.cv-st-hint');
    this.busy = q(root, '.cv-st-busy');
    this.list = new JobsList(this.busy);
    this.busy.addEventListener('click', () => this.list.toggle());
    this.paintAll();
    onLanguage(() => this.paintAll());
  }

  get jobs(): JobsList { return this.list; }

  setEngine(link: Link, version = this.version): void {
    this.link = link;
    this.version = version || this.version;
    this.paintEngine();
  }

  setGpu(name: string): void { this.gpuName = name; this.paintGpu(); }

  setDocument(name: string | null): void { this.docName = name; this.paintDoc(); }

  setCounts(joints: number | null, triangles: number | null): void {
    this.jointCount = joints;
    this.triCount = triangles;
    this.paintCounts();
  }

  setSelected(name: string | null): void { this.pick = name; this.paintSelected(); }

  setStage(stage: string | null): void { this.stageName = stage; this.paintStage(); }

  setHint(text: string, error = false): void {
    window.clearTimeout(this.hintTimer);
    setText(this.hint, text.split(' · ').map(t).join(' · '));
    setClass(this.hint, 'is-error', error);
    if (error && text) this.hintTimer = window.setTimeout(() => this.setHint(''), 6000);
  }

  working(label: string): Disposer {
    const id = this.nextJob++;
    this.running.set(id, { id, name: label });
    this.list.set([...this.running.values()]);
    setText(q(this.busy, '.cv-st-busy-text'), t(label));
    const end = pendingClass(this.busy);
    return () => {
      this.running.delete(id);
      this.list.set([...this.running.values()]);
      end();
    };
  }

  private paintAll(): void {
    this.paintEngine();
    this.paintGpu();
    this.paintDoc();
    this.paintCounts();
    this.paintSelected();
    this.paintStage();
  }

  private paintStage(): void {
    const names: Record<string, string> = { none: 'Check', markers: 'Markers', skeleton: 'Skeleton', bound: 'Bind' };
    setText(this.stage, this.stageName === null ? '' : `${t('Stage')}: ${t(names[this.stageName] ?? this.stageName)}`);
  }

  private paintEngine(): void {
    const up = this.link === 'up';
    setText(this.engine, up ? `${t('Engine')} ${this.version}${'__TAURI_INTERNALS__' in window ? ' · desktop' : ''}`.trim() : this.link === 'connecting' ? t('Engine starting') : t('Engine offline'));
    setClass(this.engine, 'is-down', this.link === 'down');
    setTitle(this.engine, up ? '' : t(SERVICE_NOTE));
  }

  private paintGpu(): void { setText(this.gpu, this.gpuName ? `${t('GPU')}: ${this.gpuName}` : ''); }

  private paintDoc(): void { setText(this.doc, this.docName === null ? t('No document') : this.docName); }

  private paintCounts(): void {
    setText(this.joints, this.jointCount === null ? '' : `${t('Joints')}: ${count(this.jointCount)}`);
    setText(this.tris, this.triCount === null ? '' : `${t('Triangles')}: ${count(this.triCount)}`);
  }

  private paintSelected(): void { setText(this.selected, this.pick === null ? '' : `${t('Selected')}: ${this.pick}`); }
}
