import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { create } from 'zustand';

import type { DownloadState } from './api';

export interface DownloadProgressEntry {
  id: string;
  bytes_done: number;
  bytes_total: number | null;
  speed_bps: number;
  state: DownloadState;
  error: string | null;
  repo?: string;
  file?: string;
  startedAt: number;
}

interface DownloadProgressStore {
  entries: Map<string, DownloadProgressEntry>;
  unlisten: UnlistenFn | null;
  initialized: boolean;
  init: () => Promise<void>;
  cleanup: () => void;
  /** Optimistically add a queued entry before first progress event arrives. */
  addQueued: (id: string, repo: string, file: string) => void;
  update: (e: DownloadProgressEntry) => void;
  remove: (id: string) => void;
}

export const useDownloadProgressStore = create<DownloadProgressStore>((set, get) => ({
  entries: new Map(),
  unlisten: null,
  initialized: false,

  init: async () => {
    if (get().initialized) return;
    if (import.meta.env.DEV) console.info('[DownloadProgress] subscribing to download://progress');
    const unlisten = await listen<Omit<DownloadProgressEntry, 'startedAt'>>(
      'download://progress',
      (e) => {
        if (import.meta.env.DEV) console.info('[DownloadProgress] event:', e.payload);
        const prev = get().entries.get(e.payload.id);
        set((s) => {
          const next = new Map(s.entries);
          next.set(e.payload.id, {
            ...e.payload,
            startedAt: prev?.startedAt ?? Date.now(),
          });
          return { entries: next };
        });
        if (
          e.payload.state === 'completed' ||
          e.payload.state === 'cancelled' ||
          e.payload.state === 'failed'
        ) {
          setTimeout(() => {
            set((s) => {
              if (!s.entries.has(e.payload.id)) return s;
              const next = new Map(s.entries);
              next.delete(e.payload.id);
              return { entries: next };
            });
          }, 3000);
        }
      },
    );

    // Слушаем уведомления об изменении локальных моделей (после завершения скачивания).
    // Триггерим refetch в react-query.
    const unlistenModels = await listen('local_models://changed', () => {
      window.dispatchEvent(new CustomEvent('heliusai:local-models-changed'));
    });

    set((s) => ({
      ...s,
      unlisten: () => {
        unlisten();
        unlistenModels();
      },
      initialized: true,
    }));
    if (import.meta.env.DEV) console.info('[DownloadProgress] subscribed');
  },

  cleanup: () => {
    const { unlisten } = get();
    if (unlisten) {
      unlisten();
      set({ unlisten: null, initialized: false });
    }
  },

  addQueued: (id, repo, file) => {
    // Ensure listener is attached before the backend starts emitting.
    const s = get();
    if (!s.initialized) {
      void s.init();
    }
    set((cur) => {
      const next = new Map(cur.entries);
      next.set(id, {
        id,
        bytes_done: 0,
        bytes_total: null,
        speed_bps: 0,
        state: 'queued',
        error: null,
        repo,
        file,
        startedAt: Date.now(),
      });
      return { entries: next };
    });
  },

  update: (e) => {
    set((s) => {
      const prev = s.entries.get(e.id);
      const next = new Map(s.entries);
      next.set(e.id, { ...e, startedAt: prev?.startedAt ?? Date.now() });
      return { entries: next };
    });
  },

  remove: (id) => {
    set((s) => {
      if (!s.entries.has(id)) return s;
      const next = new Map(s.entries);
      next.delete(id);
      return { entries: next };
    });
  },
}));
