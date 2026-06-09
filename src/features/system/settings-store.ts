import { create } from 'zustand';
import { persist } from 'zustand/middleware';

export type Theme = 'light' | 'dark' | 'system';
export type EffectiveTheme = 'light' | 'dark';

interface SettingsState {
  theme: Theme;
  effectiveTheme: EffectiveTheme;
  setTheme: (theme: Theme) => void;
}

function systemPrefersDark(): boolean {
  if (typeof window === 'undefined' || !window.matchMedia) return false;
  return window.matchMedia('(prefers-color-scheme: dark)').matches;
}

function resolveEffective(theme: Theme): EffectiveTheme {
  if (theme === 'light') return 'light';
  if (theme === 'dark') return 'dark';
  return systemPrefersDark() ? 'dark' : 'light';
}

function applyThemeClass(effective: EffectiveTheme): void {
  if (typeof document === 'undefined') return;
  const root = document.documentElement;
  root.classList.remove('theme-light', 'theme-dark');
  root.classList.add(`theme-${effective}`);
}

export const useSettingsStore = create<SettingsState>()(
  persist(
    (set) => {
      const initialTheme: Theme = 'system';
      const initialEffective = resolveEffective(initialTheme);
      return {
        theme: initialTheme,
        effectiveTheme: initialEffective,
        setTheme: (theme) => {
          const effective = resolveEffective(theme);
          if (typeof console !== 'undefined') {
            console.info('[theme] setting to', theme, '-> effective', effective);
          }
          applyThemeClass(effective);
          set({ theme, effectiveTheme: effective });
        },
      };
    },
    {
      name: 'heliusai-settings',
      onRehydrateStorage: () => (state) => {
        if (!state) return;
        applyThemeClass(resolveEffective(state.theme));
        state.effectiveTheme = resolveEffective(state.theme);
      },
    },
  ),
);

if (typeof window !== 'undefined' && window.matchMedia) {
  const mq = window.matchMedia('(prefers-color-scheme: dark)');
  const handler = () => {
    if (useSettingsStore.getState().theme === 'system') {
      useSettingsStore.getState().setTheme('system');
    }
  };
  if (typeof mq.addEventListener === 'function') {
    mq.addEventListener('change', handler);
  }
  applyThemeClass(resolveEffective(useSettingsStore.getState().theme));
}
