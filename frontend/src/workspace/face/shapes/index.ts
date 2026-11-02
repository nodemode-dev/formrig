import type { ShellDeps } from '../../../shell/deps';
import type { Viewport } from '../../viewport';
import { ShapesController } from './controller';
import { ShapesPane } from './pane';
import { SculptTool } from './sculpt';

export function mountShapes(host: HTMLElement, deps: ShellDeps, viewport: Viewport, leaveMode: () => void): ShapesController {
  const ctl = new ShapesController(deps);
  ctl.preview.bind(() => viewport.redraw());
  new ShapesPane(host, ctl);
  const sculpt = new SculptTool(viewport.paintHost(), ctl, leaveMode);
  const prevModel = viewport.onModel;
  viewport.onModel = (root, clips, joints) => {
    prevModel?.(root, clips, joints);
    sculpt.drop();
    ctl.preview.reset();
    ctl.preview.apply();
  };
  const prevFrame = viewport.onFrame;
  viewport.onFrame = () => {
    const animating = prevFrame?.() ?? false;
    ctl.preview.apply();
    return animating;
  };
  return ctl;
}
