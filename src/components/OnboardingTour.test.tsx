import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, test } from 'vitest';

import { OnboardingTour } from './OnboardingTour';

import {
  TOTAL_ONBOARDING_STEPS,
  useOnboardingStore,
} from '@/features/system/onboarding-store';

describe('OnboardingTour', () => {
  beforeEach(() => {
    useOnboardingStore.setState({ completed: false, currentStep: 0 });
  });

  afterEach(() => {
    cleanup();
    useOnboardingStore.setState({ completed: false, currentStep: 0 });
  });

  test('renders on first launch (after the small show delay)', async () => {
    render(<OnboardingTour />);
    await waitFor(() => {
      expect(screen.getByTestId('onboarding-tour')).toBeInTheDocument();
    });
  });

  test('does not render when completed', () => {
    useOnboardingStore.setState({ completed: true, currentStep: TOTAL_ONBOARDING_STEPS });
    render(<OnboardingTour />);
    expect(screen.queryByTestId('onboarding-tour')).not.toBeInTheDocument();
  });

  test('next button advances the step', async () => {
    render(<OnboardingTour />);
    await waitFor(() => {
      expect(screen.getByTestId('onboarding-tour')).toBeInTheDocument();
    });
    fireEvent.click(screen.getByTestId('onboarding-next'));
    expect(useOnboardingStore.getState().currentStep).toBe(1);
  });

  test('last step marks the tour as completed', async () => {
    useOnboardingStore.setState({ completed: false, currentStep: 3 });
    render(<OnboardingTour />);
    await waitFor(() => {
      expect(screen.getByTestId('onboarding-tour')).toBeInTheDocument();
    });
    fireEvent.click(screen.getByTestId('onboarding-next'));
    expect(useOnboardingStore.getState().completed).toBe(true);
    expect(useOnboardingStore.getState().currentStep).toBe(TOTAL_ONBOARDING_STEPS);
  });

  test('skip button marks the tour as completed', async () => {
    render(<OnboardingTour />);
    await waitFor(() => {
      expect(screen.getByTestId('onboarding-tour')).toBeInTheDocument();
    });
    fireEvent.click(screen.getByText(/skip/i));
    expect(useOnboardingStore.getState().completed).toBe(true);
  });

  test('back button decrements the step', async () => {
    useOnboardingStore.setState({ completed: false, currentStep: 2 });
    render(<OnboardingTour />);
    await waitFor(() => {
      expect(screen.getByTestId('onboarding-tour')).toBeInTheDocument();
    });
    fireEvent.click(screen.getByText(/back/i));
    expect(useOnboardingStore.getState().currentStep).toBe(1);
  });

  test('back button is hidden on first step', async () => {
    render(<OnboardingTour />);
    await waitFor(() => {
      expect(screen.getByTestId('onboarding-tour')).toBeInTheDocument();
    });
    expect(screen.queryByText(/back/i)).not.toBeInTheDocument();
  });

  test('renders four step indicator dots', async () => {
    render(<OnboardingTour />);
    await waitFor(() => {
      expect(screen.getByTestId('onboarding-tour')).toBeInTheDocument();
    });
    const tour = screen.getByTestId('onboarding-tour');
    const dots = tour.querySelectorAll('span[aria-hidden="true"]');
    expect(dots.length).toBe(4);
  });

  test('Cmd/Ctrl+Shift+? resets the tour', async () => {
    useOnboardingStore.setState({ completed: true, currentStep: TOTAL_ONBOARDING_STEPS });
    render(<OnboardingTour />);
    fireEvent.keyDown(document, { key: '?', shiftKey: true, metaKey: true });
    expect(useOnboardingStore.getState().completed).toBe(false);
    expect(useOnboardingStore.getState().currentStep).toBe(0);
  });
});
