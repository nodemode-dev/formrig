import './retarget.css';
import type { ShellDeps } from '../../shell/deps';
import { q, setDisabled, setText, setTitle } from '../../ui/dom';
import { onLanguage, t } from '../../ui/i18n';
import type { ClipStrip } from '../pose/clipstrip';
import type { DocSummary } from '../types';
import type { Viewport } from '../viewport';
import { RetargetController } from './controller';
import { GhostOverlay } from './ghost';
import { rtIcon } from './icons';
import { RetargetPanel } from './panel';

export interface RetargetHandle { setSummary(s: DocSummary | null): void }

export function mountRetarget(main: HTMLElement, deps: ShellDeps, clips: ClipStrip, viewport: Viewport): RetargetHandle {
  const strip = q(main, '.frg-ws-clips');
  const button = document.createElement('button');
  button.type = 'button';
  button.className = 'frg-ws-act';
  button.dataset.act = 'retarget';
  button.setAttribute('aria-haspopup', 'dialog');
  button.setAttribute('aria-expanded', 'false');
  button.innerHTML = `${rtIcon('retarget')}<span></span>`;
  q(strip, '[data-act="library"]').after(button);
  const ctl = new RetargetController(deps, clips, () => viewport.redraw());
  new RetargetPanel(button, ctl);
  const ghost = new GhostOverlay(viewport.poseHost(), deps, clips.player, ctl);
  const prevModel = viewport.onModel;
  viewport.onModel = (root, list, joints) => { prevModel?.(root, list, joints); ghost.onModel(); };
  const prevFrame = viewport.onFrame;
  viewport.onFrame = () => { const animating = prevFrame?.() ?? false; ghost.onFrame(); return animating; };
  const label = q(button, 'span:not(.icon)');
  const paint = (): void => {
    setText(label, t('Retarget'));
    setTitle(button, t('Retarget an animation onto this skeleton'));
    setDisabled(button, !ctl.hasDoc);
  };
  ctl.onChange(paint);
  onLanguage(paint);
  paint();
  return { setSummary: (s) => ctl.setSummary(s) };
}
