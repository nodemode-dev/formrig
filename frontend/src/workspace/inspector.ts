import { el, patchList, q, setClass, setDisabled, setHidden, setStyleVar, setText } from '../ui/dom';
import { icon } from '../ui/icons';
import { promptName } from '../ui/dialogs';
import { t, onLanguage } from '../ui/i18n';
import { CheckPane, MarkersPane } from './panes';
import type { SkinController } from './skin/controller';
import { SkinPane } from './skin/skin-pane';
import type { RigController, RollMode } from './rig';
import { jointPosition, type DocSummary, type JointInfo } from './types';

export interface InspectorEvents {
  onSelect(index: number | null): void;
  onHover(index: number | null): void;
}

const TABS = ['Check', 'Skeleton', 'Skin', 'Controls', 'Face', 'Export'] as const;
const ROLLS: Array<{ id: RollMode; label: string }> = [{ id: 'auto', label: 'Auto' }, { id: 'world_up', label: 'World up' }, { id: 'plane', label: 'Plane' }];
type TabId = (typeof TABS)[number];
const TAB_KEY = 'formrig.workspace.tab';

interface Row { joint: JointInfo; depth: number; hasChildren: boolean }

function fmt(n: number): string {
  return n.toLocaleString();
}

function pos(j: JointInfo): string {
  return jointPosition(j).map((v) => v.toFixed(3)).join(', ');
}

export class Inspector {
  private readonly tabs = new Map<TabId, HTMLButtonElement>();
  private readonly panes = new Map<TabId, HTMLElement>();
  private readonly tree: HTMLElement;
  private readonly filter: HTMLInputElement;
  private readonly emptyNote: HTMLElement;
  private readonly sum: Record<string, HTMLElement> = {};
  private readonly info: Record<string, HTMLElement> = {};
  private readonly infoBox: HTMLElement;
  private rows: Row[] = [];
  private children = new Map<number, number[]>();
  private collapsed = new Set<number>();
  private selected: number | null = null;
  private query = '';
  private tab: TabId = 'Check';
  private readonly subMarkers: HTMLElement;
  private readonly subJoints: HTMLElement;
  private readonly tools = new Map<string, HTMLButtonElement>();
  private readonly rolls = new Map<RollMode, HTMLButtonElement>();
  private dragIndex: number | null = null;
  private lastMode = 'view';

