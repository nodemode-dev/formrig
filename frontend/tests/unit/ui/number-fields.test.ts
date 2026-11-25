import { beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { evalExpr, installNumberFields } from '@src/ui/number-fields';

describe('evalExpr', () => {
  it('follows operator precedence', () => {
    expect(evalExpr('1+2*3')).toBe(7);
    expect(evalExpr('2*3+1')).toBe(7);
    expect(evalExpr('10-4/2')).toBe(8);
  });

  it('honours parentheses', () => {
    expect(evalExpr('(1+2)*3')).toBe(9);
    expect(evalExpr('((2))')).toBe(2);
    expect(evalExpr('2*(3+(4-1))')).toBe(12);
  });

  it('evaluates left to right for equal precedence', () => {
    expect(evalExpr('10-3-2')).toBe(5);
    expect(evalExpr('100/10/5')).toBe(2);
  });

  it('accepts the alternative multiply and divide signs', () => {
    expect(evalExpr('2x3')).toBe(6);
    expect(evalExpr('2\u00d73')).toBe(6);
    expect(evalExpr('6\u00f73')).toBe(2);
  });

  it('accepts a decimal comma', () => {
    expect(evalExpr('1,5+1')).toBe(2.5);
  });

  it('handles leading dots and trailing dots', () => {
    expect(evalExpr('.5+.5')).toBe(1);
    expect(evalExpr('5.')).toBe(5);
  });

  it('handles unary signs', () => {
    expect(evalExpr('-3+5')).toBe(2);
    expect(evalExpr('--3')).toBe(3);
    expect(evalExpr('+5')).toBe(5);
    expect(evalExpr('2*-3')).toBe(-6);
    expect(evalExpr('-(2+3)')).toBe(-5);
  });

  it('ignores whitespace anywhere', () => {
    expect(evalExpr(' 1 + 2 ')).toBe(3);
  });

  it('treats a percent as a share of the reference value', () => {
    expect(evalExpr('10%')).toBe(10);
    expect(evalExpr('10%', 200)).toBe(20);
    expect(evalExpr('100+10%', 50)).toBe(105);
  });

  it('returns null for empty or non arithmetic text', () => {
    expect(evalExpr('')).toBeNull();
    expect(evalExpr('   ')).toBeNull();
    expect(evalExpr('abc')).toBeNull();
    expect(evalExpr('2^3')).toBeNull();
    expect(evalExpr('1e3')).toBeNull();
  });

  it('returns null for malformed expressions', () => {
    expect(evalExpr('1+')).toBeNull();
    expect(evalExpr('*3')).toBeNull();
    expect(evalExpr('(1+2')).toBeNull();
    expect(evalExpr('1+2)')).toBeNull();
    expect(evalExpr('()')).toBeNull();
    expect(evalExpr('1..2')).toBeNull();
    expect(evalExpr('3-')).toBeNull();
  });

  it('returns null when the result is not finite', () => {
    expect(evalExpr('1/0')).toBeNull();
    expect(evalExpr('0/0')).toBeNull();
  });

  it('does not run code smuggled into the text', () => {
    expect(evalExpr('alert(1)')).toBeNull();
    expect(evalExpr('1;2')).toBeNull();
  });
});

function field(attrs: Record<string, string> = {}, value = '5', host = '<div></div>'): HTMLInputElement {
  document.body.innerHTML = host;
  const input = document.createElement('input');
  input.type = 'number';
  for (const [k, v] of Object.entries(attrs)) input.setAttribute(k, v);
  input.value = value;
  (document.body.firstElementChild as HTMLElement).appendChild(input);
  return input;
}

function focus(f: HTMLInputElement): void {
  f.dispatchEvent(new FocusEvent('focusin', { bubbles: true }));
}

function blur(f: HTMLInputElement): void {
  f.dispatchEvent(new FocusEvent('focusout', { bubbles: true }));
}

function key(f: HTMLInputElement, k: string, init: KeyboardEventInit = {}): KeyboardEvent {
  const e = new KeyboardEvent('keydown', { key: k, bubbles: true, cancelable: true, ...init });
  f.dispatchEvent(e);
  return e;
}

function type(f: HTMLInputElement, text: string): void {
  f.value = text;
}

beforeAll(() => {
  installNumberFields();
});

beforeEach(() => {
  document.body.innerHTML = '';
});

describe('number fields', () => {
  it('turns a number input into text while it has focus', () => {
    const f = field({ min: '0', max: '10' });
    focus(f);
    expect(f.type).toBe('text');
    expect(f.hasAttribute('data-numtext')).toBe(true);
    expect(f.value).toBe('5');
  });

  it('leaves inputs marked plain alone', () => {
    const f = field({ 'data-plain': '' });
    focus(f);
    expect(f.type).toBe('number');
  });

  it('leaves other input types alone', () => {
    document.body.innerHTML = '<div><input type="text" value="x"></div>';
    const f = document.querySelector('input') as HTMLInputElement;
    focus(f);
    expect(f.hasAttribute('data-numtext')).toBe(false);
    expect(f.value).toBe('x');
  });

  it('evaluates an expression on Enter and reports input and change once', () => {
    const f = field({ min: '0', max: '100' });
    focus(f);
    const seen: string[] = [];
    f.addEventListener('input', () => seen.push('input'));
    f.addEventListener('change', () => seen.push('change'));
    type(f, '2*3+1');
    const e = key(f, 'Enter');
    expect(f.value).toBe('7');
    expect(f.type).toBe('text');
    expect(seen).toEqual(['input', 'change']);
    expect(e.defaultPrevented).toBe(false);
  });

  it('clamps an evaluated value to the maximum and minimum', () => {
    const f = field({ min: '0', max: '10' });
    focus(f);
    type(f, '99');
    key(f, 'Enter');
    expect(f.value).toBe('10');
    type(f, '-4');
    key(f, 'Enter');
    expect(f.value).toBe('0');
  });

  it('restores the previous value when Enter finds nonsense', () => {
    const f = field({ min: '0', max: '10' }, '4');
    focus(f);
    type(f, 'abc');
    key(f, 'Enter');
    expect(f.value).toBe('4');
  });

  it('restores the original value on Escape', () => {
    const f = field({ min: '0', max: '10' }, '4');
    focus(f);
    type(f, '9');
    key(f, 'Escape');
    expect(f.value).toBe('4');
  });

  it('steps with the arrow keys by the step attribute', () => {
    const f = field({ min: '0', max: '10', step: '2' }, '4');
    focus(f);
    const up = key(f, 'ArrowUp');
    expect(up.defaultPrevented).toBe(true);
    expect(f.value).toBe('6');
    key(f, 'ArrowDown');
    key(f, 'ArrowDown');
    expect(f.value).toBe('2');
  });

  it('steps ten times as far with shift and stops at the limits', () => {
    const f = field({ min: '0', max: '50' }, '5');
    focus(f);
    key(f, 'ArrowUp', { shiftKey: true });
    expect(f.value).toBe('15');
    key(f, 'ArrowUp', { shiftKey: true });
    key(f, 'ArrowUp', { shiftKey: true });
    key(f, 'ArrowUp', { shiftKey: true });
    key(f, 'ArrowUp', { shiftKey: true });
    expect(f.value).toBe('50');
    for (let i = 0; i < 6; i++) key(f, 'ArrowDown', { shiftKey: true });
    expect(f.value).toBe('0');
  });

  it('steps from what was typed, not from the old value', () => {
    const f = field({ min: '0', max: '100' }, '5');
    focus(f);
    type(f, '20');
    key(f, 'ArrowUp');
    expect(f.value).toBe('21');
  });

  it('snaps arrow steps to the step grid', () => {
    const f = field({ min: '0', max: '10', step: '0.5' }, '1');
    focus(f);
    type(f, '1.2');
    key(f, 'ArrowUp');
    expect(f.value).toBe('1.5');
  });

  it('ignores keys with modifier keys held', () => {
    const f = field({ min: '0', max: '10' }, '4');
    focus(f);
    type(f, '8');
    key(f, 'Enter', { ctrlKey: true });
    expect(f.value).toBe('8');
  });

  it('commits an expression when focus leaves and fires change', () => {
    const f = field({ min: '0', max: '100' }, '5');
    const changes = vi.fn();
    f.addEventListener('change', changes);
    focus(f);
    type(f, '3+4');
    blur(f);
    expect(f.type).toBe('number');
    expect(f.hasAttribute('data-numtext')).toBe(false);
    expect(f.value).toBe('7');
    expect(changes).toHaveBeenCalledTimes(1);
  });

  it('does not fire change when the text evaluates to the same value', () => {
    const f = field({ min: '0', max: '100' }, '5');
    const changes = vi.fn();
    f.addEventListener('change', changes);
    focus(f);
    type(f, '2+3');
    blur(f);
    expect(f.value).toBe('5');
    expect(changes).not.toHaveBeenCalled();
  });

  it('keeps the old value when focus leaves with unreadable text', () => {
    const f = field({ min: '0', max: '100' }, '5');
    const changes = vi.fn();
    f.addEventListener('change', changes);
    focus(f);
    type(f, 'seven');
    blur(f);
    expect(f.type).toBe('number');
    expect(f.value).toBe('5');
    expect(changes).not.toHaveBeenCalled();
  });

  it('keeps the old value when focus leaves with empty text', () => {
    const f = field({ min: '0', max: '100' }, '5');
    focus(f);
    type(f, '');
    blur(f);
    expect(f.value).toBe('5');
  });

  it('clamps on leaving the field', () => {
    const f = field({ min: '0', max: '100' }, '5');
    focus(f);
    type(f, '250');
    blur(f);
    expect(f.value).toBe('100');
  });

  it('swallows user typing events while the field is in text mode', () => {
    const f = field({ min: '0', max: '10' });
    focus(f);
    const heard = vi.fn();
    f.addEventListener('input', heard);
    f.addEventListener('change', heard);
    f.dispatchEvent(new Event('input', { bubbles: true }));
    f.dispatchEvent(new Event('change', { bubbles: true }));
    expect(heard).not.toHaveBeenCalled();
  });

  it('reads a percent relative to the held value unless the label shows a percent sign', () => {
    const f = field({ min: '0', max: '1000' }, '20');
    focus(f);
    type(f, '10%');
    blur(f);
    expect(f.value).toBe('2');

    const g = field({ min: '0', max: '1000', 'aria-label': 'Opacity %' }, '20');
    focus(g);
    type(g, '10%');
    blur(g);
    expect(g.value).toBe('10');
  });

  it('reads a percent against 100 when the held value is zero', () => {
    const f = field({ min: '0', max: '1000' }, '0');
    focus(f);
    type(f, '25%');
    blur(f);
    expect(f.value).toBe('25');
  });

  it('removes float noise from computed values', () => {
    const f = field({ min: '0', max: '10' }, '0');
    focus(f);
    type(f, '0.1+0.2');
    key(f, 'Enter');
    expect(f.value).toBe('0.3');
  });

  it('installs only once even when called again', () => {
    installNumberFields();
    installNumberFields();
    const f = field({ min: '0', max: '100' }, '5');
    const changes = vi.fn();
    f.addEventListener('change', changes);
    focus(f);
    type(f, '9');
    key(f, 'Enter');
    expect(changes).toHaveBeenCalledTimes(1);
  });
});
