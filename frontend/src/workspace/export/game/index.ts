import type { ShellDeps } from '../../../shell/deps';
import type { RigController } from '../../rig';
import { GameExportController } from './controller';
import { GameExportPane } from './pane';

export function mountGameExport(host: HTMLElement, deps: ShellDeps, rig: RigController): GameExportController {
  const ctl = new GameExportController(deps, rig);
  new GameExportPane(host, ctl);
  return ctl;
}
