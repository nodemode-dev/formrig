import { el, patchList, q, setHidden, setText, setTitle } from '../../ui/dom';
import { t } from '../../ui/i18n';

export interface LicencePart { name: string; spdx: string; url: string; scope: string }

const str = (v: unknown): string => (typeof v === 'string' ? v : '');
const web = (url: string): boolean => /^https?:\/\//.test(url);

export function readLicenceParts(raw: unknown): LicencePart[] {
  if (!Array.isArray(raw)) return [];
  return raw.map((item): LicencePart => {
    const r = item && typeof item === 'object' ? (item as Record<string, unknown>) : {};
    return { name: str(r.name), spdx: str(r.spdx), url: str(r.url), scope: str(r.scope) };
  }).filter((p) => p.name || p.spdx);
}

export function paintParts(container: HTMLElement, parts: LicencePart[]): void {
  patchList(container, parts, {
    key: (p) => `${p.name}|${p.spdx}`,
    create: () => el('<div class="frg-lic-part"><strong></strong><span class="frg-lic-chip"></span><span class="frg-lic-scope"></span><a target="_blank" rel="noopener noreferrer"></a></div>'),
    update: (node, p) => {
      const title = q(node, 'strong');
      setText(title, p.name || p.spdx);
      setTitle(title, p.name);
      setText(q(node, '.frg-lic-chip'), p.spdx || '-');
      const scope = q(node, '.frg-lic-scope');
      setText(scope, p.scope);
      setHidden(scope, !p.scope);
      const a = q<HTMLAnchorElement>(node, 'a');
      setText(a, t('Licence text'));
      setTitle(a, p.url);
      if (web(p.url)) a.href = p.url; else a.removeAttribute('href');
      setHidden(a, !web(p.url));
    },
  });
}
