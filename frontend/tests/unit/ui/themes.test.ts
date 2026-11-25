import { beforeEach, describe, expect, it, vi } from 'vitest';
import {
  APPEARANCE,
  DEFAULT_ACCENT,
  DEFAULT_INTENSITY,
  DEFAULT_THEME,
  STORAGE_KEY,
  THEMES,
  applyTheme,
  readChoice,
  saveChoice,
  setAccent,
  setIntensity,
  setTheme,
  themeSwatchesHtml,
} from '@src/ui/themes';

const style = (name: string): string => document.documentElement.style.getPropertyValue(name);

beforeEach(() => {
  localStorage.clear();
  document.documentElement.removeAttribute('style');
  document.body.className = '';
});

describe('THEMES', () => {
  it('contains the default theme', () => {
    expect(THEMES[DEFAULT_THEME]).toBeDefined();
  });

  it('gives every theme a label and the core colour variables', () => {
    const core = ['--bg-primary', '--bg-secondary', '--bg-tertiary', '--border-color', '--text-primary', '--text-secondary', '--text-muted', '--canvas-bg'];
    for (const [id, theme] of Object.entries(THEMES)) {
      expect(theme.label.length, id).toBeGreaterThan(0);
      for (const v of core) expect(theme.vars[v], `${id} ${v}`).toBeTruthy();
    }
  });

  it('keeps theme labels unique', () => {
    const labels = Object.values(THEMES).map((t) => t.label);
    expect(new Set(labels).size).toBe(labels.length);
  });

  it('marks a light theme with a lighter background than a dark one', () => {
    const lum = (hex: string): number => parseInt(hex.slice(1, 3), 16);
    expect(lum(THEMES['light']?.vars['--bg-primary'] as string)).toBeGreaterThan(lum(THEMES['studio']?.vars['--bg-primary'] as string));
    expect(THEMES['light']?.light).toBe(true);
    expect(THEMES['studio']?.light).toBeUndefined();
  });
});

describe('readChoice', () => {
  it('returns the defaults when nothing is stored', () => {
    expect(readChoice()).toEqual({ theme: DEFAULT_THEME, accentColor: DEFAULT_ACCENT, intensity: DEFAULT_INTENSITY });
  });

  it('reads a stored current format choice', () => {
    localStorage.setItem(STORAGE_KEY, JSON.stringify({ appearance: APPEARANCE, theme: 'midnight', accentColor: '#112233', intensity: 0.4 }));
    expect(readChoice()).toEqual({ theme: 'midnight', accentColor: '#112233', intensity: 0.4 });
  });

  it('clamps a stored intensity', () => {
    localStorage.setItem(STORAGE_KEY, JSON.stringify({ appearance: APPEARANCE, theme: 'forest', intensity: 9 }));
    expect(readChoice().intensity).toBe(1.5);
    localStorage.setItem(STORAGE_KEY, JSON.stringify({ appearance: APPEARANCE, theme: 'forest', intensity: -2 }));
    expect(readChoice().intensity).toBe(0);
    localStorage.setItem(STORAGE_KEY, JSON.stringify({ appearance: APPEARANCE, theme: 'forest', intensity: 'high' }));
    expect(readChoice().intensity).toBe(DEFAULT_INTENSITY);
  });

  it('ignores the intensity of the previous format', () => {
    localStorage.setItem(STORAGE_KEY, JSON.stringify({ appearance: 2, theme: 'forest', accentColor: '#abcdef', intensity: 0.2 }));
    expect(readChoice()).toEqual({ theme: 'forest', accentColor: '#abcdef', intensity: DEFAULT_INTENSITY });
  });

  it('falls back to the default theme for an unknown theme name', () => {
    localStorage.setItem(STORAGE_KEY, JSON.stringify({ appearance: APPEARANCE, theme: 'nonexistent', accentColor: '#123456' }));
    const c = readChoice();
    expect(c.theme).toBe(DEFAULT_THEME);
    expect(c.accentColor).toBe('#123456');
  });

  it('uses the default accent when the stored one is empty', () => {
    localStorage.setItem(STORAGE_KEY, JSON.stringify({ appearance: APPEARANCE, theme: 'forest', accentColor: '' }));
    expect(readChoice().accentColor).toBe(DEFAULT_ACCENT);
  });

  it('ignores a stored value from an unknown format', () => {
    localStorage.setItem(STORAGE_KEY, JSON.stringify({ appearance: 1, theme: 'forest' }));
    expect(readChoice().theme).toBe(DEFAULT_THEME);
    localStorage.setItem(STORAGE_KEY, JSON.stringify({ theme: 'forest' }));
    expect(readChoice().theme).toBe(DEFAULT_THEME);
  });

  it('falls back to the defaults and logs when storage holds corrupt JSON', () => {
    const err = vi.spyOn(console, 'error').mockImplementation(() => {});
    localStorage.setItem(STORAGE_KEY, '{broken');
    expect(readChoice().theme).toBe(DEFAULT_THEME);
    expect(err).toHaveBeenCalledTimes(1);
  });
});

