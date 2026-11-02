import './lipsync.css';
import type { ShellDeps } from '../../shell/deps';
import { q } from '../../ui/dom';
import type { ClipStrip } from '../pose/clipstrip';
import type { DocSummary } from '../types';
import { LipsyncController } from './controller';
import { CueLane } from './lane';
import { LipsyncPane } from './pane';

export interface LipsyncHandle { setSummary(s: DocSummary | null): void }

export function mountLipsync(main: HTMLElement, facePane: HTMLElement, deps: ShellDeps, clips: ClipStrip, redraw: () => void): LipsyncHandle {
  const host = q(facePane, '[data-host="face-lipsync"]');
  const ctl = new LipsyncController(deps, clips, host, redraw);
  const lane = new CueLane(q(main, '.frg-ws-clips'), clips.player, ctl.sync);
  const pane = new LipsyncPane(host, ctl);
  ctl.onChange(() => lane.setTracks(ctl.tracks));
  let was = false;
  clips.onSync = () => {
    const playing = clips.player.state.playing;
    if (playing && !was) redraw();
    was = playing;
    ctl.sync.update();
    lane.refresh();
    pane.paintSelection();
  };
  return { setSummary: (s) => ctl.setSummary(s) };
}
