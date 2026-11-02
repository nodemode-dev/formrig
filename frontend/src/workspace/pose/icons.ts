const PATHS: Record<string, string> = {
  play: '<path d="M8 5.500v13l11-6.500z" fill="currentColor"/>',
  pause: '<path d="M7.500 5.500h3v13h-3zM13.500 5.500h3v13h-3z" fill="currentColor"/>',
  stop: '<rect x="6.500" y="6.500" width="11" height="11" rx="1.500" fill="currentColor"/>',
  loop: '<path d="M4.500 11V9.500A2.500 2.500 0 0 1 7 7h11M15.500 4.200L18.300 7l-2.800 2.800"/><path d="M19.500 13v1.500A2.500 2.500 0 0 1 17 17H6M8.500 14.200L5.700 17l2.800 2.800"/>',
  rom: '<circle cx="12" cy="12" r="2"/><path d="M12 12L19 7.500M12 12L18.500 15.500M12 12L5 8"/>',
  clips: '<rect x="3.500" y="6" width="17" height="12" rx="2"/><path d="M8 6v12M16 6v12M3.500 10.500H8M16 10.500h4.500M3.500 14H8M16 14h4.500"/>',
  library: '<path d="M5 4.500h4v15H5zM11 4.500h4v15h-4z"/><path d="M17.200 5.700l3.600 1-3.200 12.200-3.600-1"/>',
};

export function poseIcon(name: string, size = 14): string {
  const body = PATHS[name] ?? '';
  const filled = body.includes('fill="currentColor"') && !body.includes('<circle');
  const attrs = filled ? 'fill="none"' : 'fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"';
  return `<span class="icon" style="width:${size}px;height:${size}px" aria-hidden="true"><svg viewBox="0 0 24 24" ${attrs}>${body}</svg></span>`;
}
