const PATHS: Record<string, string> = {
  audio: '<path d="M5 9.500v5M8.500 7v10M12 4.500v15M15.500 8v8M19 10.500v3"/>',
  volume: '<path d="M4.500 9.500h3L12 6v12l-4.500-3.500h-3z"/><path d="M15.500 9.500a3.500 3.500 0 0 1 0 5M18 7.500a6.500 6.500 0 0 1 0 9"/>',
  mute: '<path d="M4.500 9.500h3L12 6v12l-4.500-3.500h-3z"/><path d="M16 9.500l4 5M20 9.500l-4 5"/>',
  mouth: '<path d="M3.500 12c2.500-3 5-4 8.500-4s6 1 8.500 4c-2.500 3-5 4.500-8.500 4.500S6 15 3.500 12z"/><path d="M3.500 12h17"/>',
  speak: '<path d="M5 5.500h14a1.500 1.500 0 0 1 1.500 1.500v8a1.500 1.500 0 0 1-1.500 1.500h-7L8 20.500v-4H5A1.500 1.500 0 0 1 3.500 15V7A1.500 1.500 0 0 1 5 5.500z"/>',
};

export function lipIcon(name: string, size = 14): string {
  const body = PATHS[name] ?? '';
  return `<span class="icon" style="width:${size}px;height:${size}px" aria-hidden="true"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">${body}</svg></span>`;
}
