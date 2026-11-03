import { askAddonLicense } from '../face/addon-dialog';
import type { AddonInfo } from './types';

export function askAddonLicence(info: AddonInfo): Promise<boolean> {
  return askAddonLicense({ name: info.name, license: info.licenseName, licenseUrl: info.licenseUrl, parts: info.parts, sizeMb: info.sizeMb > 0 ? info.sizeMb : null });
}
