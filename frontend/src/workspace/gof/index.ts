import './gof.css';
import type { ShellDeps } from '../../shell/deps';
import { GofController } from './controller';
import { Inbox } from './inbox';
import { SendPane } from './send-pane';
import { TARGETS } from './types';
import type { DocSummary } from '../types';

export interface GofHandle { setSummary(s: DocSummary | null): void }

export function mountGof(sendHost: HTMLElement, deps: ShellDeps): GofHandle {
  const gof = new GofController(deps);
  deps.commands.add(...TARGETS.map((x) => ({
    id: `file.send.${x.id}`,
    label: x.label,
    icon: 'export',
    enabled: () => gof.hasMesh && !gof.busy,
    run: () => gof.send(x.id),
  })));
  new SendPane(sendHost, gof);
  const slot = document.querySelector<HTMLElement>('[data-slot="received"]');
  if (slot) new Inbox(slot, gof);
  gof.start();
  return {
    setSummary: (s) => gof.setMesh(!!s && s.meshes.length > 0, !!s?.skeleton && s.skeleton.joints.length > 0),
  };
}
