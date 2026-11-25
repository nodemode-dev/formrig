import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { es } from '@src/ui/i18n/es';
import { esMX } from '@src/ui/i18n/es-MX';
import { ru } from '@src/ui/i18n/ru';

type Mod = typeof import('@src/ui/i18n');

async function fresh(saved?: string): Promise<Mod> {
  localStorage.clear();
  if (saved) localStorage.setItem('formrig.prefs', JSON.stringify({ language: saved }));
  vi.resetModules();
  return (await import('@src/ui/i18n')) as Mod;
}

beforeEach(() => {
  document.body.replaceWith(document.createElement('body'));
  document.documentElement.removeAttribute('lang');
  document.documentElement.removeAttribute('dir');
});

afterEach(() => {
  localStorage.clear();
});

describe('t in English', () => {
  it('returns the text unchanged', async () => {
    const i = await fresh();
    expect(i.language()).toBe('en');
    expect(i.t('Save')).toBe('Save');
    expect(i.t('Some text nobody translated...')).toBe('Some text nobody translated...');
  });
});

describe('t after switching language', () => {
  it('translates known text and leaves unknown text alone', async () => {
    const i = await fresh();
    await i.setLanguage('es');
    expect(i.language()).toBe('es');
    expect(i.t('Save')).toBe(es['Save']);
    expect(i.t('Save')).not.toBe('Save');
    expect(i.t('This sentence is in no table')).toBe('This sentence is in no table');
  });

  it('keeps a trailing colon on a translation found without it', async () => {
    const i = await fresh();
    await i.setLanguage('es');
    expect(i.t('Save:')).toBe(`${es['Save']}:`);
  });

  it('keeps a trailing ellipsis on a translation found without it', async () => {
    const i = await fresh();
    await i.setLanguage('es');
    expect(i.t('Save...')).toBe(`${es['Save']}...`);
  });

  it('uses a full key with an ellipsis when the stem has no entry', async () => {
    const i = await fresh();
    await i.setLanguage('es');
    expect(es['Claude is working...']).toBeDefined();
    expect(i.t('Claude is working...')).toBe(es['Claude is working...']);
  });

  it('does not treat a double colon as a colon suffix', async () => {
    const i = await fresh();
    await i.setLanguage('es');
    expect(i.t('Save::')).toBe('Save::');
  });

  it('lets a regional table override its parent and fall back to it', async () => {
    const i = await fresh();
    await i.setLanguage('es-MX');
    expect(i.t('Delete')).toBe(esMX['Delete']);
    expect(i.t('Delete')).not.toBe(es['Delete']);
    expect(i.t('Save')).toBe(es['Save']);
  });

  it('returns to the original text when English is chosen again', async () => {
    const i = await fresh();
    await i.setLanguage('es');
    await i.setLanguage('en');
    expect(i.language()).toBe('en');
    expect(i.t('Save')).toBe('Save');
  });
});

describe('document language and direction', () => {
  it('sets lang and left to right for Spanish', async () => {
    const i = await fresh();
    await i.setLanguage('es');
    expect(document.documentElement.lang).toBe('es');
    expect(document.documentElement.dir).toBe('ltr');
  });

  it('sets right to left for Arabic and back for English', async () => {
    const i = await fresh();
    await i.setLanguage('ar');
    expect(document.documentElement.lang).toBe('ar');
    expect(document.documentElement.dir).toBe('rtl');
    await i.setLanguage('en');
    expect(document.documentElement.dir).toBe('ltr');
  });
});

describe('setLanguage', () => {
  it('notifies listeners once per change and not for the same language', async () => {
    const i = await fresh();
    const fn = vi.fn();
    i.onLanguage(fn);
    await i.setLanguage('es');
    expect(fn).toHaveBeenCalledTimes(1);
    await i.setLanguage('es');
    expect(fn).toHaveBeenCalledTimes(1);
    await i.setLanguage('en');
    expect(fn).toHaveBeenCalledTimes(2);
  });

  it('stops notifying after the returned function is called', async () => {
    const i = await fresh();
    const fn = vi.fn();
    const off = i.onLanguage(fn);
    off();
    await i.setLanguage('es');
    expect(fn).not.toHaveBeenCalled();
  });

  it('keeps the latest request when two overlap', async () => {
    const i = await fresh();
    const first = i.setLanguage('es');
    const second = i.setLanguage('ru');
    await Promise.all([first, second]);
    expect(i.language()).toBe('ru');
    expect(document.documentElement.lang).toBe('ru');
  });
});

