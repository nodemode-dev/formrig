import './received.css';
import { q, setClass, setDisabled, setText, setTitle, setValue } from '../../ui/dom';
import { onLanguage, t, tn } from '../../ui/i18n';
import { applyLabels } from '../skin/labels';
import type { GofController } from './controller';
import type { ReturnReport, Returned } from './returns';

const ROWS = ['Vertices matched', 'Rows edited', 'Size of change', 'Joints touched', 'Joint changes', 'Shapes changed', 'Fitted to'] as const;
const STATUS_LABEL: Record<string, string> = { new: 'New', inspected: 'Reviewed', applied: 'Applied', dismissed: 'Ignored' };
const MATCH_LABEL: Record<string, string> = { index: 'by vertex number', position: 'by position' };

const appName = (r: Returned): string => (r.app === 'unreal' ? 'Unreal' : r.app === 'unity' ? 'Unity' : r.app || t('Another app'));

function when(sent: number): string {
  if (!sent) return '';
  const s = Date.now() / 1000 - sent;
  if (s < 60) return t('Just now');
  if (s < 3600) return `${Math.round(s / 60)} ${t('min ago')}`;
  if (s < 86400) return `${Math.round(s / 3600)} ${t('h ago')}`;
  return `${Math.round(s / 86400)} ${t('d ago')}`;
}

const count = (n: number): string => n.toLocaleString();

export class ReceivedCard {
  private readonly pick: HTMLSelectElement;
  private readonly badge: HTMLElement;
  private readonly from: HTMLElement;
  private readonly cells: HTMLElement[];
  private readonly review: HTMLButtonElement;
  private readonly apply: HTMLButtonElement;
  private readonly ignore: HTMLButtonElement;
  private readonly shapes: HTMLButtonElement;
  private readonly note: HTMLElement;
  private pickKey = '';

  constructor(host: HTMLElement, private readonly gof: GofController) {
    host.insertAdjacentHTML('beforeend',
      '<div class="frg-ws-ret">' +
      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="Received edits"></span><span class="frg-ws-ret-badge"></span></div>' +
      '<div class="frg-ws-block frg-ws-ret-card">' +
      '<div class="frg-ws-kv"><span class="frg-ws-k" data-t="From"></span><select class="cv-input frg-ws-sel frg-ws-ret-pick" data-native aria-label="From"></select></div>' +
      '<div class="frg-ws-ret-from"></div>' +
      ROWS.map((k) => `<div class="frg-ws-kv frg-ws-ret-kv"><span class="frg-ws-k" data-t="${k}"></span><span class="frg-ws-v frg-ws-ret-v"></span></div>`).join('') +
      '<div class="frg-ws-kv"><span class="frg-ws-k" data-t="Take changed shapes"></span><button type="button" class="frg-ws-toggle" data-ret="shapes" aria-pressed="false"><span></span></button></div>' +
      '<div class="frg-ws-pair"><button type="button" class="frg-ws-act" data-ret="review"><span data-t="Review again"></span></button><button type="button" class="frg-ws-act is-primary" data-ret="apply"><span data-t="Apply edits"></span></button><button type="button" class="frg-ws-act" data-ret="ignore"><span data-t="Ignore"></span></button></div>' +
      '<div class="frg-ws-note frg-ws-ret-note"></div>' +
      '</div>' +
      '</div>');
    const root = q(host, '.frg-ws-ret');
    this.pick = q(root, '.frg-ws-ret-pick');
    this.badge = q(root, '.frg-ws-ret-badge');
    this.from = q(root, '.frg-ws-ret-from');
    this.cells = Array.from(root.querySelectorAll<HTMLElement>('.frg-ws-ret-v'));
    this.review = q(root, '[data-ret="review"]');
    this.apply = q(root, '[data-ret="apply"]');
    this.ignore = q(root, '[data-ret="ignore"]');
    this.shapes = q(root, '[data-ret="shapes"]');
    this.note = q(root, '.frg-ws-ret-note');
    this.pick.addEventListener('change', () => gof.pick(this.pick.value));
    this.review.addEventListener('click', () => gof.inspectCurrent(true));
    this.apply.addEventListener('click', () => { void gof.applyCurrent(); });
    this.ignore.addEventListener('click', () => { void gof.dismissCurrent(); });
    this.shapes.addEventListener('click', () => gof.setShapes(!gof.takeShapes));
    gof.onChange(() => this.paint());
    onLanguage(() => { applyLabels(root); this.pickKey = ''; this.paint(); });
    applyLabels(root);
    this.paint();
  }

