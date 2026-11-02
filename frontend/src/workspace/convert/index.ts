import './convert.css';
import type { ShellDeps } from '../../shell/deps';
import { q } from '../../ui/dom';
import type { DocSummary } from '../types';
import { ConvertCard } from './card';
import { ConvertController } from './controller';
import { MapPane } from './map-pane';

export interface ConvertHandle { setSummary(s: DocSummary | null): void }

export function mountConvert(checkPane: HTMLElement, skeletonPane: HTMLElement, deps: ShellDeps, select: (index: number) => void): ConvertHandle {
  const ctl = new ConvertController(deps);
  new ConvertCard(q(checkPane, '[data-host="convert-card"]'), ctl);
  new MapPane(q(skeletonPane, '[data-host="convert-map"]'), ctl, select);
  return { setSummary: (s) => ctl.setSummary(s) };
}