describe('startLanguage', () => {
  it('stays English when nothing is saved', async () => {
    const i = await fresh();
    await i.startLanguage();
    expect(i.language()).toBe('en');
    expect(document.documentElement.lang).toBe('');
  });

  it('loads the saved language without notifying listeners', async () => {
    const i = await fresh('es');
    const fn = vi.fn();
    i.onLanguage(fn);
    expect(i.language()).toBe('en');
    await i.startLanguage();
    expect(i.language()).toBe('es');
    expect(document.documentElement.lang).toBe('es');
    expect(i.t('Save')).toBe(es['Save']);
    expect(fn).not.toHaveBeenCalled();
  });

  it('ignores an unknown saved language', async () => {
    const i = await fresh('klingon');
    await i.startLanguage();
    expect(i.language()).toBe('en');
  });
});

describe('languages and isLang', () => {
  it('lists English first with its own name', async () => {
    const i = await fresh();
    const list = i.languages();
    expect(list[0]?.[0]).toBe('en');
    expect(new Set(list.map(([code]) => code)).size).toBe(list.length);
  });

  it('accepts listed codes and refuses anything else', async () => {
    const i = await fresh();
    expect(i.isLang('es-MX')).toBe(true);
    expect(i.isLang('sr-Latn')).toBe(true);
    expect(i.isLang('xx')).toBe(false);
    expect(i.isLang(5)).toBe(false);
    expect(i.isLang(null)).toBe(false);
  });
});

describe('tn', () => {
  it('chooses the singular and plural form in English', async () => {
    const i = await fresh();
    expect(i.tn(1, '{n} vertex moved', '{n} vertices moved')).toBe('1 vertex moved');
    expect(i.tn(0, '{n} vertex moved', '{n} vertices moved')).toBe('0 vertices moved');
    expect(i.tn(2, '{n} vertex moved', '{n} vertices moved')).toBe('2 vertices moved');
  });

  it('formats large numbers with the language grouping', async () => {
    const i = await fresh();
    expect(i.tn(1234567, '{n} item', '{n} items')).toBe(`${new Intl.NumberFormat('en').format(1234567)} items`);
  });

  it('replaces every placeholder', async () => {
    const i = await fresh();
    expect(i.tn(3, '{n} of {n}', '{n} of {n}')).toBe('3 of 3');
  });

  it('uses the category specific form from the table in Russian', async () => {
    const i = await fresh();
    await i.setLanguage('ru');
    const key = '{n} vertices moved';
    const shown = (n: number): string => new Intl.NumberFormat('ru').format(n);
    expect(i.tn(1, '{n} vertex moved', key)).toBe((ru['{n} vertex moved'] as string).split('{n}').join(shown(1)));
    expect(i.tn(2, '{n} vertex moved', key)).toBe((ru[`${key}#few`] as string).split('{n}').join(shown(2)));
    expect(i.tn(5, '{n} vertex moved', key)).toBe((ru[`${key}#many`] as string).split('{n}').join(shown(5)));
    expect(i.tn(21, '{n} vertex moved', key)).toBe((ru['{n} vertex moved'] as string).split('{n}').join(shown(21)));
  });

  it('falls back to the plural entry when a category form is missing', async () => {
    const i = await fresh();
    await i.setLanguage('es');
    const out = i.tn(5, '{n} vertex moved', '{n} vertices moved');
    expect(out).toBe((es['{n} vertices moved'] as string).split('{n}').join('5'));
  });

  it('falls back to English text for untranslated phrases', async () => {
    const i = await fresh();
    await i.setLanguage('es');
    expect(i.tn(1, '{n} gizmo', '{n} gizmos')).toBe('1 gizmo');
    expect(i.tn(3, '{n} gizmo', '{n} gizmos')).toBe('3 gizmos');
  });

  it('warns once about a missing required form', async () => {
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => {});
    const i = await fresh();
    await i.setLanguage('ru');
    i.tn(5, '{n} gizmo', '{n} gizmos');
    i.tn(7, '{n} gizmo', '{n} gizmos');
    expect(warn).toHaveBeenCalledTimes(1);
    expect(String(warn.mock.calls[0]?.[0])).toContain('ru');
  });

  it('does not warn for the singular category', async () => {
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => {});
    const i = await fresh();
    await i.setLanguage('ru');
    i.tn(1, '{n} gizmo', '{n} gizmos');
    expect(warn).not.toHaveBeenCalled();
  });
});