describe('saveChoice', () => {
  it('stores the choice with the current format marker', () => {
    saveChoice({ theme: 'ocean', accentColor: '#00ff00', intensity: 0.7 });
    const stored = JSON.parse(localStorage.getItem(STORAGE_KEY) as string);
    expect(stored).toMatchObject({ theme: 'ocean', accentColor: '#00ff00', intensity: 0.7, appearance: APPEARANCE });
  });

  it('keeps unrelated stored settings', () => {
    localStorage.setItem(STORAGE_KEY, JSON.stringify({ other: 'kept', theme: 'forest' }));
    saveChoice({ theme: 'rose', accentColor: '#ffffff' });
    const stored = JSON.parse(localStorage.getItem(STORAGE_KEY) as string);
    expect(stored.other).toBe('kept');
    expect(stored.theme).toBe('rose');
  });

  it('round trips through readChoice', () => {
    saveChoice({ theme: 'terminal', accentColor: '#33ff33', intensity: 1.2 });
    expect(readChoice()).toEqual({ theme: 'terminal', accentColor: '#33ff33', intensity: 1.2 });
  });

  it('logs instead of throwing when storage refuses', () => {
    const err = vi.spyOn(console, 'error').mockImplementation(() => {});
    const refuse = vi.spyOn(localStorage, 'setItem').mockImplementation(() => { throw new Error('full'); });
    try {
      expect(() => saveChoice({ theme: 'rose', accentColor: '#fff' })).not.toThrow();
      expect(err).toHaveBeenCalled();
    } finally {
      refuse.mockRestore();
    }
  });
});