  constructor(root: HTMLElement, private readonly events: InspectorEvents, private readonly rig: RigController, skin: SkinController, deform?: (host: HTMLElement) => void, controls?: (host: HTMLElement) => void) {
    const toolBtn = (id: string): string => `<button type="button" class="frg-ws-mini" data-tool="${id}"></button>`;
    root.insertAdjacentHTML('beforeend',
      '<div class="frg-ws-tabs" role="tablist"></div>' +
      '<div class="frg-ws-panes">' +
      '<section class="frg-ws-pane" data-pane="Check"><div data-host="convert-card"></div></section>' +
      '<section class="frg-ws-pane" data-pane="Skeleton" hidden>' +
      '<div class="frg-ws-sub frg-ws-sub-markers" hidden></div>' +
      '<div class="frg-ws-sub frg-ws-sub-joints">' +
      '<div class="frg-ws-block frg-ws-sum"></div>' +
      `<div class="frg-ws-filter">${icon('search', 14)}<input type="text" class="frg-ws-filter-input" spellcheck="false" autocomplete="off"></div>` +
      '<div class="frg-ws-tree" role="tree"></div>' +
      '<div class="frg-ws-note frg-ws-tree-empty"></div>' +
      `<div class="frg-ws-actions frg-ws-tools">${['add', 'rename', 'remove', 'mirror-left', 'mirror-right', 'roll'].map(toolBtn).join('')}</div>` +
      `<div class="frg-ws-seg frg-ws-rolls">${ROLLS.map((r) => `<button type="button" class="frg-ws-segbtn" data-roll="${r.id}"></button>`).join('')}</div>` +
      '<div class="frg-ws-block frg-ws-info"></div>' +
      '<div data-host="convert-map"></div>' +
      '<div data-host="ai-models"></div>' +
      '</div></section>' +
      '<section class="frg-ws-pane frg-ws-skin" data-pane="Skin" hidden></section>' +
      '<section class="frg-ws-pane frg-ws-skin" data-pane="Controls" hidden></section>' +
      '<section class="frg-ws-pane frg-ws-skin" data-pane="Face" hidden><div data-host="face-setup"></div><div data-host="face-shapes"></div><div data-host="face-rig"></div><div data-host="face-lipsync"></div></section>' +
      '<section class="frg-ws-pane frg-ws-skin" data-pane="Export" hidden></section>' +
      '</div>');
    this.subMarkers = q(root, '.frg-ws-sub-markers');
    this.subJoints = q(root, '.frg-ws-sub-joints');
    new CheckPane(q(root, '[data-pane="Check"]'), rig);
    new SkinPane(q(root, '[data-pane="Skin"]'), skin);
    deform?.(q(root, '[data-pane="Skin"]'));
    controls?.(q(root, '[data-pane="Controls"]'));
    new MarkersPane(this.subMarkers, rig);
    root.querySelectorAll<HTMLButtonElement>('[data-tool]').forEach((b) => this.tools.set(b.dataset.tool ?? '', b));
    root.querySelectorAll<HTMLButtonElement>('[data-roll]').forEach((b) => this.rolls.set(b.dataset.roll as RollMode, b));
    const bar = q(root, '.frg-ws-tabs');
    for (const id of TABS) {
      const b = el<HTMLButtonElement>(`<button type="button" class="frg-ws-tab" role="tab" data-tab="${id}"></button>`);
      b.addEventListener('click', () => this.setTab(id));
      bar.appendChild(b);
      this.tabs.set(id, b);
      this.panes.set(id, q(root, `[data-pane="${id}"]`));
    }
    this.tree = q(root, '.frg-ws-tree');
    this.filter = q(root, '.frg-ws-filter-input');
    this.emptyNote = q(root, '.frg-ws-tree-empty');
    this.infoBox = q(root, '.frg-ws-info');

    const sumBox = q(root, '.frg-ws-sum');
    for (const key of ['Meshes', 'Vertices', 'Triangles', 'Skinned', 'Morphs', 'Joints']) {
      const row = el(`<div class="frg-ws-kv"><span class="frg-ws-k" data-k="${key}"></span><span class="frg-ws-v" data-v="${key}"></span></div>`);
      sumBox.appendChild(row);
      this.sum[key] = q(row, '[data-v]');
    }
    for (const key of ['Name', 'Parent', 'Position', 'Children']) {
      const row = el(`<div class="frg-ws-kv"><span class="frg-ws-k" data-k="${key}"></span><span class="frg-ws-v frg-ws-mono" data-v="${key}"></span></div>`);
      this.infoBox.appendChild(row);
      this.info[key] = q(row, '[data-v]');
    }

    this.filter.addEventListener('input', () => { this.query = this.filter.value.trim().toLowerCase(); this.paintTree(); });
    this.tree.addEventListener('click', (e) => this.onTreeClick(e));
    this.tree.addEventListener('pointerover', (e) => this.onTreeHover(e));
    this.tree.addEventListener('pointerleave', () => this.events.onHover(null));
    this.tree.addEventListener('dragstart', (e) => this.onDragStart(e));
    this.tree.addEventListener('dragover', (e) => this.onDragOver(e));
    this.tree.addEventListener('dragleave', (e) => this.dropMark(e.target, false));
    this.tree.addEventListener('dragend', () => this.clearDrop());
    this.tree.addEventListener('drop', (e) => this.onDrop(e));
    for (const [id, b] of this.tools) b.addEventListener('click', () => { void this.onTool(id); });
    for (const [id, b] of this.rolls) b.addEventListener('click', () => this.rig.setRoll(id));
    rig.onChange(() => this.onRig());

    let saved: string | null = null;
    try { saved = localStorage.getItem(TAB_KEY); } catch { saved = null; }
    if (saved && (TABS as readonly string[]).includes(saved)) this.tab = saved as TabId;
    this.paintLabels();
    this.paintTabs();
    this.setSummary(null);
    onLanguage(() => { this.paintLabels(); this.paintSelection(); this.paintSummaryStatic(); });
  }

