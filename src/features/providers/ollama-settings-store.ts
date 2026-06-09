import { invoke } from '@tauri-apps/api/core';
import { create } from 'zustand';

export type ThinkMode = 'auto' | 'on' | 'off';

export interface OllamaConfig {
  base_url: string;
  request_timeout: number;
  think_mode: ThinkMode;
}

export const DEFAULT_OLLAMA_CONFIG: OllamaConfig = {
  base_url: 'http://localhost:11434',
  request_timeout: 300,
  think_mode: 'auto',
};

const KEY = 'ollama.config';

function isFiniteNumber(n: unknown): n is number {
  return typeof n === 'number' && Number.isFinite(n);
}

function isValidThinkMode(s: unknown): s is ThinkMode {
  return s === 'auto' || s === 'on' || s === 'off';
}

function mergeParsed(parsed: unknown): OllamaConfig {
  if (typeof parsed !== 'object' || parsed === null) {
    return { ...DEFAULT_OLLAMA_CONFIG };
  }
  const r = parsed as Record<string, unknown>;
  return {
    base_url:
      typeof r.base_url === 'string' && r.base_url.length > 0
        ? r.base_url
        : DEFAULT_OLLAMA_CONFIG.base_url,
    request_timeout: isFiniteNumber(r.request_timeout)
      ? r.request_timeout
      : DEFAULT_OLLAMA_CONFIG.request_timeout,
    think_mode: isValidThinkMode(r.think_mode)
      ? r.think_mode
      : DEFAULT_OLLAMA_CONFIG.think_mode,
  };
}

interface State {
  config: OllamaConfig;
  loaded: boolean;
  load: () => Promise<void>;
  save: (next: OllamaConfig) => Promise<OllamaConfig>;
  reset: () => Promise<OllamaConfig>;
}

export const useOllamaSettings = create<State>((set) => ({
  config: { ...DEFAULT_OLLAMA_CONFIG },
  loaded: false,
  load: async () => {
    try {
      const raw = await invoke<string | null>('settings_get', { key: KEY });
      if (raw) {
        try {
          const parsed: unknown = JSON.parse(raw);
          set({ config: mergeParsed(parsed), loaded: true });
          return;
        } catch (e) {
          console.error('[ollama-settings] json parse failed, using defaults', e);
        }
      }
      set({ loaded: true });
    } catch (e) {
      console.error('[ollama-settings] load failed', e);
      set({ loaded: true });
    }
  },
  save: async (next) => {
    await invoke('settings_set', { key: KEY, value: JSON.stringify(next) });
    set({ config: next });
    return next;
  },
  reset: async () => {
    await invoke('settings_set', {
      key: KEY,
      value: JSON.stringify(DEFAULT_OLLAMA_CONFIG),
    });
    set({ config: { ...DEFAULT_OLLAMA_CONFIG } });
    return { ...DEFAULT_OLLAMA_CONFIG };
  },
}));
