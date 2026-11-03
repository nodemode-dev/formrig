import { serviceUrl } from '../../engine/service';
import { t } from '../../ui/i18n';
import { askAddonLicense } from '../face/addon-dialog';
import { addonProgress, installAddon, listAddons, removeAddon } from '../lipsync/api';
import { readAddons, type AddonInfo } from '../lipsync/types';

const POLL_MS = 900;
const POLL_LIMIT = 2400;

export const USD_ID = 'usd';

export async function usdAddon(): Promise<AddonInfo | null> {
  try {
    const list = readAddons(await listAddons());
    return list.find((a) => a.id === USD_ID) ?? list.find((a) => a.id.includes('usd')) ?? null;
  } catch { return null; }
}

export async function installUsd(info: AddonInfo, progress: (fraction: number, text: string) => void): Promise<boolean> {
  if (!(await askAddonLicense({ name: info.name, license: info.licenseName, licenseUrl: info.licenseUrl, parts: info.parts, sizeMb: info.sizeMb > 0 ? info.sizeMb : null }))) return false;
  progress(0, t('Starting download'));
  let job = await installAddon(info.id);
  for (let i = 0; i < POLL_LIMIT && (job.state === 'running' || job.state === 'idle'); i++) {
    progress(job.fraction, job.message ? t(job.message) : t('Downloading'));
    await new Promise((r) => window.setTimeout(r, POLL_MS));
    job = await addonProgress(info.id);
  }
  if (job.state === 'error') throw new Error(job.error ?? t('The download failed'));
  return true;
}

export async function removeUsd(info: AddonInfo): Promise<void> {
  await removeAddon(info.id);
}

export class AddonMissing extends Error {}

async function failure(r: Response): Promise<Error> {
  let text = r.statusText;
  let addon = false;
  try {
    const body = (await r.json()) as { detail?: unknown; addon?: unknown };
    const d = body.detail;
    if (typeof d === 'string') text = d;
    else if (d && typeof d === 'object') {
      const o = d as { message?: unknown; error?: unknown; addon?: unknown };
      text = typeof o.message === 'string' ? o.message : typeof o.error === 'string' ? o.error : text;
      addon = typeof o.addon === 'string';
    }
    if (typeof body.addon === 'string') addon = true;
  } catch { addon = r.status === 409; }
  return addon || r.status === 409 ? new AddonMissing(text) : new Error(text);
}

export async function postUsd(route: string, path: string): Promise<void> {
  const r = await fetch(serviceUrl(route), { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ path }) });
  if (!r.ok) throw await failure(r);
}
