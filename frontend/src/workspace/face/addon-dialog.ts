import { Dialog } from '../../ui/dialogs';
import { el, q, setText } from '../../ui/dom';
import { t } from '../../ui/i18n';

export interface AddonPrompt { name: string; license: string; licenseUrl: string; sizeMb: number | null }

class AddonLicense extends Dialog {
  private readonly note = el<HTMLElement>('<p class="cv-note"></p>');
  private readonly name = el<HTMLElement>('<div class="cv-dialog-row"><span></span><strong></strong></div>');
  private readonly license = el<HTMLElement>('<div class="cv-dialog-row"><span></span><a target="_blank" rel="noopener noreferrer"></a></div>');
  private readonly size = el<HTMLElement>('<div class="cv-dialog-row"><span></span><strong></strong></div>');
  private readonly after = el<HTMLElement>('<p class="cv-note"></p>');
  private readonly cancel: HTMLButtonElement;
  private readonly ok: HTMLButtonElement;
  private resolve: ((v: boolean) => void) | null = null;

  constructor() {
    super('Download add-on', 440);
    this.body.append(this.note, this.name, this.license, this.size, this.after);
    this.cancel = this.button('Cancel', 'ghost', () => this.finish(false));
    this.ok = this.button('Accept and install', 'primary', () => this.finish(true));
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
    setText(q(this.size, 'span'), t('Download size'));
    setText(q(this.size, 'strong'), info.sizeMb ? `${Math.round(info.sizeMb)} MB` : '-');
    setText(this.after, t('You can remove it again from the add-ons list.'));
    this.open(this.ok);
    return new Promise<boolean>((resolve) => { this.resolve = resolve; });
  }

  private finish(v: boolean): void {
    const done = this.resolve;
    this.resolve = null;
    if (this.isOpen) this.close();
    done?.(v);
  }
}

let dialog: AddonLicense | null = null;

export function askAddonLicense(info: AddonPrompt): Promise<boolean> {
  if (!document.getElementById('overlay-root')) return Promise.resolve(window.confirm(`${info.name} (${info.license})`));
  dialog ??= new AddonLicense();
  return dialog.ask(info);
}
