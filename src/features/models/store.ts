import { create } from 'zustand';
import { persist } from 'zustand/middleware';

import type { LocalModel } from './api';

interface ModelsState {
  selectedLocalModelId: string | null;
  selectedRemoteModelId: string | null;
  activeRemoteModelId: string | null;
  setSelectedLocalModelId: (id: string | null) => void;
  setSelectedRemoteModelId: (id: string | null) => void;
  setActiveRemoteModelId: (id: string | null) => void;
  getActiveDisplayName: (localModels: LocalModel[]) => string;
}

export const useModelsStore = create<ModelsState>()(
  persist(
    (set, get) => ({
      selectedLocalModelId: null,
      selectedRemoteModelId: null,
      activeRemoteModelId: null,
      setSelectedLocalModelId: (id) => set({ selectedLocalModelId: id }),
      setSelectedRemoteModelId: (id) => set({ selectedRemoteModelId: id }),
      setActiveRemoteModelId: (id) => set({ activeRemoteModelId: id }),
      getActiveDisplayName: (localModels) => {
        const { selectedLocalModelId, selectedRemoteModelId } = get();
        if (selectedLocalModelId) {
          const m = localModels.find((m) => m.id === selectedLocalModelId);
          return m?.display_name ?? 'No model selected';
        }
        return selectedRemoteModelId ?? 'No model selected';
      },
    }),
    {
      name: 'heliusai-models',
      partialize: (state) => ({
        selectedLocalModelId: state.selectedLocalModelId,
        selectedRemoteModelId: state.selectedRemoteModelId,
        activeRemoteModelId: state.activeRemoteModelId,
      }),
    },
  ),
);
