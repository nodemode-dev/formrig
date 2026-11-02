import { Dialog } from '../../ui/dialogs';
import { el, q, setText } from '../../ui/dom';
import { t } from '../../ui/i18n';
import type { AddonInfo } from './types';

class LicenceDialog extends Dialog {
  private readonly lead = el<HTMLElement>('<p class="cv-note"></p>');
  private readonly name = el<HTMLElement>('<div class="cv-dialog-row"><span></span><strong></strong></div>');
  private readonly licence = el<HTMLElement>('<div class="cv-dialog-row"><span></span><a target="_blank" rel="noopener noreferrer"></a></div>');
  private readonly size = el<HTMLElement>('<div class="cv-dialog-row"><span></span><strong></strong></div>');
  private readonly foot2 = el<HTMLElement>('<p class="cv-note"></p>');
  private readonly ok: HTMLButtonElement;
  private resolve: ((v: boolean) => void) | null = null;

  constructor() {
    super('Download add-on', 440);
    this.body.append(this.lead, this.name, this.licence, this.size, this.foot2);
    this.button('Cancel', 'ghost', () => this.finish(false));
    this.ok = this.button('Accept and download', 'primary', () => this.finish(true));
    this.onClose = () => this.finish(false);
  }

  ask(info: AddonInfo): Promise<boolean> {
    setText(this.lead, t('This add-on is not part of FormRig. It is downloaded from its publisher only when you accept.'));
    setText(q(this.name, 'span'), t('Add-on'));
    setText(q(this.name, 'strong'), info.name);
    setText(q(this.licence, 'span'), t('Licence'));
    const link = q<HTMLAnchorElement>(this.licence, 'a');
    setText(link, info.licenseName || t('Unknown'));
    if (info.licenseUrl && link.getAttribute('href') !== info.licenseUrl) link.href = info.licenseUrl;
    setText(q(this.size, 'span'), t('Download size'));
    setText(q(this.size, 'strong'), info.sizeMb > 0 ? `${info.sizeMb} MB` : t('Unknown'));
    setText(this.foot2, t('It is stored in your FormRig data folder and can be removed here at any time.'));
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

let dialog: LicenceDialog | null = null;

export function askAddonLicence(info: AddonInfo): Promise<boolean> {
  if (!document.getElementById('overlay-root')) return Promise.resolve(window.confirm(`${info.name}\n${info.licenseName} · ${info.sizeMb} MB`));
  dialog ??= new LicenceDialog();
  return dialog.ask(info);
}
