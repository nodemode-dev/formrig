import type { ShellDeps } from '../shell/deps';
import { q, setClass, setHidden, setText, setTitle } from '../ui/dom';
import { icon } from '../ui/icons';
import { onLanguage, t } from '../ui/i18n';
import { Inspector } from './inspector';
import { Viewport } from './viewport';
import type { DocSummary, Tool, ViewMode, WorkspaceHandle } from './types';

export type { WorkspaceHandle } from './types';

interface RailItem { id: string; icon: string; label: string; group: 'tool' | 'view' | 'action' | 'toggle' | 'later'; value?: string }

const RAIL: RailItem[] = [
  { id: 'select', icon: 'select', label: 'Select', group: 'tool', value: 'select' },
  { id: 'orbit', icon: 'orbit', label: 'Orbit', group: 'tool', value: 'orbit' },
  { id: 'frame', icon: 'frame', label: 'Frame (F)', group: 'action' },
  { id: 'shaded', icon: 'shaded', label: 'Shaded (1)', group: 'view', value: 'shaded' },
  { id: 'wire', icon: 'wireframe', label: 'Wireframe (2)', group: 'view', value: 'wire' },
  { id: 'xray', icon: 'xray', label: 'X-ray (3)', group: 'view', value: 'xray' },
  { id: 'skeleton', icon: 'skeleton', label: 'Skeleton (Shift+S)', group: 'toggle' },
  { id: 'markers', icon: 'markers', label: 'Markers', group: 'later' },
  { id: 'paint', icon: 'paint', label: 'Paint weights', group: 'later' },
];

function railHtml(): string {
  const cells = RAIL.map((r) => `<button type="button" class="frg-ws-btn" data-id="${r.id}" data-group="${r.group}" aria-label="${r.label}"${r.group === 'later' ? ' disabled' : ''}>${icon(r.icon, 18)}</button>`);
  return cells.slice(0, 3).join('') + '<span class="frg-ws-sep"></span>' + cells.slice(3, 7).join('') + '<span class="frg-ws-sep"></span>' + cells.slice(7).join('');
}

