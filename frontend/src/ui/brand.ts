let copies = 0;

export function brandMark(size = 24, label = 'FormRig'): string {
  const id = `frg-mark-${++copies}`;
  return `<svg class="cv-mark" viewBox="0 0 24 24" width="${size}" height="${size}" role="img" aria-label="${label}">` +
    `<defs><linearGradient id="${id}" gradientUnits="userSpaceOnUse" x1="3" y1="21" x2="21" y2="3">` +
    '<stop offset="0" stop-color="#f97316"/><stop offset="0.35" stop-color="#ffb347"/><stop offset="0.7" stop-color="#e8577a"/><stop offset="1" stop-color="#7c5cff"/></linearGradient></defs>' +
    `<path d="M5.5 18.5L11 12.5L14 15.5L18.5 6" fill="none" stroke="url(#${id})" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"/>` +
    `<circle cx="5.5" cy="18.5" r="2.4" fill="url(#${id})"/><circle cx="11" cy="12.5" r="2.4" fill="url(#${id})"/><circle cx="14" cy="15.5" r="2.4" fill="url(#${id})"/><circle cx="18.5" cy="6" r="2.4" fill="url(#${id})"/>` +
    '</svg>';
}
