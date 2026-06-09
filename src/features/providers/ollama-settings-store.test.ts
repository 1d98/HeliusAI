import { invoke } from '@tauri-apps/api/core';
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
}));

import {
  DEFAULT_OLLAMA_CONFIG,
  useOllamaSettings,
} from './ollama-settings-store';

describe('useOllamaSettings', () => {
  beforeEach(() => {
    useOllamaSettings.setState({
      config: { ...DEFAULT_OLLAMA_CONFIG },
      loaded: false,
    });
    vi.mocked(invoke).mockReset();
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  test('load fetches and merges with defaults', async () => {
    vi.mocked(invoke).mockResolvedValueOnce(
      JSON.stringify({ base_url: 'http://example:1234' }),
    );

    await useOllamaSettings.getState().load();

    const s = useOllamaSettings.getState();
    expect(s.config.base_url).toBe('http://example:1234');
    expect(s.config.request_timeout).toBe(DEFAULT_OLLAMA_CONFIG.request_timeout);
    expect(s.config.think_mode).toBe(DEFAULT_OLLAMA_CONFIG.think_mode);
    expect(s.loaded).toBe(true);
    expect(invoke).toHaveBeenCalledWith('settings_get', { key: 'ollama.config' });
  });

  test('load returns defaults when key absent', async () => {
    vi.mocked(invoke).mockResolvedValueOnce(null);

    await useOllamaSettings.getState().load();

    const s = useOllamaSettings.getState();
    expect(s.config).toEqual(DEFAULT_OLLAMA_CONFIG);
    expect(s.loaded).toBe(true);
  });

  test('load falls back to defaults on JSON parse error', async () => {
    vi.mocked(invoke).mockResolvedValueOnce('{not json');
    const errorSpy = vi.spyOn(console, 'error').mockImplementation(() => {});

    await useOllamaSettings.getState().load();

    const s = useOllamaSettings.getState();
    expect(s.config).toEqual(DEFAULT_OLLAMA_CONFIG);
    expect(s.loaded).toBe(true);
    expect(errorSpy).toHaveBeenCalled();
  });

  test('load rejects invalid think_mode', async () => {
    vi.mocked(invoke).mockResolvedValueOnce(
      JSON.stringify({ think_mode: 'bogus' }),
    );

    await useOllamaSettings.getState().load();

    expect(useOllamaSettings.getState().config.think_mode).toBe(
      DEFAULT_OLLAMA_CONFIG.think_mode,
    );
  });

  test('save persists and updates store', async () => {
    vi.mocked(invoke).mockResolvedValueOnce(undefined);

    const next = {
      base_url: 'http://x:9999',
      request_timeout: 60,
      think_mode: 'on' as const,
    };
    const result = await useOllamaSettings.getState().save(next);

    expect(result).toEqual(next);
    expect(useOllamaSettings.getState().config).toEqual(next);
    expect(invoke).toHaveBeenCalledWith('settings_set', {
      key: 'ollama.config',
      value: JSON.stringify(next),
    });
  });

  test('reset returns to defaults and persists', async () => {
    vi.mocked(invoke).mockResolvedValueOnce(undefined);

    const def = await useOllamaSettings.getState().reset();

    expect(def).toEqual(DEFAULT_OLLAMA_CONFIG);
    expect(useOllamaSettings.getState().config).toEqual(DEFAULT_OLLAMA_CONFIG);
    expect(invoke).toHaveBeenCalledWith('settings_set', {
      key: 'ollama.config',
      value: JSON.stringify(DEFAULT_OLLAMA_CONFIG),
    });
  });
});
