import { create } from 'zustand';
import { persist } from 'zustand/middleware';

interface OnboardingState {
  completed: boolean;
  currentStep: number;
  setStep: (n: number) => void;
  next: () => void;
  prev: () => void;
  skip: () => void;
  reset: () => void;
}

export const TOTAL_ONBOARDING_STEPS = 4;

export const useOnboardingStore = create<OnboardingState>()(
  persist(
    (set, get) => ({
      completed: false,
      currentStep: 0,
      setStep: (n) =>
        set({
          currentStep: Math.max(0, Math.min(TOTAL_ONBOARDING_STEPS, n)),
        }),
      next: () => {
        const n = get().currentStep + 1;
        if (n >= TOTAL_ONBOARDING_STEPS) {
          set({ currentStep: TOTAL_ONBOARDING_STEPS, completed: true });
        } else {
          set({ currentStep: n });
        }
      },
      prev: () =>
        set((s) => ({ currentStep: Math.max(0, s.currentStep - 1) })),
      skip: () => set({ completed: true, currentStep: TOTAL_ONBOARDING_STEPS }),
      reset: () => set({ completed: false, currentStep: 0 }),
    }),
    { name: 'heliusai-onboarding' },
  ),
);