describe('applyTheme', () => {
  it('writes the theme variables on the document root', () => {
    applyTheme({ theme: 'midnight', accentColor: '#ff0000' });
    expect(style('--bg-primary')).toBe(THEMES['midnight']?.vars['--bg-primary']);
    expect(style('--text-primary')).toBe(THEMES['midnight']?.vars['--text-primary']);
  });

  it('toggles the light class on the body', () => {
    applyTheme({ theme: 'light', accentColor: '#ff0000' });
    expect(document.body.classList.contains('theme-light')).toBe(true);
    applyTheme({ theme: 'midnight', accentColor: '#ff0000' });
    expect(document.body.classList.contains('theme-light')).toBe(false);
  });

  it('falls back to the default theme for an unknown name', () => {
    applyTheme({ theme: 'missing', accentColor: '#ff0000' });
    expect(style('--bg-primary')).toBe(THEMES[DEFAULT_THEME]?.vars['--bg-primary']);
  });

  it('uses the secondary background for nodes when a theme sets none', () => {
    expect(THEMES['midnight']?.vars['--bg-node']).toBeUndefined();
    applyTheme({ theme: 'midnight', accentColor: '#ff0000' });
    expect(style('--bg-node')).toBe(THEMES['midnight']?.vars['--bg-secondary']);
  });

  it('keeps an explicit node background', () => {
    applyTheme({ theme: 'studio', accentColor: '#ff0000' });
    expect(style('--bg-node')).toBe(THEMES['studio']?.vars['--bg-node']);
  });

  it('derives accent variables from the accent colour', () => {
    applyTheme({ theme: 'studio', accentColor: '#336699' });
    expect(style('--accent-color')).toBe('#336699');
    expect(style('--accent-color-dim')).toBe('#33669933');
    expect(style('--accent-tint')).toBe('rgba(51,102,153,0.06)');
    expect(style('--accent-tint-strong')).toBe('rgba(51,102,153,0.1)');
  });

  it('expands a three digit accent colour', () => {
    applyTheme({ theme: 'studio', accentColor: '#f80' });
    expect(style('--accent-tint')).toBe('rgba(255,136,0,0.06)');
  });

  it('uses the default orange tint for an unreadable accent colour', () => {
    applyTheme({ theme: 'studio', accentColor: 'zzzzzz' });
    expect(style('--accent-tint')).toBe('rgba(249,115,22,0.06)');
  });

  it('clamps the accent intensity', () => {
    applyTheme({ theme: 'studio', accentColor: '#ff0000', intensity: 5 });
    expect(style('--accent-intensity')).toBe('1.5');
    applyTheme({ theme: 'studio', accentColor: '#ff0000', intensity: -1 });
    expect(style('--accent-intensity')).toBe('0');
    applyTheme({ theme: 'studio', accentColor: '#ff0000', intensity: Number.NaN });
    expect(style('--accent-intensity')).toBe(String(DEFAULT_INTENSITY));
    applyTheme({ theme: 'studio', accentColor: '#ff0000' });
    expect(style('--accent-intensity')).toBe(String(DEFAULT_INTENSITY));
  });

  it('uses a softer shadow for light themes', () => {
    applyTheme({ theme: 'light', accentColor: '#ff0000' });
    const light = style('--shadow-lg');
    applyTheme({ theme: 'studio', accentColor: '#ff0000' });
    expect(style('--shadow-lg')).not.toBe(light);
  });

  it('reads the saved choice when called without one', () => {
    saveChoice({ theme: 'forest', accentColor: '#abcdef', intensity: 0.5 });
    applyTheme();
    expect(style('--bg-primary')).toBe(THEMES['forest']?.vars['--bg-primary']);
    expect(style('--accent-color')).toBe('#abcdef');
    expect(style('--accent-intensity')).toBe('0.5');
  });
});

describe('setters', () => {
  it('setTheme saves, applies and announces the change', () => {
    const seen: string[] = [];
    document.addEventListener('nm:ui-settings-changed', (e) => seen.push((e as CustomEvent<{ key: string }>).detail.key), { once: true });
    setTheme('ocean');
    expect(readChoice().theme).toBe('ocean');
    expect(style('--bg-primary')).toBe(THEMES['ocean']?.vars['--bg-primary']);
    expect(seen).toEqual(['theme']);
  });

  it('setAccent keeps the theme and announces the accent key', () => {
    setTheme('rose');
    const seen: string[] = [];
    document.addEventListener('nm:ui-settings-changed', (e) => seen.push((e as CustomEvent<{ key: string }>).detail.key), { once: true });
    setAccent('#0000ff');
    expect(readChoice()).toMatchObject({ theme: 'rose', accentColor: '#0000ff' });
    expect(style('--accent-color')).toBe('#0000ff');
    expect(seen).toEqual(['accentColor']);
  });

  it('setIntensity clamps before saving', () => {
    setIntensity(10);
    expect(readChoice().intensity).toBe(1.5);
    setIntensity(-5);
    expect(readChoice().intensity).toBe(0);
    expect(style('--accent-intensity')).toBe('0');
  });
});

describe('themeSwatchesHtml', () => {
  it('renders one button per theme and marks the active one', () => {
    const host = document.createElement('div');
    host.innerHTML = themeSwatchesHtml('forest', '#ff0000');
    const buttons = host.querySelectorAll('button');
    expect(buttons).toHaveLength(Object.keys(THEMES).length);
    const active = host.querySelectorAll('.is-active');
    expect(active).toHaveLength(1);
    expect((active[0] as HTMLElement).dataset.themeId).toBe('forest');
    expect((active[0] as HTMLElement).style.borderColor).not.toBe('');
  });

  it('defaults to the saved theme', () => {
    saveChoice({ theme: 'ocean', accentColor: '#ff0000' });
    const host = document.createElement('div');
    host.innerHTML = themeSwatchesHtml();
    expect((host.querySelector('.is-active') as HTMLElement).dataset.themeId).toBe('ocean');
  });
});
