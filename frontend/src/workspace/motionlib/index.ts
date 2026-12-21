import './motionlib.css';
import type { ShellDeps } from '../../shell/deps';
import { q, setDisabled, setText, setTitle } from '../../ui/dom';
import { onLanguage, t } from '../../ui/i18n';
import type { ClipStrip } from '../pose/clipstrip';
import type { DocSummary } from '../types';
import type { Viewport } from '../viewport';
import { MotionController } from './controller';
import { mlIcon } from './icons';
import { MotionPanel } from './panel';

export interface MotionLibHandle { setSummary(s: DocSummary | null): void }

export function mountMotionLib(main: HTMLElement, deps: ShellDeps, clips: ClipStrip, viewport: Viewport): MotionLibHandle {
  const strip = q(main, '.frg-ws-clips');
  const button = document.createElement('button');
  button.type = 'button';
  button.className = 'frg-ws-act';
  button.dataset.act = 'motionlib';
  button.setAttribute('aria-haspopup', 'dialog');
  button.setAttribute('aria-expanded', 'false');
  button.innerHTML = `${mlIcon('library')}<span></span>`;
  q(strip, '[data-act="retarget"]').after(button);
  const ctl = new MotionController(deps, clips, () => viewport.redraw());
  const panel = new MotionPanel(button, ctl);
  const usable = (id: string): boolean => ctl.hasDoc && ctl.has(id) && ctl.busy === '';
  deps.commands.add(
    { id: 'motion.library.open', label: 'Retarget from Motion Library...', group: 'motion', enabled: () => usable('motion.library.retarget'), run: () => { if (!panel.isOpen) panel.open(); } },
    { id: 'motion.loop.current', label: 'Loop Clip', group: 'motion', enabled: () => usable('motion.loop') && !!clips.player.state.clip, run: () => ctl.loop() },
  );
  const label = q(button, 'span:not(.icon)');
  const paint = (): void => {
    setText(label, t('Motion library'));
    setTitle(button, t('Retarget a clip from the motion library onto this character'));
    setDisabled(button, !ctl.hasDoc || !ctl.has('motion.library'));
  };
  ctl.onChange(paint);
  onLanguage(paint);
  paint();
  return { setSummary: (s) => ctl.setSummary(s) };
}
