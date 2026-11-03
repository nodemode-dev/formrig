import './skin/layers.css';
import type { ShellDeps } from '../shell/deps';
import { q, setClass, setDisabled, setText, setTitle, setValue } from '../ui/dom';
import { onLanguage, t } from '../ui/i18n';
import { applyLabels, opt, row } from './skin/labels';
import type { DocSummary } from './types';

const UNITS: Array<[string, string]> = [['m', 'Metres'], ['cm', 'Centimetres'], ['mm', 'Millimetres'], ['in', 'Inches'], ['ft', 'Feet']];
const SHORT: Record<string, string> = { m: 'm', cm: 'cm', mm: 'mm', in: 'in', ft: 'ft' };
const SOURCE: Record<string, string> = { default: 'Default', declared: 'From the file', detected: 'Found from the model size', user: 'Set by you' };

interface Units {
  name: string;
  perUnit: number;
  source: string;
  detectedName: string;
  detectedPer: number;
  extent: number;
  extentM: number;
}

const rec = (v: unknown): Record<string, unknown> => (v && typeof v === 'object' && !Array.isArray(v) ? (v as Record<string, unknown>) : {});
const num = (v: unknown, d = 0): number => (typeof v === 'number' && Number.isFinite(v) ? v : d);
const str = (v: unknown, d = ''): string => (typeof v === 'string' ? v : d);

function read(raw: unknown): Units {
  const r = rec(raw);
  const d = rec(r.detected);
  return {
    name: str(r.name, 'm'),
    perUnit: num(r.metres_per_unit, 1),
    source: str(r.source, 'default'),
    detectedName: str(d.name, 'm'),
    detectedPer: num(d.metres_per_unit, 1),
    extent: num(r.extent),
    extentM: num(r.extent_m),
  };
}

const trim = (n: number): string => String(Number(n.toPrecision(6)));

export class UnitsCard {
  private readonly unit: HTMLSelectElement;
  private readonly per: HTMLInputElement;
  private readonly source: HTMLElement;
  private readonly size: HTMLElement;
  private readonly detect: HTMLButtonElement;
  private readonly note: HTMLElement;
  private info: Units | null = null;
  private available: boolean | null = null;
  private has = false;
  private busy = false;
  private error = '';
  private ticket = 0;

  constructor(host: HTMLElement, private readonly deps: ShellDeps) {
    host.insertAdjacentHTML('beforeend',
      '<div class="frg-ws-units">' +
      '<div class="frg-ws-head"><span class="frg-ws-head-l" data-t="Document units"></span></div>' +
      '<div class="frg-ws-block">' +
      row('One model unit is', `<select class="cv-input frg-ws-sel" data-native data-unit aria-label="One model unit is">${UNITS.map(([v, l]) => opt(v, l)).join('')}<option value="custom" hidden></option></select>`) +
      row('Metres per unit', '<input type="number" class="cv-input frg-ws-num" data-per min="0.000001" max="1000" step="any" aria-label="Metres per unit">') +
      '<div class="frg-ws-kv"><span class="frg-ws-k" data-t="Source"></span><span class="frg-ws-v" data-source></span></div>' +
      '<div class="frg-ws-kv"><span class="frg-ws-k" data-t="Model size"></span><span class="frg-ws-v" data-size></span></div>' +
      '<div class="frg-ws-actions"><button type="button" class="frg-ws-mini" data-detect><span data-t="Find from the model size"></span></button></div>' +
      '<div class="frg-ws-note frg-ws-units-note"></div>' +
      '</div>' +
      '</div>');
    this.unit = q(host, '[data-unit]');
    this.per = q(host, '[data-per]');
    this.source = q(host, '[data-source]');
    this.size = q(host, '[data-size]');
    this.detect = q(host, '[data-detect]');
    this.note = q(host, '.frg-ws-units-note');
    this.unit.addEventListener('change', () => { void this.apply({ unit: this.unit.value }); });
    this.per.addEventListener('change', () => {
      const v = Number(this.per.value);
      if (!Number.isFinite(v) || v <= 0 || v > 1000) { this.error = t('Enter a length above 0 and at most 1000 metres'); this.paint(); return; }
      void this.apply({ metres_per_unit: v });
    });
    this.detect.addEventListener('click', () => { void this.apply({ detect: true }); });
    onLanguage(() => { applyLabels(host); this.paint(); });
    applyLabels(host);
    this.paint();
  }

  setSummary(s: DocSummary | null): void {
    this.has = !!s && s.meshes.length > 0;
    if (!this.has) { this.info = null; this.paint(); return; }
    void this.load();
  }

  private async probe(): Promise<boolean> {
    if (this.available !== null) return this.available;
    try { this.available = (await this.deps.engine.catalogue()).commands.some((c) => c.id === 'doc.units'); } catch { this.available = false; }
    return this.available;
  }

  private async load(): Promise<void> {
    const mine = ++this.ticket;
    if (!(await this.probe())) { this.paint(); return; }
    try {
      const raw = await this.deps.engine.call<unknown>('doc.units', {});
      if (mine !== this.ticket) return;
      this.info = read(raw);
      this.error = '';
    } catch (err) {
      if (mine !== this.ticket) return;
      this.error = err instanceof Error ? err.message : String(err);
    }
    this.paint();
  }

  private async apply(args: Record<string, unknown>): Promise<void> {
    if (this.busy) return;
    this.busy = true;
    this.error = '';
    this.paint();
    const end = this.deps.status.working('Changing the units');
    try {
      await this.deps.engine.call('doc.units', args);
      this.info = read(await this.deps.engine.call<unknown>('doc.units', {}));
    } catch (err) {
      this.error = err instanceof Error ? err.message : String(err);
    } finally {
      end();
      this.busy = false;
      this.paint();
    }
  }

  private paint(): void {
    const i = this.info;
    const off = !this.has || !this.available || this.busy;
    if (i) {
      const known = UNITS.some(([v]) => v === i.name);
      const custom = this.unit.querySelector<HTMLOptionElement>('option[value="custom"]');
      if (custom) setText(custom, known ? '' : i.name);
      if (custom) custom.hidden = known;
      setValue(this.unit, known ? i.name : 'custom');
      setValue(this.per, trim(i.perUnit));
    }
    setDisabled(this.unit, off);
    setDisabled(this.per, off);
    setDisabled(this.detect, off);
    setText(this.source, i ? t(SOURCE[i.source] ?? i.source) : '-');
    setText(this.size, i && i.extent > 0 ? `${trim(i.extent)} ${SHORT[i.name] ?? i.name} · ${trim(i.extentM)} m` : '-');
    let line = this.error;
    if (!line && i && i.source !== 'user' && i.detectedName !== i.name && Math.abs(i.detectedPer - i.perUnit) > 1e-9) line = `${t('The model size suggests')} ${SHORT[i.detectedName] ?? i.detectedName}`;
    if (!line && this.available === false) line = t('This engine build cannot change the units');
    setText(this.note, line);
    setClass(this.note, 'is-error', !!this.error);
    setTitle(this.detect, i ? `${t('Found from the model size')}: ${t(UNITS.find(([v]) => v === i.detectedName)?.[1] ?? i.detectedName)}` : '');
  }
}
