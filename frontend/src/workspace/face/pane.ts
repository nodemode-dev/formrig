import { el, patchList, q, setClass, setDisabled, setHidden, setStyleVar, setText, setTitle, setValue } from '../../ui/dom';
import { onLanguage, t, tn } from '../../ui/i18n';
import { applyLabels } from '../skin/labels';
import { MOUTH_POINTS, type FaceController } from './controller';
import { labelOf } from './overlay';
import { LOOK_TYPES, ROLES, ROLE_LABEL, STYLIZED, TIERS, TIER_LABEL, TIER_NOTE, type FacePart, type LookType, type Stylized, type Tier } from './types';

const MOUTH_SOURCE: Record<string, string> = { topology: 'From the mesh', slit: 'From the mesh', material: 'From materials', proportion: 'From proportions', user: 'Set by hand', profile: 'From the profile' };

const MOUTH_LABEL: Record<string, string> = { mouth_l: 'Mouth left', mouth_r: 'Mouth right', lip_lower_mid: 'Lower lip' };

const partKey =(p: FacePart): string => `${p.mesh}:${p.component ?? 'x'}`;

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
  private readonly addonNote: HTMLElement;
  private readonly mouth: HTMLElement;
  private readonly manual: HTMLElement;
  private readonly mp = new Map<string, HTMLButtonElement>();
  private readonly sty = new Map<Stylized, HTMLButtonElement>();
  private readonly looks = new Map<LookType, HTMLButtonElement>();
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
      '<div class="frg-ws-kv"><span class="frg-ws-k" data-t="Mouth"></span><span class="frg-ws-v" data-mouth>-</span></div>' +
      `<div class="frg-ws-kv"><span class="frg-ws-k" data-t="Stylized"></span><span class="frg-ws-seg frg-face-sty">${STYLIZED.map(([v, l]) => `<button type="button" class="frg-ws-segbtn" data-sty="${v}" data-t="${l}"></button>`).join('')}</span></div>` +
      `<div class="frg-face-mouthpts">${MOUTH_POINTS.map((n) => `<button type="button" class="frg-ws-mini" data-mp="${n}"><span data-t="${MOUTH_LABEL[n]}"></span></button>`).join('')}</div>` +
      '<div class="frg-ws-note frg-face-manual"></div>' +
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
      `<div class="frg-ws-seg frg-face-looks">${LOOK_TYPES.map(([v, l]) => `<button type="button" class="frg-ws-segbtn" data-look="${v}" data-t="${l}"></button>`).join('')}</div>` +
      '<div class="frg-ws-prog"></div>' +
      '<div class="frg-ws-bindstatus frg-face-status"></div>' +
      '<div class="frg-ws-note frg-face-addonnote"></div>' +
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
    this.mouth = q(host, '[data-mouth]');
    this.manual = q(host, '.frg-face-manual');
    host.querySelectorAll<HTMLButtonElement>('[data-sty]').forEach((b) => this.sty.set(b.dataset.sty as Stylized, b));
    host.querySelectorAll<HTMLButtonElement>('[data-look]').forEach((b) => this.looks.set(b.dataset.look as LookType, b));
    this.prog = q(host, '.frg-ws-prog');
    this.status = q(host, '.frg-face-status');
    this.addonNote = q(host, '.frg-face-addonnote');

    host.querySelectorAll<HTMLButtonElement>('[data-mp]').forEach((b) => {
      this.mp.set(b.dataset.mp ?? '', b);
      b.addEventListener('click', () => ctrl.armMouth(b.dataset.mp ?? null));
    });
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
    for (const [id, b] of this.sty) b.addEventListener('click', () => ctrl.setStylized(id));
    for (const [id, b] of this.looks) b.addEventListener('click', () => { void ctrl.setLookType(id); });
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
        setTitle(node, p.vertices !== undefined ? `${label} · ${tn(p.vertices, '{n} vertex', '{n} vertices')}` : label);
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
    const mo = info.mouth;
    setText(this.mouth, !mo ? '-' : !mo.lipsPresent ? t('No lips') : `${t(MOUTH_SOURCE[mo.source] ?? 'Placed')} · ${Math.round(mo.confidence * 100)} %`);
    const slot = c.placing;
    setText(this.manual, slot ? `${t('Click the model to place')}: ${t(MOUTH_LABEL[slot] ?? slot)}` : c.mouthManual ? t('The mouth was not found. Place both mouth corners and the lower lip on the model.') : '');
    setClass(this.manual, 'is-warn', c.mouthManual && !slot);
    for (const [id, b] of this.mp) {
      const on = id === slot;
      setClass(b, 'is-on', on);
      setClass(b, 'is-done', c.mouthPlaced(id));
      b.setAttribute('aria-pressed', on ? 'true' : 'false');
      setTitle(b, c.mouthPlaced(id) ? t('Placed') : '');
      setDisabled(b, busy || !mesh || !c.hasSkin);
    }
    for (const [id, b] of this.sty) {
      setClass(b, 'is-on', id === c.stylized);
      b.setAttribute('aria-pressed', id === c.stylized ? 'true' : 'false');
      setDisabled(b, busy || !mesh || !c.supports('face.landmarks', 'stylized'));
    }
    for (const [id, b] of this.looks) {
      setClass(b, 'is-on', id === c.lookType);
      b.setAttribute('aria-pressed', id === c.lookType ? 'true' : 'false');
      setDisabled(b, busy || !mesh || !c.supports('face.lookat', 'type'));
    }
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
    setText(this.joints, c.built ? tn(info.joints.length, '{n} joint', '{n} joints') : '');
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
    setText(this.addonNote, c.addonNote);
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
