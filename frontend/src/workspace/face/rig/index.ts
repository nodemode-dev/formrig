import type { ShellDeps } from '../../../shell/deps';
import type { ClipStrip } from '../../pose/clipstrip';
import type { RigController } from '../../rig';
import { FaceRigController } from './controller';
import { FaceRigPane } from './pane';

export function mountFaceRig(host: HTMLElement, deps: ShellDeps, rig: RigController, clips: ClipStrip, redraw: () => void): FaceRigController {
  const ctl = new FaceRigController(deps, rig, clips, redraw);
  new FaceRigPane(host, ctl);
  return ctl;
}
