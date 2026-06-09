import { create } from 'zustand';
import { persist } from 'zustand/middleware';

import type { ProviderInfo, SidecarInfo } from './api';

interface ProvidersState {
  providers: ProviderInfo[];
  sidecar: SidecarInfo | null;
  sidecarError: string | null;
  isStarting: boolean;
  activeProviderId: string;
  activeModelId: string | null;
  setProviders: (providers: ProviderInfo[]) => void;
  setSidecar: (info: SidecarInfo | null) => void;
  setSidecarError: (err: string | null) => void;
  setIsStarting: (v: boolean) => void;
  setActiveProviderId: (id: string) => void;
  setActiveModelId: (id: string | null) => void;
}

export const useProvidersStore = create<ProvidersState>()(
  persist(
    (set) => ({
      providers: [],
      sidecar: null,
      sidecarError: null,
      isStarting: false,
      activeProviderId: 'llamacpp-local',
      activeModelId: null,
      setProviders: (providers) => set({ providers }),
      setSidecar: (sidecar) => set({ sidecar }),
      setSidecarError: (sidecarError) => set({ sidecarError }),
      setIsStarting: (isStarting) => set({ isStarting }),
      setActiveProviderId: (activeProviderId) => set({ activeProviderId }),
      setActiveModelId: (activeModelId) => set({ activeModelId }),
    }),
    {
      name: 'heliusai-providers',
      partialize: (state) => ({ activeProviderId: state.activeProviderId }),
    },
  ),
);
