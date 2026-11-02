import { el, patchList, q, setClass, setDisabled, setHidden, setStyleVar, setText, setTitle, setValue } from '../../ui/dom';
import { onLanguage, t } from '../../ui/i18n';
import { applyLabels } from '../skin/labels';
import type { FaceController } from './controller';
import { labelOf } from './overlay';
import { ROLES, ROLE_LABEL, TIERS, TIER_LABEL, TIER_NOTE, type FacePart, type Tier } from './types';

const partKey = (p: FacePart): string => `${p.mesh}:${p.component ?? 'x'}`;

export class FacePane {
  private readonly list: HTMLElement;
  private readonly listNote: HTMLElement;
  private readonly partsN: HTMLElement;
  private readonly findBtn: HTMLButtonElement;
  private readonly geoBtn: HTMLButtonElement;
  private readonly aiBtn: HTMLButtonElement;
  private readonly editBtn: HTMLButtonElement;
  private readonly frameBtn: HTMLButtonElement;
  private readonly mirrorBtn: HTMLButtonElement;
  private readonly placed: HTMLElement;
  private readonly sources: HTMLElement;
  private readonly active: HTMLElement;
  private readonly tiers = new Map<Tier, HTMLButtonElement>();
  private readonly tierNote: HTMLElement;
  private readonly buildBtn: HTMLButtonElement;
  private readonly removeBtn: HTMLButtonElement;
  private readonly joints: HTMLElement;
  private readonly lookBtn: HTMLButtonElement;
  private readonly prog: HTMLElement;
  private readonly status: HTMLElement;
  private partMap = new Map<string, FacePart>();

  constructor(host: HTMLElement, private readonly ctrl: FaceController) {
    host.insertAdjacentHTML('beforeend',
      '<div class="frg-face">' +
      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="Face parts"></span><span class="frg-ws-item-meta" data-parts-n></span></div>' +
      '<div class="frg-ws-parts-wrap"><div class="frg-ws-list frg-face-parts"></div><div class="frg-ws-note frg-ws-parts-note"></div></div>' +
      '<button type="button" class="frg-ws-act frg-ws-wide" data-act="parts"><span data-t="Find parts"></span></button>' +

      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="Landmarks"></span></div>' +
      '<div class="frg-ws-block">' +
      '<div class="frg-ws-kv"><span class="frg-ws-k" data-t="Placed"></span><span class="frg-ws-v" data-placed>-</span></div>' +
      '<div class="frg-ws-kv"><span class="frg-ws-k" data-t="Sources"></span><span class="frg-ws-v" data-sources>-</span></div>' +
      '<div class="frg-ws-kv"><span class="frg-ws-k" data-t="Selected"></span><span class="frg-ws-v" data-active>-</span></div>' +
      '</div>' +
      '<div class="frg-ws-pair"><button type="button" class="frg-ws-act" data-act="geo"><span data-t="Geometric"></span></button>' +
      '<button type="button" class="frg-ws-act" data-act="ai"><span data-t="AI landmarks"></span></button></div>' +
      '<div class="frg-ws-pair"><button type="button" class="frg-ws-toggle frg-face-grow" data-act="edit" aria-pressed="false"><span data-t="Edit points"></span></button>' +
      '<button type="button" class="frg-ws-toggle frg-face-grow" data-act="mirror" aria-pressed="false"><span data-t="Mirror"></span></button>' +
      '<button type="button" class="frg-ws-act frg-face-grow" data-act="frame"><span data-t="Frame head"></span></button></div>' +

      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="Face rig"></span><span class="frg-ws-item-meta" data-joints></span></div>' +
      `<div class="frg-ws-seg frg-face-tiers">${TIERS.map((x) => `<button type="button" class="frg-ws-segbtn" data-tier="${x}"></button>`).join('')}</div>` +
      '<div class="frg-ws-note frg-face-tiernote"></div>' +
      '<div class="frg-ws-pair"><button type="button" class="frg-ws-act is-primary" data-act="build"><span data-t="Build face"></span></button>' +
      '<button type="button" class="frg-ws-act" data-act="remove"><span data-t="Remove"></span></button></div>' +

      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="Look at"></span></div>' +
      '<button type="button" class="frg-ws-toggle frg-ws-wide" data-act="look" aria-pressed="false"><span data-t="Look-at target"></span></button>' +
      '<div class="frg-ws-prog"></div>' +
      '<div class="frg-ws-bindstatus frg-face-status"></div>' +
      '</div>');
    this.list = q(host, '.frg-face-parts');
    this.listNote = q(host, '.frg-ws-parts-note');
    this.partsN = q(host, '[data-parts-n]');
    this.findBtn = q(host, '[data-act="parts"]');
    this.geoBtn = q(host, '[data-act="geo"]');
    this.aiBtn = q(host, '[data-act="ai"]');
    this.editBtn = q(host, '[data-act="edit"]');
    this.frameBtn = q(host, '[data-act="frame"]');
    this.mirrorBtn = q(host, '[data-act="mirror"]');
    this.placed = q(host, '[data-placed]');
    this.sources = q(host, '[data-sources]');
    this.active = q(host, '[data-active]');
    host.querySelectorAll<HTMLButtonElement>('[data-tier]').forEach((b) => this.tiers.set(b.dataset.tier as Tier, b));
    this.tierNote = q(host, '.frg-face-tiernote');
    this.buildBtn = q(host, '[data-act="build"]');
    this.removeBtn = q(host, '[data-act="remove"]');
    this.joints = q(host, '[data-joints]');
    this.lookBtn = q(host, '[data-act="look"]');
    this.prog = q(host, '.frg-ws-prog');
    this.status = q(host, '.frg-face-status');

    this.findBtn.addEventListener('click', () => { void ctrl.findParts(); });
    this.geoBtn.addEventListener('click', () => { void ctrl.geometric(); });
    this.aiBtn.addEventListener('click', () => { void ctrl.ai(); });
    this.editBtn.addEventListener('click', () => ctrl.setEditing(!ctrl.editing));
    this.mirrorBtn.addEventListener('click', () => ctrl.setMirror(!ctrl.mirror));
    this.frameBtn.addEventListener('click', () => ctrl.frameHook?.());
    this.buildBtn.addEventListener('click', () => { void ctrl.build(); });
    this.removeBtn.addEventListener('click', () => { void ctrl.remove(); });
    this.lookBtn.addEventListener('click', () => { void ctrl.toggleLookAt(); });
    for (const [id, b] of this.tiers) b.addEventListener('click', () => ctrl.setTier(id));
    this.list.addEventListener('change', (e) => {
      const sel = e.target as HTMLSelectElement;
      const part = this.partMap.get(sel.closest<HTMLElement>('.frg-ws-item')?.dataset.key ?? '');
      if (part && sel.matches('select') && sel.value !== part.role) void ctrl.setRole(part, sel.value);
    });

    ctrl.onChange(() => this.paint());
    ctrl.rig.onChange(() => this.paint());
    onLanguage(() => { applyLabels(host); this.paint(); });
    applyLabels(host);
    this.paint();
  }