describe('page translator', () => {
  const flush = (): Promise<void> => new Promise((r) => setTimeout(r, 0));

  it('translates text and attributes when the language changes and restores English', async () => {
    const i = await fresh();
    document.body.innerHTML = '<div><button title="Save">Delete</button><p>Something untranslated</p></div>';
    i.startPageTranslator();
    await i.setLanguage('es');
    const button = document.querySelector('button') as HTMLButtonElement;
    expect(button.textContent).toBe(es['Delete']);
    expect(button.getAttribute('title')).toBe(es['Save']);
    expect(document.querySelector('p')?.textContent).toBe('Something untranslated');
    await i.setLanguage('en');
    expect(button.textContent).toBe('Delete');
    expect(button.getAttribute('title')).toBe('Save');
  });

  it('keeps surrounding whitespace around a translated text', async () => {
    const i = await fresh();
    document.body.innerHTML = '<span>  Delete  </span>';
    i.startPageTranslator();
    await i.setLanguage('es');
    expect(document.querySelector('span')?.textContent).toBe(`  ${es['Delete']}  `);
  });

  it('leaves editable and opted out areas alone', async () => {
    const i = await fresh();
    document.body.innerHTML = '<textarea>Delete</textarea><div data-no-i18n><b>Delete</b></div><div translate="no"><i>Delete</i></div><div contenteditable="true">Delete</div><script>Delete</script>';
    i.startPageTranslator();
    await i.setLanguage('es');
    expect(document.querySelector('textarea')?.value).toBe('Delete');
    expect(document.querySelector('b')?.textContent).toBe('Delete');
    expect(document.querySelector('i')?.textContent).toBe('Delete');
    expect(document.querySelector('[contenteditable]')?.textContent).toBe('Delete');
  });

  it('translates the placeholder of an input but not its value', async () => {
    const i = await fresh();
    document.body.innerHTML = '<input placeholder="Save" value="Delete">';
    i.startPageTranslator();
    await i.setLanguage('es');
    const input = document.querySelector('input') as HTMLInputElement;
    expect(input.getAttribute('placeholder')).toBe(es['Save']);
    expect(input.value).toBe('Delete');
  });

  it('does not translate long text blocks', async () => {
    const i = await fresh();
    const long = `Delete${' x'.repeat(120)}`;
    document.body.innerHTML = `<p>${long}</p>`;
    i.startPageTranslator();
    await i.setLanguage('es');
    expect(document.querySelector('p')?.textContent).toBe(long);
  });

  it('translates nodes added after the language was chosen', async () => {
    const i = await fresh();
    i.startPageTranslator();
    await i.setLanguage('es');
    const p = document.createElement('p');
    p.textContent = 'Delete';
    document.body.appendChild(p);
    await flush();
    expect(p.textContent).toBe(es['Delete']);
  });

  it('translates text again when the language switches between two others', async () => {
    const i = await fresh();
    document.body.innerHTML = '<p>Delete</p>';
    i.startPageTranslator();
    await i.setLanguage('es');
    await i.setLanguage('es-MX');
    expect(document.querySelector('p')?.textContent).toBe(esMX['Delete']);
  });
});
