import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';

import { useSettingsStore } from './settings-store';

describe('settings-store', () => {
  beforeEach(() => {
    useSettingsStore.setState({
      theme: 'system',
      effectiveTheme: 'light',
    });
    document.documentElement.classList.remove('theme-light', 'theme-dark');
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  test('setTheme("dark") updates theme state', () => {
    useSettingsStore.getState().setTheme('dark');
    expect(useSettingsStore.getState().theme).toBe('dark');
    expect(useSettingsStore.getState().effectiveTheme).toBe('dark');
  });

  test('setTheme("light") updates theme state', () => {
    useSettingsStore.getState().setTheme('light');
    expect(useSettingsStore.getState().theme).toBe('light');
    expect(useSettingsStore.getState().effectiveTheme).toBe('light');
  });

  test('setTheme("system") resolves effective to light when no dark pref', () => {
    useSettingsStore.getState().setTheme('system');
    expect(useSettingsStore.getState().theme).toBe('system');
    expect(useSettingsStore.getState().effectiveTheme).toBe('light');
  });

  test('setTheme("system") resolves effective to dark when matchMedia says dark', () => {
    vi.spyOn(window, 'matchMedia').mockImplementation(
      (q: string) =>
        ({
          matches: q === '(prefers-color-scheme: dark)',
          media: q,
          onchange: null,
          addListener: vi.fn(),
          removeListener: vi.fn(),
          addEventListener: vi.fn(),
          removeEventListener: vi.fn(),
          dispatchEvent: vi.fn(),
        }) as unknown as MediaQueryList,
    );
    useSettingsStore.getState().setTheme('system');
    expect(useSettingsStore.getState().effectiveTheme).toBe('dark');
  });

  test('setTheme("dark") applies theme-dark class to <html>', () => {
    useSettingsStore.getState().setTheme('dark');
    expect(document.documentElement.classList.contains('theme-dark')).toBe(true);
    expect(document.documentElement.classList.contains('theme-light')).toBe(
      false,
    );
  });

  test('setTheme("light") applies theme-light class to <html>', () => {
    useSettingsStore.getState().setTheme('light');
    expect(document.documentElement.classList.contains('theme-light')).toBe(
      true,
    );
    expect(document.documentElement.classList.contains('theme-dark')).toBe(
      false,
    );
  });

  test('switching between themes removes the previous class', () => {
    useSettingsStore.getState().setTheme('dark');
    expect(document.documentElement.classList.contains('theme-dark')).toBe(true);
    useSettingsStore.getState().setTheme('light');
    expect(document.documentElement.classList.contains('theme-dark')).toBe(
      false,
    );
    expect(document.documentElement.classList.contains('theme-light')).toBe(
      true,
    );
  });

  test('light theme applies theme-light class to <html>', () => {
    document.documentElement.className = '';
    useSettingsStore.getState().setTheme('light');
    expect(document.documentElement.classList.contains('theme-light')).toBe(
      true,
    );
    expect(document.documentElement.classList.contains('theme-dark')).toBe(
      false,
    );
  });

  test('dark theme applies theme-dark class to <html>', () => {
    useSettingsStore.getState().setTheme('dark');
    expect(document.documentElement.classList.contains('theme-dark')).toBe(
      true,
    );
  });
});
