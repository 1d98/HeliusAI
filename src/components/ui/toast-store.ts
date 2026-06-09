import { create } from 'zustand';

export type ToastVariant = 'success' | 'error' | 'info' | 'warning';

export interface Toast {
  id: string;
  variant: ToastVariant;
  title: string;
  description?: string;
  duration_ms?: number;
}

interface State {
  toasts: Toast[];
  push: (t: Omit<Toast, 'id'>) => string;
  dismiss: (id: string) => void;
  clear: () => void;
}

export const useToastStore = create<State>((set, get) => ({
  toasts: [],
  push: (t) => {
    const id = `toast-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
    const toast: Toast = { id, duration_ms: 5000, ...t };
    set({ toasts: [...get().toasts, toast] });
    if (toast.duration_ms && toast.duration_ms > 0) {
      setTimeout(() => get().dismiss(id), toast.duration_ms);
    }
    return id;
  },
  dismiss: (id) => set({ toasts: get().toasts.filter((t) => t.id !== id) }),
  clear: () => set({ toasts: [] }),
}));

export const toast = {
  success: (title: string, description?: string) =>
    useToastStore.getState().push({ variant: 'success', title, description }),
  error: (title: string, description?: string) =>
    useToastStore.getState().push({
      variant: 'error',
      title,
      description,
      duration_ms: 8000,
    }),
  warning: (title: string, description?: string) =>
    useToastStore.getState().push({
      variant: 'warning',
      title,
      description,
      duration_ms: 6000,
    }),
  info: (title: string, description?: string) =>
    useToastStore.getState().push({ variant: 'info', title, description }),
};
