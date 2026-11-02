const PATHS: Record<string, string> = {
  retarget: '<circle cx="5.500" cy="6" r="1.600"/><path d="M5.500 8v4.500M5.500 12.500L3.500 17M5.500 12.500L7.500 17"/><path d="M10 11h4M12.300 8.700L14.600 11l-2.300 2.300"/><circle cx="18.500" cy="6" r="1.600"/><path d="M18.500 8v4.500M18.500 12.500l-2 4.500M18.500 12.500l2 4.500"/>',
  ghost: '<circle cx="12" cy="5.500" r="1.800"/><path d="M12 7.500V14M12 14l-3 5M12 14l3 5M7 10.500l5-1.500 5 1.500" stroke-dasharray="2 2"/>',
  check: '<path d="M5 12.500l4.500 4.500L19 7.500"/>',
  reset: '<path d="M5 12a7 7 0 1 0 2.200-5.100M5 4.500V9h4.500"/>',
  close:'<path d="M6 6l12 12M18 6L6 18"/>',
  files: '<path d="M7 4.500h7l4 4v11H7z"/><path d="M14 4.500v4h4M10 13h5M10 16.500h5"/>',
};

export function rtIcon(name: string, size = 14): string {
  const body = PATHS[name] ?? '';
  return `<span class="icon" style="width:${size}px;height:${size}px" aria-hidden="true"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">${body}</svg></span>`;
}
