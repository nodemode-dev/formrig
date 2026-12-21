import type { ShellDeps } from '../shell/deps';
import { q, setClass, setDisabled, setHidden, setText, setTitle } from '../ui/dom';
import { icon } from '../ui/icons';
import { onLanguage, t } from '../ui/i18n';
import { anyDialogOpen } from '../ui/dialogs';
import { Inspector } from './inspector';
import { markerState, RigController } from './rig';
import { RigStrip } from './strip';
import { templateFor } from './limbs/kinds';
import { markerLabel } from './limbs/labels';
import { SkinController } from './skin/controller';
import { ClipStrip } from './pose/clipstrip';
import { ControlsController } from './controls/controller';
import { ControlsPane } from './controls/pane';
import { collectPoseMeshes } from './controls/pose-apply';
import { DriveController } from './drive/controller';
import { DeformPane } from './drive/deform-pane';
import { DriveLive } from './drive/live';
import { mountLipsync } from './lipsync';
import { mountRetarget } from './retarget';
import { mountMotionLib } from './motionlib';
import { mountConvert } from './convert';
import { UnitsCard } from './units';
import { mountGameExport } from './export/game';
import { mountGof } from './gof';
import { mountAi } from './ai';
import { FaceController } from './face/controller';
import { FaceOverlay } from './face/overlay';
import { FacePane } from './face/pane';
import { mountFaceRig } from './face/rig';
import { mountShapes } from './face/shapes';
import { MotionController } from './motion/controller';
import { ExportPane } from './motion/export-pane';
import { SpringLive } from './motion/live';
import { MotionPane } from './motion/pane';
import { Viewport } from './viewport';
import type { DocSummary, RigMode, Tool, ViewMode, WorkspaceHandle } from './types';

export type { WorkspaceHandle } from './types';

interface RailItem { id: string; icon: string; label: string; group: 'tool' | 'view' | 'action' | 'toggle' | 'rig' | 'later'; value?: string }

const RAIL: RailItem[] = [
  { id: 'select', icon: 'select', label: 'Select', group: 'tool', value: 'select' },
  { id: 'orbit', icon: 'orbit', label: 'Orbit', group: 'tool', value: 'orbit' },
  { id: 'frame', icon: 'frame', label: 'Frame (F)', group: 'action' },
  { id: 'shaded', icon: 'shaded', label: 'Shaded (1)', group: 'view', value: 'shaded' },
  { id: 'wire', icon: 'wireframe', label: 'Wireframe (2)', group: 'view', value: 'wire' },
  { id: 'xray', icon: 'xray', label: 'X-ray (3)', group: 'view', value: 'xray' },
  { id: 'skeleton', icon: 'skeleton', label: 'Skeleton (Shift+S)', group: 'toggle' },
  { id: 'markers', icon: 'markers', label: 'Markers', group: 'rig', value: 'markers' },
  { id: 'paint', icon: 'paint', label: 'Paint weights', group: 'rig', value: 'paint' },
  { id: 'pose', icon: 'pose', label: 'Pose controls', group: 'rig', value: 'pose' },
];

function railHtml(): string {
  const cells = RAIL.map((r) => `<button type="button" class="frg-ws-btn" data-id="${r.id}" data-group="${r.group}" aria-label="${r.label}"${r.group === 'later' ? ' disabled' : ''}>${icon(r.icon, 18)}</button>`);
  return cells.slice(0, 3).join('') + '<span class="frg-ws-sep"></span>' + cells.slice(3, 7).join('') + '<span class="frg-ws-sep"></span>' + cells.slice(7).join('');
}

