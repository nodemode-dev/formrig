import { el, setHidden, setText } from './dom';
import { icon } from './icons';

export function enhanceSelect(select: HTMLSelectElement, opts: { search?: string; onHover?: (value: string | null) => void } = {}): void {
  const btn = el<HTMLButtonElement>(`<button class="cv-dd-btn" type="button" aria-haspopup="listbox"><span class="cv-dd-label"></span>${icon('chevronDown', 12)}</button>`);
  const pop = el(`<div class="cv-dd-pop" role="listbox" hidden>${opts.search ? '<input class="cv-dd-search" type="search">' : ''}<div class="cv-dd-list"></div></div>`);
  const list = pop.querySelector('.cv-dd-list') as HTMLElement, search = pop.querySelector('.cv-dd-search') as HTMLInputElement | null;
  if (search) { search.placeholder = opts.search as string; search.setAttribute('aria-label', opts.search as string); }
  btn.setAttribute('aria-label', select.getAttribute('aria-label') ?? '');
  for (const c of Array.from(select.classList)) if (c !== 'cv-dd-native') btn.classList.add(c);
  new MutationObserver(() => label()).observe(select, { childList: true, subtree: true });
  btn.title = select.title;
  select.classList.add('cv-dd-native');
  select.after(btn);
  let picked = 0;
  const label = (): void => { setText(btn.querySelector('.cv-dd-label') as HTMLElement, select.selectedOptions[0]?.textContent ?? ''); btn.disabled = select.disabled; };
  const proto = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value') as PropertyDescriptor;
  Object.defineProperty(select, 'value', { configurable: true, get() { return proto.get?.call(select); }, set(v) { proto.set?.call(select, v); label(); } });
  const disabled = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'disabled') as PropertyDescriptor;
  Object.defineProperty(select, 'disabled', { configurable: true, get() { return disabled.get?.call(select); }, set(v) { disabled.set?.call(select, v); label(); } });
  select.addEventListener('change', label);
  type Entry = { o: HTMLOptionElement; item: HTMLButtonElement; head: HTMLElement | null; group: HTMLOptGroupElement | null };
  let entries: Entry[] = [];
  let dirty = true;
  new MutationObserver(() => { dirty = true; }).observe(select, { childList: true, subtree: true, characterData: true, attributes: true, attributeFilter: ['hidden', 'label'] });
  const visible = (): HTMLElement[] => entries.filter((e) => !e.item.hidden).map((e) => e.item);
  const build = (): void => {
    dirty = false;
    list.textContent = '';
    entries = [];
    for (const node of Array.from(select.children)) {
      const group = node instanceof HTMLOptGroupElement ? node : null, options = group ? Array.from(group.children) as HTMLOptionElement[] : [node as HTMLOptionElement];
      let head: HTMLElement | null = null;
      if (group) { head = el('<div class="cv-dd-head"></div>'); list.appendChild(head); }
      for (const o of options) {
        const item = el<HTMLButtonElement>(`<button class="cv-dd-item" type="button" role="option"><span></span>${icon('check', 14)}</button>`);
        item.addEventListener('click', () => { if (select.value !== o.value) { select.value = o.value; select.dispatchEvent(new Event('change', { bubbles: true })); } close(); });
        item.addEventListener('pointerenter', () => { picked = visible().indexOf(item); mark(); opts.onHover?.(o.value); });
        list.appendChild(item);
        entries.push({ o, item, head, group });
      }
    }
  };
  const fill = (): void => {
    if (dirty) build();
    const q = search?.value.trim().toLowerCase() ?? '';
    const live = new Set<HTMLElement>();
    for (const e of entries) {
      const text = e.o.textContent ?? '', chosen = e.o.value === select.value;
      setText(e.item.querySelector('span') as HTMLElement, text);
      e.item.dataset.value = e.o.value;
      e.item.classList.toggle('is-chosen', chosen);
      e.item.setAttribute('aria-selected', String(chosen));
      const show = !e.o.hidden && (!q || text.toLowerCase().includes(q));
      setHidden(e.item, !show);
      if (show && e.head) live.add(e.head);
    }
    for (const e of entries) if (e.head && e.group) { setText(e.head, e.group.label); setHidden(e.head, !!q || !live.has(e.head)); }
    const items = visible();
    picked = Math.max(0, items.findIndex((i) => i.classList.contains('is-chosen')));
    if (q) picked = 0;
    mark();
  };
  const mark = (): void => { visible().forEach((i, n) => i.classList.toggle('is-picked', n === picked)); };
  const outside = (e: Event): void => { if (!pop.contains(e.target as Node) && !btn.contains(e.target as Node)) close(); };
  const close = (): void => {
    document.removeEventListener('pointerdown', outside, true);
    setHidden(pop, true);
    pop.remove();
    btn.setAttribute('aria-expanded', 'false');
    opts.onHover?.(null);
  };
  const open = (): void => {
    if (search) search.value = '';
    fill();
    const first = visible()[0];
    if (!first) return;
    (document.getElementById('overlay-root') ?? document.body).appendChild(pop);
    document.addEventListener('pointerdown', outside, true);
    setHidden(pop, false);
    btn.setAttribute('aria-expanded', 'true');
    const r = btn.getBoundingClientRect(), h = pop.offsetHeight;
    pop.style.minWidth = `${Math.round(r.width)}px`;
    pop.style.left = `${Math.round(Math.min(r.left, window.innerWidth - pop.offsetWidth - 4))}px`;
    pop.style.top = `${Math.round(r.bottom + 4 + h <= window.innerHeight - 4 ? r.bottom + 4 : Math.max(4, r.top - 4 - h))}px`;
    (search ?? (list.querySelector('.is-chosen') as HTMLElement | null) ?? first).focus();
    (list.querySelector('.is-chosen') as HTMLElement | null)?.scrollIntoView({ block: 'nearest' });
  };
  btn.addEventListener('click', () => (pop.hidden ? open() : close()));
  search?.addEventListener('input', () => { fill(); opts.onHover?.(null); });
  list.addEventListener('pointerleave', () => opts.onHover?.(null));
  pop.addEventListener('keydown', (e) => {
    const items = visible();
    if (e.key === 'Escape') { e.preventDefault(); close(); btn.focus(); return; }
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); if (items.length) { picked = (picked + (e.key === 'ArrowDown' ? 1 : items.length - 1)) % items.length; mark(); items[picked].scrollIntoView({ block: 'nearest' }); opts.onHover?.(items[picked].dataset.value ?? null); } return; }
    if (e.key === 'Enter') { e.preventDefault(); items[picked]?.click(); }
  });
  new MutationObserver(() => setHidden(btn, !!select.hidden)).observe(select, { attributes: true, attributeFilter: ['hidden'] });
  setHidden(btn, !!select.hidden);
  label();
}

export function enhanceAllSelects(root: ParentNode = document): void {
  const pick = (n: ParentNode): void => {
    for (const s of Array.from(n.querySelectorAll<HTMLSelectElement>('select:not(.cv-dd-native):not([multiple]):not([size])'))) enhanceSelect(s);
  };
  pick(root);
  new MutationObserver((records) => {
    for (const r of records) for (const node of Array.from(r.addedNodes)) {
      if (!(node instanceof HTMLElement)) continue;
      if (node instanceof HTMLSelectElement) { if (!node.classList.contains('cv-dd-native') && !node.multiple && !node.hasAttribute('size')) enhanceSelect(node); }
      else pick(node);
    }
  }).observe(document.body, { childList: true, subtree: true });
}
