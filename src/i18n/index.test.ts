import { renderHook } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';

import { t, useLocale, useT } from './index';

describe('i18n core', () => {
  beforeEach(() => {
    useLocale.setState({ locale: 'en' });
  });

  afterEach(() => {
    useLocale.setState({ locale: 'en' });
  });

  test('returns English by default', () => {
    useLocale.setState({ locale: 'en' });
    expect(t('common.save')).toBe('Save');
    expect(t('common.cancel')).toBe('Cancel');
  });

  test('returns Russian when locale is ru', () => {
    useLocale.setState({ locale: 'ru' });
    expect(t('common.save')).toBe('Сохранить');
    expect(t('common.cancel')).toBe('Отмена');
  });

  test('returns the key as a last-resort fallback if missing everywhere', () => {
    useLocale.setState({ locale: 'en' });
    // Cast to bypass type system: we want to assert the runtime fallback
    // behaviour for unknown keys.
    const unknown = 'definitely.not.a.key' as unknown as Parameters<typeof t>[0];
    expect(t(unknown)).toBe('definitely.not.a.key');
  });

  test('interpolates simple variables', () => {
    useLocale.setState({ locale: 'en' });
    expect(t('chat.metricsTps', { value: '42.5' })).toBe('42.5 tok/s');
    expect(t('sidecar.readyOnPort', { value: '9999' })).toBe('Model loaded on port 9999');
  });

  test('keeps unknown placeholders visible rather than crashing', () => {
    useLocale.setState({ locale: 'en' });
    // {{value}} is the placeholder name in this template
    expect(t('sidecar.readyOnPort', { value: 1234 })).toBe('Model loaded on port 1234');
    // Missing key, no replacement, original {{value}} is preserved.
    expect(t('sidecar.readyOnPort', {})).toBe('Model loaded on port {{value}}');
  });

  test('regression: time.minutes interpolates {{count}} (sidebar bug)', () => {
    // Earlier the sidebar called t('time.minutes', `${m}m`) — the
    // second arg was treated as a fallback string and the runtime
    // never saw a `count` variable, so the literal "{{count}}"
    // leaked into the UI. Pin the correct shape here.
    useLocale.setState({ locale: 'en' });
    expect(t('time.minutes', { count: 5 }, '5m')).toBe('5m');
    expect(t('time.hours', { count: 3 }, '3h')).toBe('3h');
    expect(t('time.days', { count: 2 }, '2d')).toBe('2d');
    // And for Russian: plural rule kicks in (5 → 'many').
    useLocale.setState({ locale: 'ru' });
    expect(t('time.minutes', { count: 1 }, '1 мин')).toBe('1 мин');
    expect(t('time.minutes', { count: 5 }, '5 мин')).toBe('5 мин');
  });

  test('warns when the caller forgets to pass vars and a {{placeholder}} is left in the output', () => {
    // Console warnings are easier to catch during dev than leaked
    // `{{count}}` strings in the UI — pin the behaviour so we
    // don't regress into silent mis-substitution.
    const spy = vi.spyOn(console, 'warn').mockImplementation(() => undefined);
    try {
      useLocale.setState({ locale: 'en' });
      const out = t('time.minutes', undefined, '5m');
      // Template `{{count}}m` is found in the EN dict; with no vars
      // the interpolation leaves the literal placeholder in place.
      expect(out).toBe('{{count}}m');
      expect(spy).toHaveBeenCalled();
      const msg = spy.mock.calls[0]?.[0] as string;
      expect(msg).toContain('time.minutes');
      expect(msg).toContain('{{count}}');
    } finally {
      spy.mockRestore();
    }
  });
});

describe('i18n plurals', () => {
  beforeEach(() => {
    useLocale.setState({ locale: 'en' });
  });

  test('English: 1 tool / 2 tools / 0 tools', () => {
    useLocale.setState({ locale: 'en' });
    expect(t('chat.usedTools', { count: 1 })).toBe('Used 1 tool');
    expect(t('chat.usedTools', { count: 2 })).toBe('Used 2 tools');
    expect(t('chat.usedTools', { count: 0 })).toBe('Used 0 tools');
  });

  test('Russian: 1 инструмент / 2-4 инструментов / 5-20 инструментов / 21 инструмент', () => {
    useLocale.setState({ locale: 'ru' });
    expect(t('chat.usedTools', { count: 1 })).toBe('Использовано 1 инструмент');
    expect(t('chat.usedTools', { count: 2 })).toBe('Использовано 2 инструментов');
    expect(t('chat.usedTools', { count: 3 })).toBe('Использовано 3 инструментов');
    expect(t('chat.usedTools', { count: 4 })).toBe('Использовано 4 инструментов');
    expect(t('chat.usedTools', { count: 5 })).toBe('Использовано 5 инструментов');
    expect(t('chat.usedTools', { count: 11 })).toBe('Использовано 11 инструментов');
    expect(t('chat.usedTools', { count: 21 })).toBe('Использовано 21 инструмент');
    expect(t('chat.usedTools', { count: 22 })).toBe('Использовано 22 инструментов');
  });
});

describe('i18n React hook (useT)', () => {
  test('reflects locale changes from the store', () => {
    useLocale.setState({ locale: 'en' });
    const { result, rerender } = renderHook(() => useT());
    expect(result.current('common.search')).toBe('Search');

    useLocale.setState({ locale: 'ru' });
    rerender();
    expect(result.current('common.search')).toBe('Поиск');

    useLocale.setState({ locale: 'en' });
    rerender();
    expect(result.current('common.search')).toBe('Search');
  });
});

describe('i18n locale store', () => {
  test('default locale is en', () => {
    expect(useLocale.getState().locale).toBe('en');
  });

  test('setLocale updates state', () => {
    useLocale.getState().setLocale('ru');
    expect(useLocale.getState().locale).toBe('ru');
    useLocale.getState().setLocale('en');
    expect(useLocale.getState().locale).toBe('en');
  });
});