  private paint(): void {
    const c = this.ctrl;
    const busy = c.working > 0 || c.rig.busy;
    const off = c.available === false;
    const mesh = c.hasMesh && !off;
    const info = c.info;
    const placed = c.placed();

    this.partMap = new Map(info.parts.map((p) => [partKey(p), p]));
    patchList(this.list, info.parts, {
      key: partKey,
      create: () => {
        const n = el('<div class="frg-ws-item"><span class="frg-ws-item-main"></span><span class="frg-ws-item-meta"></span>' +
          `<select class="cv-input frg-ws-sel frg-face-role" data-native aria-label="Role">${ROLES.map((r) => `<option value="${r}"></option>`).join('')}</select></div>`);
        return n;
      },
      update: (node, p) => {
        const label = `${p.component !== null ? `${p.component} · ` : ''}${p.name ?? c.meshName(p.mesh)}`;
        setText(q(node, '.frg-ws-item-main'), label);
        setTitle(node, p.vertices !== undefined ? `${label} · ${p.vertices.toLocaleString()} ${t('vertices')}` : label);
        setText(q(node, '.frg-ws-item-meta'), p.auto ? t('auto') : t('set'));
        const sel = q<HTMLSelectElement>(node, 'select');
        Array.from(sel.options).forEach((o) => setText(o, t(ROLE_LABEL[o.value as keyof typeof ROLE_LABEL] ?? o.value)));
        setValue(sel, p.role);
        setDisabled(sel, busy || off);
      },
    });
    setHidden(this.listNote, info.parts.length > 0);
    setText(this.listNote, off ? t('Face commands are not in this engine build') : c.hasMesh ? t('Find the face parts of this character') : t('Import a character to begin'));
    setText(this.partsN, info.parts.length ? String(info.parts.length) : '');
    setDisabled(this.findBtn, busy || !mesh);

    setText(this.placed, placed ? `${placed} / ${c.total()}` : '-');
    setText(this.sources, placed ? c.sources() : '-');
    setText(this.active, c.active ? labelOf(c.active) : '-');
    setDisabled(this.geoBtn, busy || !mesh);
    setDisabled(this.aiBtn, busy || !mesh);
    setClass(this.editBtn, 'is-on', c.editing);
    this.editBtn.setAttribute('aria-pressed', c.editing ? 'true' : 'false');
    setDisabled(this.editBtn, busy || placed === 0);
    setClass(this.mirrorBtn, 'is-on', c.mirror);
    this.mirrorBtn.setAttribute('aria-pressed', c.mirror ? 'true' : 'false');
    setDisabled(this.frameBtn, placed === 0);

    for (const [id, b] of this.tiers) {
      setText(b, t(TIER_LABEL[id]));
      setClass(b, 'is-on', id === c.tier);
      b.setAttribute('aria-pressed', id === c.tier ? 'true' : 'false');
      setDisabled(b, busy || !mesh);
    }
    setText(this.tierNote, t(TIER_NOTE[c.tier]));
    setText(this.joints, c.built ? `${info.joints.length} ${t('joints')}` : '');
    setDisabled(this.buildBtn, busy || !mesh || !c.hasSkeleton || placed === 0);
    setDisabled(this.removeBtn, busy || !mesh || !c.built);
    setClass(this.lookBtn, 'is-on', c.lookAtOn);
    this.lookBtn.setAttribute('aria-pressed', c.lookAtOn ? 'true' : 'false');
    setDisabled(this.lookBtn, busy || !mesh || !c.built);

    const det = c.progress !== null;
    setClass(this.prog, 'is-run', c.working > 0 && !det);
    setClass(this.prog, 'is-det', det);
    setStyleVar(this.prog, '--p', det ? String(c.progress) : '0');
    setText(this.status, c.note || this.hint());
  }

  private hint(): string {
    const c = this.ctrl;
    if (c.available === false || !c.hasMesh) return '';
    if (!c.hasSkin) return t('Find the face parts, then the landmarks');
    if (c.placed() === 0) return t('Find landmarks with Geometric or AI');
    if (!c.hasSkeleton) return t('Build the skeleton before the face rig');
    return c.built ? t('Drag a landmark in the viewport to correct it') : t('Pick a tier and build the face rig');
  }
}
