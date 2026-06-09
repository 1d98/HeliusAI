import { invoke } from '@tauri-apps/api/core';
import { create } from 'zustand';

export interface SidecarSettings {
  context_size: number;
  gpu_layers: number;
  batch_size: number;
  threads: number;
  extra_args: string;
}

export const DEFAULT_SIDECAR_SETTINGS: SidecarSettings = {
  context_size: 2048,
  gpu_layers: 0,
  batch_size: 256,
  threads: 4,
  extra_args: '',
};

interface State {
  settings: SidecarSettings;
  loaded: boolean;
  load: () => Promise<void>;
  save: (next: SidecarSettings) => Promise<SidecarSettings>;
  reset: () => Promise<SidecarSettings>;
}

const KEY = 'sidecar.options';

function clamp(n: number, lo: number, hi: number): number {
  return Math.max(lo, Math.min(hi, Math.floor(n)));
}

function isFiniteNumber(n: unknown): n is number {
  return typeof n === 'number' && Number.isFinite(n);
}

function mergeParsed(parsed: unknown): SidecarSettings {
  if (typeof parsed !== 'object' || parsed === null) {
    return { ...DEFAULT_SIDECAR_SETTINGS };
  }
  const r = parsed as Record<string, unknown>;
  return {
    context_size: isFiniteNumber(r.context_size)
      ? r.context_size
      : DEFAULT_SIDECAR_SETTINGS.context_size,
    gpu_layers: isFiniteNumber(r.gpu_layers)
      ? r.gpu_layers
      : DEFAULT_SIDECAR_SETTINGS.gpu_layers,
    batch_size: isFiniteNumber(r.batch_size)
      ? r.batch_size
      : DEFAULT_SIDECAR_SETTINGS.batch_size,
    threads: isFiniteNumber(r.threads) ? r.threads : DEFAULT_SIDECAR_SETTINGS.threads,
    extra_args:
      typeof r.extra_args === 'string' ? r.extra_args : DEFAULT_SIDECAR_SETTINGS.extra_args,
  };
}

function validate(next: SidecarSettings): SidecarSettings {
  return {
    context_size: clamp(next.context_size, 128, 1_048_576),
    gpu_layers: Math.max(-1, Math.floor(next.gpu_layers)),
    batch_size: clamp(next.batch_size, 32, 8192),
    threads: Math.max(0, Math.floor(next.threads)),
    extra_args: String(next.extra_args ?? '').trim(),
  };
}

export const useSidecarSettings = create<State>((set) => ({
  settings: DEFAULT_SIDECAR_SETTINGS,
  loaded: false,
  load: async () => {
    try {
      const raw = await invoke<string | null>('settings_get', { key: KEY });
      if (raw) {
        try {
          const parsed: unknown = JSON.parse(raw);
          set({ settings: mergeParsed(parsed), loaded: true });
          return;
        } catch (parseErr) {
          console.error('[sidecar-settings] json parse failed, using defaults', parseErr);
        }
      }
      set({ loaded: true });
    } catch (e) {
      console.error('[sidecar-settings] load failed', e);
      set({ loaded: true });
    }
  },
  save: async (next) => {
    const validated = validate(next);
    await invoke('settings_set', {
      key: KEY,
      value: JSON.stringify(validated),
    });
    set({ settings: validated });
    return validated;
  },
  reset: async () => {
    await invoke('settings_set', {
      key: KEY,
      value: JSON.stringify(DEFAULT_SIDECAR_SETTINGS),
    });
    set({ settings: DEFAULT_SIDECAR_SETTINGS });
    return DEFAULT_SIDECAR_SETTINGS;
  },
}));