export function mountWorkspace(host: HTMLElement, deps: ShellDeps): WorkspaceHandle {
  host.classList.add('frg-ws');
  host.insertAdjacentHTML('beforeend',
    `<nav class="frg-ws-rail" aria-label="Tools">${railHtml()}</nav>` +
    '<div class="frg-ws-view"><canvas class="frg-ws-canvas" data-tool="select"></canvas>' +
    '<div class="frg-ws-tip" hidden></div>' +
    '<div class="frg-ws-fail" hidden></div>' +
    `<div class="frg-ws-empty" hidden><div class="frg-ws-card"><div class="frg-ws-card-title"></div><div class="frg-ws-card-sub"></div><div class="frg-ws-card-actions">` +
    `<button type="button" class="frg-ws-cta" data-cmd="file.import">${icon('import', 14)}<span></span></button>` +
    `<button type="button" class="frg-ws-ghost" data-cmd="file.open">${icon('folderOpen', 14)}<span></span></button>` +
    '</div></div></div></div>' +
    '<aside class="frg-ws-inspector"></aside>');

  const view = q(host, '.frg-ws-view');
  const canvas = q<HTMLCanvasElement>(host, '.frg-ws-canvas');
  const tip = q(host, '.frg-ws-tip');
  const fail = q(host, '.frg-ws-fail');
  const empty = q(host, '.frg-ws-empty');
  const buttons = new Map<string, HTMLButtonElement>();
  host.querySelectorAll<HTMLButtonElement>('.frg-ws-btn').forEach((b) => buttons.set(b.dataset.id ?? '', b));

  const selectCbs: Array<(i: number | null) => void> = [];
  let selected: number | null = null;
  let mode: ViewMode = 'shaded';
  let tool: Tool = 'select';
  let skeletonOn = true;

  const setSelection = (index: number | null, fromViewport: boolean): void => {
    if (index === selected) return;
    selected = index;
    viewport.setSelected(index);
    inspector.setSelected(index, fromViewport);
    for (const cb of selectCbs) cb(index);
  };

  const viewport = new Viewport(canvas, view, {
    onPick: (i) => setSelection(i, true),
    onHover: (i, x, y) => {
      if (i === null) { setHidden(tip, true); return; }
      setText(tip, viewport.jointName(i));
      tip.style.transform = `translate(${Math.round(x + 14)}px, ${Math.round(y + 14)}px)`;
      setHidden(tip, false);
    },
    onFail: (m) => { setText(fail, `${t('3D view unavailable')}: ${m}`); setHidden(fail, false); },
  });
  const inspector = new Inspector(q(host, '.frg-ws-inspector'), {
    onSelect: (i) => setSelection(i, false),
    onHover: (i) => viewport.setHoverFromList(i),
  });

  const paintRail = (): void => {
    for (const [id, b] of buttons) {
      const item = RAIL.find((r) => r.id === id);
      if (!item) continue;
      const on = item.group === 'tool' ? item.value === tool : item.group === 'view' ? item.value === mode : id === 'skeleton' ? skeletonOn : false;
      setClass(b, 'is-on', on);
      b.setAttribute('aria-pressed', item.group === 'action' || item.group === 'later' ? 'false' : on ? 'true' : 'false');
      setTitle(b, item.group === 'later' ? `${t(item.label)}: ${t('Arrives in a later version')}` : t(item.label));
    }
  };

  const paintText = (): void => {
    setText(q(empty, '.frg-ws-card-title'), t('Import a character to begin'));
    setText(q(empty, '.frg-ws-card-sub'), t('glTF, GLB, FBX and VRM characters with a skeleton work best'));
    setText(q(empty, '[data-cmd="file.import"] span'), t('Import'));
    setText(q(empty, '[data-cmd="file.open"] span'), t('Open'));
    paintRail();
  };

  const handle: WorkspaceHandle = {
    frame: () => viewport.frame(),
    setView(next) {
      mode = next;
      viewport.setView(next);
      paintRail();
    },
    toggleSkeleton() {
      skeletonOn = !skeletonOn;
      viewport.setSkeleton(skeletonOn);
      paintRail();
      return skeletonOn;
    },
    selectJoint: (i) => setSelection(i, true),
    onSelect: (cb) => { selectCbs.push(cb); },
  };

  host.querySelector('.frg-ws-rail')?.addEventListener('click', (e) => {
    const b = (e.target as HTMLElement).closest<HTMLButtonElement>('.frg-ws-btn');
    const item = b ? RAIL.find((r) => r.id === b.dataset.id) : undefined;
    if (!b || !item || b.disabled) return;
    if (item.group === 'tool') { tool = item.value as Tool; viewport.setTool(tool); paintRail(); }
    else if (item.group === 'view') handle.setView(item.value as ViewMode);
    else if (item.id === 'frame') handle.frame();
    else if (item.id === 'skeleton') handle.toggleSkeleton();
  });
  empty.addEventListener('click', (e) => {
    const b = (e.target as HTMLElement).closest<HTMLElement>('[data-cmd]');
    if (b?.dataset.cmd) deps.commands.run(b.dataset.cmd);
  });

  let loaded = -1;
  let identity = '';
  let ticket = 0;
  const refresh = async (force: boolean, epoch: number, reframe: boolean): Promise<void> => {
    if (!force && epoch <= loaded) return;
    const mine = ++ticket;
    try {
      const [glb, summary] = await Promise.all([deps.engine.fetchGlb(), deps.engine.call<DocSummary>('doc.summary')]);
      if (mine !== ticket) return;
      const hasDoc = glb !== null;
      const key = hasDoc ? `${summary.path ?? ''}|${summary.name}|${summary.source_format ?? ''}` : '';
      const frame = reframe || key !== identity;
      identity = key;
      await viewport.swap(glb ? glb.bytes : null, hasDoc ? summary : null, frame);
      if (mine !== ticket) return;
      loaded = glb ? glb.epoch : epoch;
      inspector.setSummary(hasDoc ? summary : null);
      if (selected !== null && !(summary.skeleton?.joints[selected])) setSelection(null, false);
      setHidden(empty, hasDoc);
    } catch (err) {
      if (mine === ticket) deps.toast(err instanceof Error ? err.message : String(err), 'error');
    }
  };

  deps.engine.onEngineChanged((e) => { void refresh(false, e.epoch, /^file\.(new|import|open)$/.test(e.name) || e.name === 'file_new' || e.name === 'file_import' || e.name === 'file_open'); });
  paintText();
  onLanguage(paintText);
  void refresh(true, 0, true);
  return handle;
}