  private paintLabels(): void {
    for (const id of TABS) setText(this.tabs.get(id) ?? null, t(id));
    this.tabs.forEach((b) => { b.title = ''; });
    for (const key of Object.keys(this.sum)) setText(this.sum[key]?.previousElementSibling ?? null, t(key));
    for (const key of Object.keys(this.info)) setText(this.info[key]?.previousElementSibling ?? null, t(key));
    this.filter.placeholder = t('Filter joints');
    const names: Record<string, string> = { add: 'Add child', rename: 'Rename', remove: 'Remove', 'mirror-left': 'Mirror L to R', 'mirror-right': 'Mirror R to L', roll: 'Roll' };
    for (const [id, b] of this.tools) setText(b, t(names[id] ?? id));
    for (const r of ROLLS) setText(this.rolls.get(r.id) ?? null, t(r.label));
  }

  private selectedJoint(): JointInfo | undefined {
    return this.selected === null ? undefined : this.rows.find((r) => r.joint.index === this.selected)?.joint;
  }

  private onRig(): void {
    const mode = this.rig.mode;
    setHidden(this.subMarkers, mode !== 'markers');
    setHidden(this.subJoints, mode === 'markers');
    if (mode !== this.lastMode) {
      this.lastMode = mode;
      if (mode !== 'view') this.setTab(mode === 'paint' ? 'Skin' : mode === 'pose' ? 'Controls' : mode === 'face' ? 'Face' : 'Skeleton');
    }
    this.paintTools();
  }

  private paintTools(): void {
    const has = this.rows.length > 0 && !this.rig.busy;
    const sel = this.selectedJoint();
    setDisabled(this.tools.get('add') as HTMLButtonElement, !has || !sel);
    setDisabled(this.tools.get('rename') as HTMLButtonElement, !has || !sel);
    setDisabled(this.tools.get('remove') as HTMLButtonElement, !has || !sel);
    setDisabled(this.tools.get('mirror-left') as HTMLButtonElement, !has);
    setDisabled(this.tools.get('mirror-right') as HTMLButtonElement, !has);
    setDisabled(this.tools.get('roll') as HTMLButtonElement, !has);
    for (const [id, b] of this.rolls) { setClass(b, 'is-on', id === this.rig.roll); b.setAttribute('aria-pressed', id === this.rig.roll ? 'true' : 'false'); }
  }

  private async onTool(id: string): Promise<void> {
    const sel = this.selectedJoint();
    if (id === 'mirror-left') { await this.rig.mirrorJoints('left'); return; }
    if (id === 'mirror-right') { await this.rig.mirrorJoints('right'); return; }
    if (id === 'roll') { await this.rig.rollJoints(); return; }
    if (!sel) return;
    if (id === 'remove') { await this.rig.removeJoint(sel.index); return; }
    if (id === 'rename') {
      const name = await promptName(t('Rename joint'), sel.name, t('Rename'));
      if (name && name !== sel.name) await this.rig.renameJoint(sel.index, name);
      return;
    }
    const name = await promptName(t('Add child joint'), `${sel.name}_child`, t('Add'));
    if (!name) return;
    const [x, y, z] = jointPosition(sel);
    await this.rig.addJoint(sel.index, name, [x, y + 0.05, z]);
  }

  private dropMark(target: EventTarget | null, on: boolean): void {
    const row = (target as HTMLElement | null)?.closest<HTMLElement>('.frg-ws-row');
    if (row) setClass(row, 'is-drop', on);
  }

  private clearDrop(): void {
    this.dragIndex = null;
    this.tree.querySelectorAll('.is-drop').forEach((n) => n.classList.remove('is-drop'));
  }

