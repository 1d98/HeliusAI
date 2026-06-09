import { invoke } from '@tauri-apps/api/core';
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
}));

import { DEFAULT_SIDECAR_SETTINGS, useSidecarSettings } from './settings-store';

describe('useSidecarSettings', () => {
  beforeEach(() => {
    useSidecarSettings.setState({
      settings: { ...DEFAULT_SIDECAR_SETTINGS },
      loaded: false,
    });
    vi.mocked(invoke).mockReset();
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  test('load fetches and merges with defaults', async () => {
    vi.mocked(invoke).mockResolvedValueOnce(
      JSON.stringify({ context_size: 8192 }),
    );

    await useSidecarSettings.getState().load();

    const s = useSidecarSettings.getState();
    expect(s.settings.context_size).toBe(8192);
    expect(s.settings.gpu_layers).toBe(DEFAULT_SIDECAR_SETTINGS.gpu_layers);
    expect(s.loaded).toBe(true);
    expect(invoke).toHaveBeenCalledWith('settings_get', { key: 'sidecar.options' });
  });

  test('load returns defaults when key absent', async () => {
    vi.mocked(invoke).mockResolvedValueOnce(null);

    await useSidecarSettings.getState().load();

    const s = useSidecarSettings.getState();
    expect(s.settings).toEqual(DEFAULT_SIDECAR_SETTINGS);
    expect(s.loaded).toBe(true);
  });

  test('load falls back to defaults on JSON parse error', async () => {
    vi.mocked(invoke).mockResolvedValueOnce('{not json');
    const errorSpy = vi.spyOn(console, 'error').mockImplementation(() => {});

    await useSidecarSettings.getState().load();

    const s = useSidecarSettings.getState();
    expect(s.settings).toEqual(DEFAULT_SIDECAR_SETTINGS);
    expect(s.loaded).toBe(true);
    expect(errorSpy).toHaveBeenCalled();
  });

  test('save validates and clamps', async () => {
    vi.mocked(invoke).mockResolvedValueOnce(undefined);

    const result = await useSidecarSettings.getState().save({
      context_size: 9_999_999,
      gpu_layers: -5,
      batch_size: 8,
      threads: -1,
      extra_args: '  hello  ',
    });

    expect(result.context_size).toBe(1_048_576);
    expect(result.gpu_layers).toBe(-1);
    expect(result.batch_size).toBe(32);
    expect(result.threads).toBe(0);
    expect(result.extra_args).toBe('hello');

    const persisted = vi.mocked(invoke).mock.calls[0]?.[1] as
      | { key: string; value: string }
      | undefined;
    expect(persisted?.key).toBe('sidecar.options');
    expect(JSON.parse(persisted?.value ?? '{}')).toMatchObject({
      context_size: 1_048_576,
      gpu_layers: -1,
      batch_size: 32,
      threads: 0,
      extra_args: 'hello',
    });
  });

  test('reset returns to defaults and persists', async () => {
    vi.mocked(invoke).mockResolvedValueOnce(undefined);

    const def = await useSidecarSettings.getState().reset();

    expect(def).toEqual(DEFAULT_SIDECAR_SETTINGS);
    expect(useSidecarSettings.getState().settings).toEqual(DEFAULT_SIDECAR_SETTINGS);
    expect(invoke).toHaveBeenCalledWith('settings_set', {
      key: 'sidecar.options',
      value: JSON.stringify(DEFAULT_SIDECAR_SETTINGS),
    });
  });
});
