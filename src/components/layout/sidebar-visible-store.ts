import { create } from 'zustand';

interface State {
  sidebarVisible: boolean;
  setSidebarVisible: (v: boolean) => void;
  toggleSidebar: () => void;
}

export const useSidebarVisibility = create<State>((set, get) => ({
  sidebarVisible: true,
  setSidebarVisible: (v) => set({ sidebarVisible: v }),
  toggleSidebar: () => set({ sidebarVisible: !get().sidebarVisible }),
}));