  private onDragStart(e: DragEvent): void {
    const index = this.rowIndex(e.target);
    if (index === null || !e.dataTransfer) return;
    this.dragIndex = index;
    e.dataTransfer.effectAllowed = 'move';
    e.dataTransfer.setData('text/plain', String(index));
  }

  private onDragOver(e: DragEvent): void {
    const index = this.rowIndex(e.target);
    if (this.dragIndex === null || index === null || index === this.dragIndex) return;
    e.preventDefault();
    this.dropMark(e.target, true);
  }

  private onDrop(e: DragEvent): void {
    const parent = this.rowIndex(e.target);
    const index = this.dragIndex;
    this.clearDrop();
    if (index === null || parent === null || parent === index) return;
    e.preventDefault();
    void this.rig.reparentJoint(index, parent);
  }

  private paintSummaryStatic(): void {
    setText(this.sum.Skinned ?? null, this.skinnedText);
  }

  private skinnedText = '-';

  showTab(id: TabId): void { this.setTab(id); }

  pane(id: TabId): HTMLElement {
    const p = this.panes.get(id);
    if (!p) throw new Error(`no pane ${id}`);
    return p;
  }

  private setTab(id: TabId): void {
    if (id === this.tab) return;
    this.tab = id;
    try { localStorage.setItem(TAB_KEY, id); } catch { return; } finally { this.paintTabs(); }
  }

  private paintTabs(): void {
    for (const id of TABS) {
      const b = this.tabs.get(id);
      const on = id === this.tab;
      setClass(b ?? null, 'is-on', on);
      b?.setAttribute('aria-selected', on ? 'true' : 'false');
      const pane = this.panes.get(id);
      if (pane) setHidden(pane, !on);
    }
  }

  setSummary(s: DocSummary | null): void {
    const joints = s?.skeleton?.joints ?? [];
    const meshes = s?.meshes ?? [];
    const sum = (f: (m: DocSummary['meshes'][number]) => number): number => meshes.reduce((a, m) => a + f(m), 0);
    this.skinnedText = !s ? '-' : meshes.some((m) => m.skinned) ? t('Yes') : t('No');
    setText(this.sum.Meshes ?? null, s ? fmt(meshes.length) : '-');
    setText(this.sum.Vertices ?? null, s ? fmt(sum((m) => m.vertices)) : '-');
    setText(this.sum.Triangles ?? null, s ? fmt(sum((m) => m.triangles)) : '-');
    setText(this.sum.Skinned ?? null, this.skinnedText);
    setText(this.sum.Morphs ?? null, s ? fmt(sum((m) => m.morphs)) : '-');
    setText(this.sum.Joints ?? null, s ? fmt(joints.length) : '-');

    this.children = new Map();
    for (const j of joints) {
      if (j.parent === null) continue;
      const list = this.children.get(j.parent) ?? [];
      list.push(j.index);
      this.children.set(j.parent, list);
    }
    const byIndex = new Map(joints.map((j) => [j.index, j]));
    const rows: Row[] = [];
    const walk = (j: JointInfo, depth: number): void => {
      rows.push({ joint: j, depth, hasChildren: (this.children.get(j.index)?.length ?? 0) > 0 });
      for (const c of this.children.get(j.index) ?? []) { const cj = byIndex.get(c); if (cj) walk(cj, depth + 1); }
    };
    for (const j of joints) if (j.parent === null || !byIndex.has(j.parent)) walk(j, 0);
    this.rows = rows;
    if (this.selected !== null && !byIndex.has(this.selected)) this.selected = null;
    this.paintTree();
    this.paintInfo();
    this.paintTools();
  }

  private visible(row: Row): boolean {
    if (this.query) return row.joint.name.toLowerCase().includes(this.query);
    let p = row.joint.parent;
    const byIndex = this.rowByIndex();
    while (p !== null) {
      if (this.collapsed.has(p)) return false;
      p = byIndex.get(p)?.joint.parent ?? null;
    }
    return true;
  }

  private rowCache = new Map<number, Row>();

  private rowByIndex(): Map<number, Row> {
    if (this.rowCache.size !== this.rows.length) this.rowCache = new Map(this.rows.map((r) => [r.joint.index, r]));
    return this.rowCache;
  }