export function mountWorkspace(host: HTMLElement, deps: ShellDeps): WorkspaceHandle {
  host.classList.add('frg-ws');
  host.insertAdjacentHTML('beforeend',
    `<nav class="frg-ws-rail" aria-label="Tools">${railHtml()}</nav>` +
    '<div class="frg-ws-main"><div class="frg-ws-strip" aria-label="Rig workflow"></div>' +
    '<div class="frg-ws-view"><canvas class="frg-ws-canvas" data-tool="select" data-rig="view"></canvas>' +
    '<div class="frg-ws-tip" hidden></div>' +
    '<div class="frg-ws-fail" hidden></div>' +
    `<div class="frg-ws-empty" hidden><div class="frg-ws-card"><div class="frg-ws-card-title"></div><div class="frg-ws-card-sub"></div><div class="frg-ws-card-actions">` +
    `<button type="button" class="frg-ws-cta" data-cmd="file.import">${icon('import', 14)}<span></span></button>` +
    `<button type="button" class="frg-ws-ghost" data-cmd="file.open">${icon('folderOpen', 14)}<span></span></button>` +
    '</div></div></div></div></div>' +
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

  const rig = new RigController(deps);
  const skin = new SkinController(deps, rig);
  const controls = new ControlsController(deps, rig);
  const motion = new MotionController(deps, rig);
  let clipStrip: ClipStrip | null = null;
  let driveLive: DriveLive | null = null;
  const drive = new DriveController(deps, skin, () => (clipStrip && clipStrip.player.active ? clipStrip.player.index : -1));
  const viewport = new Viewport(canvas, view, {
    onPick: (i) => setSelection(i, true),
    onMarkerPick: (id) => rig.setActive(id),
    onMarkerMove: (id, p) => { void rig.placeMarker(id, p); },
    onPlace: (p) => { if (rig.active) void rig.placeMarker(rig.active, p); },
    onJointMove: (i, p) => { void rig.moveJoint(i, p, rig.mirror); },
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
  }, rig, skin, (pane) => { new DeformPane(pane, drive); }, (pane) => { new ControlsPane(pane, controls); new MotionPane(pane, motion); });
  new RigStrip(q(host, '.frg-ws-strip'), rig, { onCheck: () => inspector.showTab('Check'), onBind: () => inspector.showTab('Skin'), onControls: () => rig.setMode(rig.mode === 'pose' ? 'view' : 'pose') });
  viewport.modelHook = (root, parser) => { skin.surface.attach(root, parser); collectPoseMeshes(root, parser); };
  skin.attachHost(viewport.paintHost(), (i) => setSelection(i, false));
  skin.maskHook = () => { void viewport.refreshBlendMask(); };
  selectCbs.push((i) => skin.followSelection(i));
  clipStrip = new ClipStrip(q(host, '.frg-ws-main'), viewport, canvas, deps);
  controls.attach(viewport.poseHost(), viewport, () => clipStrip?.player ?? null);
  const prevModel = viewport.onModel;
  viewport.onModel = (root, clips, joints) => { prevModel?.(root, clips, joints); controls.onModel(root, joints); };
  const prevFrame = viewport.onFrame;
  viewport.onFrame = () => { const animating = prevFrame?.() ?? false; return controls.onFrame() || animating; };
  driveLive = new DriveLive(deps, drive, clipStrip.player, viewport);
  const lipsync = mountLipsync(q(host, '.frg-ws-main'), inspector.pane('Face'), deps, clipStrip, () => viewport.redraw());
  const retarget = mountRetarget(q(host, '.frg-ws-main'), deps, clipStrip, viewport);
  const motionLib = mountMotionLib(q(host, '.frg-ws-main'), deps, clipStrip, viewport);
  const convert = mountConvert(inspector.pane('Check'), inspector.pane('Skeleton'), deps, (i) => setSelection(i, false));
  const units = new UnitsCard(q(inspector.pane('Check'), '[data-host="units"]'), deps);
  const ai = mountAi(inspector.pane('Skeleton'), deps, () => inspector.showTab('Skin'));
  const face = new FaceController(deps, rig);
  const faceOverlay = new FaceOverlay(viewport.poseHost(), face, viewport.paintHost().frameSphere);
  face.frameHook = () => faceOverlay.frameHead();
  new FacePane(q(inspector.pane('Face'), '[data-host="face-setup"]'), face);
  mountShapes(q(inspector.pane('Face'), '[data-host="face-shapes"]'), deps, viewport, rig, () => { if (rig.mode !== 'view') rig.setMode('view'); });
  mountFaceRig(q(inspector.pane('Face'), '[data-host="face-rig"]'), deps, rig, clipStrip, () => viewport.redraw());
  const faceModel = viewport.onModel;
  viewport.onModel = (root, clips, joints) => { faceModel?.(root, clips, joints); faceOverlay.onModel(root); };
  const faceFrame = viewport.onFrame;
  viewport.onFrame = () => { const animating = faceFrame?.() ?? false; faceOverlay.onFrame(); return animating; };

  new SpringLive(deps, motion, clipStrip.player, viewport, () => rig.mode, view);
  const exportPane = new ExportPane(inspector.pane('Export'), deps, rig);
  const gof = mountGof(q(inspector.pane('Export'), '.frg-ws-gof-host'), deps, () => inspector.showTab('Export'));
  mountGameExport(q(inspector.pane('Export'), '[data-host="game-export"]'), deps, rig);

  let lastMode: RigMode = 'view';
  const syncRig = (): void => {
    if (rig.mode !== lastMode) { lastMode = rig.mode; viewport.setRigMode(rig.mode); }
    viewport.setMarkers(rig.markers.map((m) => {
      const s = markerState(m);
      return { id: m.id, label: markerLabel(m), state: s === 'skipped' ? 'optional' : s, position: s === 'skipped' ? null : m.position, active: m.id === rig.active };
    }));
    deps.status.setStage(rig.hasMesh ? rig.stage : null);
    paintRail();
  };
  rig.onChange(syncRig);

  const paintRail = (): void => {
    for (const [id, b] of buttons) {
      const item = RAIL.find((r) => r.id === id);
      if (!item) continue;
      const on = item.group === 'tool' ? item.value === tool : item.group === 'view' ? item.value === mode : item.group === 'rig' ? item.value === rig.mode : id === 'skeleton' ? skeletonOn : false;
      setClass(b, 'is-on', on);
      b.setAttribute('aria-pressed', item.group === 'action' || item.group === 'later' ? 'false' : on ? 'true' : 'false');
      const blocked = (item.value === 'paint' || item.value === 'pose') && rig.hasMesh && rig.stage !== 'bound';
      if (item.group === 'rig') setDisabled(b, !rig.hasMesh || blocked);
      setTitle(b, item.group === 'later' ? `${t(item.label)}: ${t('Arrives in a later version')}` : blocked ? `${t(item.label)}: ${t('Bind the skin first')}` : t(item.label));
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
    setRigMode: (m) => rig.setMode(m),
    rigMode: () => rig.mode,
    canPaint: () => rig.stage === 'bound',
    applyTemplate: (kind, face, extra) => rig.template(templateFor(kind, { ...extra, face })),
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
    else if (item.group === 'rig') rig.setMode(rig.mode === item.value ? 'view' : (item.value as RigMode));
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
      const [glb, summary] = await Promise.all([deps.engine.fetchGlb(), deps.engine.call<DocSummary>('doc.summary'), skin.prefetch()]);
      if (mine !== ticket) return;
      const hasDoc = glb !== null;
      const key = hasDoc ? `${summary.path ?? ''}|${summary.name}|${summary.source_format ?? ''}` : '';
      const frame = reframe || key !== identity;
      identity = key;
      await viewport.swap(glb ? glb.bytes : null, hasDoc ? summary : null, frame);
      if (mine !== ticket) return;
      loaded = glb ? glb.epoch : epoch;
      inspector.setSummary(hasDoc ? summary : null);
      rig.setSummary(hasDoc ? summary : null);
      skin.setSummary(hasDoc ? summary : null);
      drive.setSummary(hasDoc ? summary : null);
      controls.setSummary(hasDoc ? summary : null);
      lipsync.setSummary(hasDoc ? summary : null);
      retarget.setSummary(hasDoc ? summary : null);
      motionLib.setSummary(hasDoc ? summary : null);
      convert.setSummary(hasDoc ? summary : null);
      units.setSummary(hasDoc ? summary : null);
      ai.setSummary(hasDoc ? summary : null);
      motion.setSummary(hasDoc ? summary : null);
      exportPane.setSummaryName(hasDoc ? summary.name : null);
      gof.setSummary(hasDoc ? summary : null);
      face.setSummary(hasDoc ? summary : null);
      void rig.runCheck();
      if (selected !== null && !(summary.skeleton?.joints[selected])) setSelection(null, false);
      setHidden(empty, hasDoc);
    } catch (err) {
      if (mine === ticket) deps.toast(err instanceof Error ? err.message : String(err), 'error');
    }
  };

  deps.engine.onEngineChanged((e) => { void refresh(false, e.epoch, /^file\.(new|import|open)$/.test(e.name) || e.name === 'file_new' || e.name === 'file_import' || e.name === 'file_open'); });
  document.addEventListener('keydown', (e) => {
    if (rig.mode !== 'markers' || e.defaultPrevented || anyDialogOpen() || e.ctrlKey || e.metaKey || e.altKey) return;
    const tag = (e.target as HTMLElement | null)?.tagName;
    if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') return;
    if (e.key === 'Tab') { e.preventDefault(); rig.step(e.shiftKey ? -1 : 1); }
    else if (e.key.toLowerCase() === 'm' && !e.shiftKey) { e.preventDefault(); rig.toggleMirror(); }
  });
  paintText();
  onLanguage(paintText);
  void refresh(true, 0, true);
  return handle;
}
