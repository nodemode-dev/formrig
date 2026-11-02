import './ai.css';
import type { ShellDeps } from '../../shell/deps';
import { q } from '../../ui/dom';
import type { DocSummary } from '../types';
import { AiController } from './controller';
import { AiPane } from './pane';

export interface AiHandle { setSummary(s: DocSummary | null): void }

export function mountAi(skeletonPane: HTMLElement, deps: ShellDeps, showSkin: () => void): AiHandle {
  const ctl = new AiController(deps);
  new AiPane(q(skeletonPane, '[data-host="ai-models"]'), ctl, { openPrefs: () => deps.commands.run('app.prefs.AI Models'), showSkin });
  void ctl.init();
  return { setSummary: (s) => { void ctl.setSummary(s); } };
}
