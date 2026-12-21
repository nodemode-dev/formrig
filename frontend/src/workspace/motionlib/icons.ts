const PATHS: Record<string, string> = {
  library: '<rect x="4" y="5" width="16" height="14" rx="1.500"/><path d="M4 9h16M4 15h16M8 5v14M16 5v14"/>',
  retarget: '<circle cx="5.500" cy="6" r="1.600"/><path d="M5.500 8v4.500M5.500 12.500L3.500 17M5.500 12.500L7.500 17"/><path d="M10 11h4M12.300 8.700L14.600 11l-2.300 2.300"/><circle cx="18.500" cy="6" r="1.600"/><path d="M18.500 8v4.500M18.500 12.500l-2 4.500M18.500 12.500l2 4.500"/>',
  idle: '<circle cx="12" cy="5.500" r="1.800"/><path d="M12 7.500V14M12 14l-3 5M12 14l3 5M8 10.500h8"/>',
  loop: '<path d="M5 12a5 5 0 0 1 5-5h7M17 7l-2.500-2.500M17 7l-2.500 2.500M19 12a5 5 0 0 1-5 5H7M7 17l2.500 2.500M7 17l2.500-2.500"/>',
  download: '<path d="M12 4.500v10M7.500 10.500L12 15l4.500-4.500M5 19h14"/>',
  trash: '<path d="M5 7h14M10 7V5h4v2M7 7l1 12h8l1-12M10 11v5M14 11v5"/>',
  close: '<path d="M6 6l12 12M18 6L6 18"/>',
};

export function mlIcon(name: string, size = 14): string {
  const body = PATHS[name] ?? '';
  return `<span class="icon" style="width:${size}px;height:${size}px" aria-hidden="true"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">${body}</svg></span>`;
}