  private lines(rep: ReturnReport | undefined): string[] {
    if (!rep) return ROWS.map(() => '-');
    const touched = rep.touched.slice(0, 2).map((x) => x.joint.replace(/^[^:]+:/, '')).join(', ');
    const more = rep.touched.length > 2 ? ` +${rep.touched.length - 2}` : '';
    const joints = [
      rep.added.length ? `${t('added')} ${rep.added.length}` : '',
      rep.renamed ? `${t('renamed')} ${rep.renamed}` : '',
      rep.removed.length ? `${t('removed')} ${rep.removed.length}` : '',
    ].filter(Boolean).join(' · ');
    const fit = [rep.scale !== null ? `${t('scale')} ${Number(rep.scale.toPrecision(4))}` : '', rep.mirrored ? t('mirrored') : ''].filter(Boolean).join(' · ');
    const by = MATCH_LABEL[rep.matchedBy];
    return [
      rep.verticesReturned ? `${count(rep.verticesMatched)} ${t('of')} ${count(rep.verticesReturned)}${by ? ` · ${t(by)}` : ''}` : '-',
      `${count(rep.editedTotal)} ${t('of')} ${count(rep.compared)}`,
      rep.histogram.map(count).join(' · '),
      rep.touched.length ? `${touched}${more}` : '0',
      joints || '0',
      `${rep.shapesChanged.length} ${t('of')} ${rep.shapesMatched}`,
      fit || '-',
    ];
  }

  private paint(): void {
    const g = this.gof;
    const list = g.returns();
    const cur = g.currentReturn();
    const rep = cur ? g.reports.get(cur.manifest) : undefined;
    const key = list.map((r) => `${r.manifest}:${r.file}:${r.app}`).join('|');
    if (key !== this.pickKey) {
      this.pickKey = key;
      this.pick.textContent = '';
      for (const r of list) this.pick.add(new Option(`${appName(r)} · ${r.file || r.manifest}`, r.manifest));
      if (!list.length) this.pick.add(new Option(t('Nothing received yet'), ''));
    }
    setValue(this.pick, cur?.manifest ?? '');
    setDisabled(this.pick, list.length < 2);
    setText(this.badge, cur ? t(STATUS_LABEL[cur.status] ?? cur.status) : '');
    setClass(this.badge, 'is-found', cur?.status === 'applied');
    setText(this.from, cur ? [appName(cur), cur.file, when(cur.sent)].filter(Boolean).join(' · ') : t('Edits sent back from Unity or Unreal appear here'));
    setTitle(this.from, cur?.file ?? '');
    this.lines(rep).forEach((s, i) => { setText(this.cells[i] ?? null, s); if (i !== 3 && i !== 5) setTitle(this.cells[i] ?? null, s); });
    setTitle(this.cells[3] as HTMLElement, rep?.touched.map((x) => `${x.joint}: ${tn(x.rows, '{n} row', '{n} rows')}`).join('\n') ?? '');
    setTitle(this.cells[5] as HTMLElement, rep?.shapesChanged.map((x) => x.name).join('\n') ?? '');
    const busy = g.returnBusy !== '';
    const applied = cur?.status === 'applied';
    const nothing = !!rep && rep.linedUp && rep.editedTotal === 0 && rep.shapesChanged.length === 0;
    setDisabled(this.review, busy || !cur);
    setDisabled(this.apply, busy || !cur || !rep || applied || nothing);
    setDisabled(this.ignore, busy || !cur);
    setClass(this.shapes, 'is-on', g.takeShapes);
    this.shapes.setAttribute('aria-pressed', g.takeShapes ? 'true' : 'false');
    setText(q(this.shapes, 'span'), g.takeShapes ? t('On') : t('Off'));
    setDisabled(this.shapes, busy || !rep || rep.shapesChanged.length === 0 || applied);
    setText(q(this.apply, 'span'), rep && !rep.linedUp ? t('Apply by transfer') : t('Apply edits'));
    const lines: string[] = [];
    if (g.returnError) lines.push(g.returnError);
    else if (busy) lines.push(g.returnBusy === 'apply' ? t('Applying') : g.returnBusy === 'inspect' ? t('Reading the returned file') : '');
    else if (g.returnDone) lines.push(g.returnDone);
    else if (rep) {
      if (!rep.linedUp) lines.push(rep.reason || t('The returned mesh does not line up with this one. Weights will be moved over by closest point.'));
      if (rep.sameDocument === false) lines.push(t('This file was sent from a different model'));
      if (rep.alsoEditedHere > 0) lines.push(tn(rep.alsoEditedHere, '{n} row was also changed here', '{n} rows were also changed here'));
      if (rep.twinsFollowing > 0) lines.push(tn(rep.twinsFollowing, '{n} vertex on a hard edge follows an edited vertex', '{n} vertices on a hard edge follow an edited vertex'));
      if (rep.overLimit > 0) lines.push(tn(rep.overLimit, '{n} row has more influences than the engine keeps', '{n} rows have more influences than the engine keeps'));
      lines.push(...rep.warnings);
    }
    setText(this.note, lines.slice(0, 3).join('\n'));
    setClass(this.note, 'is-error', !!g.returnError);
  }
}
