import './addon-dialog.css';
import { Dialog } from '../../ui/dialogs';
import { el, patchList, q, setChecked, setClass, setDisabled, setHidden, setText } from '../../ui/dom';
import { t } from '../../ui/i18n';
import { paintParts, type LicencePart } from './licence-parts';

export interface AddonNote { severity: 'info' | 'warn' | 'conflict'; text: string; source: string }
export interface AddonPrompt { name: string; license: string; licenseUrl: string; sizeMb: number | null; notes?: AddonNote[]; parts?: LicencePart[]; sourceBuilds?: string[] }

class AddonLicense extends Dialog {
  private readonly note = el<HTMLElement>('<p class="cv-note"></p>');
  private readonly name = el<HTMLElement>('<div class="cv-dialog-row"><span></span><strong></strong></div>');
  private readonly license = el<HTMLElement>('<div class="cv-dialog-row"><span></span><a target="_blank" rel="noopener noreferrer"></a></div>');
  private readonly parts = el<HTMLElement>('<div class="frg-lic-parts" hidden></div>');
  private readonly builds = el<HTMLElement>('<p class="cv-note frg-lic-builds" hidden></p>');
  private readonly size = el<HTMLElement>('<div class="cv-dialog-row"><span></span><strong></strong></div>');
  private readonly after = el<HTMLElement>('<p class="cv-note"></p>');
  private readonly notes = el<HTMLElement>('<div class="frg-lic-notes" hidden></div>');
  private readonly ack = el<HTMLElement>('<label class="cv-check frg-lic-ack" hidden><input type="checkbox"><span></span></label>');
  private readonly cancel: HTMLButtonElement;
  private readonly ok: HTMLButtonElement;
  private resolve: ((v: boolean) => void) | null = null;

  constructor() {
    super('Download add-on', 520);
    this.body.append(this.note, this.name, this.license, this.parts, this.builds, this.size, this.notes, this.ack, this.after);
    this.cancel = this.button('Cancel', 'ghost', () => this.finish(false));
    this.ok = this.button('Accept and install', 'primary', () => this.finish(true));
    q<HTMLInputElement>(this.ack, 'input').addEventListener('change', () => this.gate());
    this.onClose = () => this.finish(false);
  }

  ask(info: AddonPrompt): Promise<boolean> {
    setText(this.note, t('This feature needs an add-on that is downloaded once and kept on this computer. Nothing is downloaded until you accept.'));
    setText(q(this.name, 'span'), t('Name'));
    setText(q(this.name, 'strong'), info.name);
    setText(q(this.license, 'span'), t('Licence'));
    const link = q<HTMLAnchorElement>(this.license, 'a');
    setText(link, info.license || '-');
    if (info.licenseUrl) link.href = info.licenseUrl;
    else link.removeAttribute('href');
    const parts = info.parts ?? [];
    setHidden(this.license, parts.length > 0);
    paintParts(this.parts, parts);
    setHidden(this.parts, parts.length === 0);
    const builds = info.sourceBuilds ?? [];
    setText(this.builds, builds.length ? `${t('These packages are only published as source and will be built on your computer')}: ${builds.join(', ')}` : '');
    setHidden(this.builds, builds.length === 0);
    setText(q(this.size, 'span'), t('Download size'));
    setText(q(this.size, 'strong'), info.sizeMb ? `${Math.round(info.sizeMb)} MB` : '-');
    setText(this.after, t('You can remove it again from the add-ons list.'));
    const notes = info.notes ?? [];
    patchList(this.notes, notes, {
      key: (n) => `${n.severity}|${n.text}`,
      create: () => el('<div class="frg-lic-note"><strong></strong><span></span><a target="_blank" rel="noopener noreferrer"></a></div>'),
      update: (node, n) => {
        node.dataset.severity = n.severity;
        setText(q(node, 'strong'), t(n.severity === 'conflict' ? 'Licence conflict' : n.severity === 'warn' ? 'Warning' : 'Note'));
        setText(q(node, 'span'), n.text);
        const a = q<HTMLAnchorElement>(node, 'a');
        const url = /^https?:\/\//.test(n.source);
        setText(a, n.source);
        if (url) a.href = n.source; else a.removeAttribute('href');
        setHidden(a, !n.source);
      },
    });
    setHidden(this.notes, notes.length === 0);
    const conflict = notes.some((n) => n.severity === 'conflict');
    setHidden(this.ack, !conflict);
    setText(q(this.ack, 'span'), t('I have read the licence conflict above and accept the risk'));
    setChecked(q<HTMLInputElement>(this.ack, 'input'), false);
    setClass(this.notes, 'has-conflict', conflict);
    this.gate();
    this.open(this.ok);
    return new Promise<boolean>((resolve) => { this.resolve = resolve; });
  }

  private gate(): void {
    setDisabled(this.ok, !this.ack.hidden && !q<HTMLInputElement>(this.ack, 'input').checked);
  }

  conflictAccepted(): boolean {
    return !this.ack.hidden && q<HTMLInputElement>(this.ack, 'input').checked;
  }

  private finish(v: boolean): void {
    if (v) lastConflict = this.conflictAccepted();
    const done = this.resolve;
    this.resolve = null;
    if (this.isOpen) this.close();
    done?.(v);
  }
}

let dialog: AddonLicense | null = null;
let lastConflict = false;

export function askAddonLicense(info: AddonPrompt): Promise<boolean> {
  if (!document.getElementById('overlay-root')) return Promise.resolve(window.confirm(`${info.name} (${info.license})`));
  dialog ??= new AddonLicense();
  lastConflict = false;
  return dialog.ask(info);
}

export function lastConflictAccepted(): boolean {
  return lastConflict;
}
