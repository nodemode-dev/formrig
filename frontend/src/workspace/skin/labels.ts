import { setText } from '../../ui/dom';
import { t } from '../../ui/i18n';

export const opt = (value: string, label: string): string => `<option value="${value}" data-t="${label}"></option>`;

export const row = (label: string, inner: string): string => `<label class="frg-ws-kv"><span class="frg-ws-k" data-t="${label}"></span>${inner}</label>`;

export function applyLabels(root: ParentNode): void {
  root.querySelectorAll<HTMLElement>('[data-t]').forEach((n) => setText(n, t(n.dataset.t ?? '')));
}
