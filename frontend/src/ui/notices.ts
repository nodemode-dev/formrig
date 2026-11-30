import { serviceUrl } from '../engine/service';
import { el, q, setText } from './dom';
import { onLanguage, t } from './i18n';

async function noticesText(): Promise<string> {
  const response = await fetch(serviceUrl('/api/notices'), { cache: 'no-store' });
  if (!response.ok) throw new Error(response.statusText);
  return response.text();
}

export function thirdPartyNotices(): HTMLElement {
  const section = el<HTMLDetailsElement>('<details class="cv-notices"><summary></summary><pre class="cv-notices-text" tabindex="0"></pre></details>');
  const summary = q<HTMLElement>(section, 'summary');
  const text = q<HTMLElement>(section, '.cv-notices-text');
  let state: 'idle' | 'loading' | 'shown' | 'failed' = 'idle';
  const paint = (): void => {
    setText(summary, t('Third-party notices'));
    if (state === 'loading' || state === 'idle') setText(text, t('Loading...'));
    if (state === 'failed') setText(text, t('The notices could not be loaded. THIRD-PARTY-NOTICES.txt beside the app holds the same text.'));
  };
  paint();
  onLanguage(paint);
  section.addEventListener('toggle', () => {
    if (!section.open || state === 'loading' || state === 'shown') return;
    state = 'loading';
    paint();
    noticesText()
      .then((body) => { state = 'shown'; setText(text, body); })
      .catch(() => { state = 'failed'; paint(); });
  });
  return section;
}