  private paintTree(): void {
    this.rowCache = new Map();
    const shown = this.rows.filter((r) => this.visible(r));
    patchList(this.tree, shown, {
      key: (r) => String(r.joint.index),
      create: () => el('<div class="frg-ws-row" role="treeitem" draggable="true"><button type="button" class="frg-ws-twist" tabindex="-1"></button><span class="frg-ws-row-name"></span></div>'),
      update: (node, r) => {
        setStyleVar(node, '--depth', String(this.query ? 0 : r.depth));
        setText(q(node, '.frg-ws-row-name'), r.joint.name);
        const twist = q<HTMLButtonElement>(node, '.frg-ws-twist');
        const open = !this.collapsed.has(r.joint.index);
        const show = r.hasChildren && !this.query;
        if (twist.dataset.state !== (show ? (open ? 'open' : 'closed') : 'none')) {
          twist.dataset.state = show ? (open ? 'open' : 'closed') : 'none';
          twist.innerHTML = show ? icon(open ? 'chevronDown' : 'chevronRight', 12) : '';
        }
        setClass(node, 'is-selected', r.joint.index === this.selected);
        node.setAttribute('aria-selected', r.joint.index === this.selected ? 'true' : 'false');
      },
    });
    setHidden(this.tree, shown.length === 0);
    setHidden(this.emptyNote, shown.length !== 0);
    setText(this.emptyNote, this.rows.length === 0 ? t('No skeleton in this document') : t('No joint matches'));
  }

  private paintSelection(): void {
    for (const node of Array.from(this.tree.children) as HTMLElement[]) setClass(node, 'is-selected', node.dataset.key === String(this.selected));
  }

  private paintInfo(): void {
    const j = this.selected === null ? undefined : this.rowByIndex().get(this.selected)?.joint ?? this.rows.find((r) => r.joint.index === this.selected)?.joint;
    const parent = j && j.parent !== null ? this.rows.find((r) => r.joint.index === j.parent)?.joint.name ?? '-' : '-';
    setText(this.info.Name ?? null, j ? j.name : '-');
    setText(this.info.Parent ?? null, j ? (j.parent === null ? t('None') : parent) : '-');
    setText(this.info.Position ?? null, j ? pos(j) : '-');
    setText(this.info.Children ?? null, j ? String(this.children.get(j.index)?.length ?? 0) : '-');
  }

  setSelected(index: number | null, reveal: boolean): void {
    if (index === this.selected) return;
    this.selected = index;
    if (index !== null && reveal) {
      let p = this.rows.find((r) => r.joint.index === index)?.joint.parent ?? null;
      let changed = false;
      const byIndex = new Map(this.rows.map((r) => [r.joint.index, r]));
      while (p !== null) {
        if (this.collapsed.delete(p)) changed = true;
        p = byIndex.get(p)?.joint.parent ?? null;
      }
      if (changed || this.query) { if (this.query) { this.query = ''; this.filter.value = ''; } this.paintTree(); }
    }
    this.paintSelection();
    this.paintInfo();
    this.paintTools();
    if (index !== null && reveal) {
      const node = this.tree.querySelector<HTMLElement>(`[data-key="${index}"]`);
      node?.scrollIntoView({ block: 'nearest' });
    }
  }

  private rowIndex(target: EventTarget | null): number | null {
    const node = (target as HTMLElement | null)?.closest<HTMLElement>('.frg-ws-row');
    return node?.dataset.key === undefined ? null : Number(node.dataset.key);
  }

  private onTreeClick(e: MouseEvent): void {
    const index = this.rowIndex(e.target);
    if (index === null) return;
    if ((e.target as HTMLElement).closest('.frg-ws-twist')) {
      if (!this.collapsed.delete(index)) this.collapsed.add(index);
      this.paintTree();
      return;
    }
    this.events.onSelect(index === this.selected ? null : index);
  }

  private onTreeHover(e: PointerEvent): void {
    this.events.onHover(this.rowIndex(e.target));
  }
}
