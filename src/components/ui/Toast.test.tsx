import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { act } from 'react';
import { afterEach, beforeEach, describe, expect, test } from 'vitest';

import { ToastContainer } from './Toast';
import { toast, useToastStore } from './toast-store';

describe('ToastContainer', () => {
  beforeEach(() => {
    useToastStore.setState({ toasts: [] });
  });

  afterEach(() => {
    cleanup();
  });

  test('renders nothing when there are no toasts', () => {
    const { container } = render(<ToastContainer />);
    expect(container.firstChild).toBeNull();
    expect(document.body.querySelector('[data-testid="toast-container"]')).toBeNull();
  });

  test('renders a success toast and dismisses on X click', async () => {
    render(<ToastContainer />);
    act(() => {
      toast.success('Saved', 'Your changes are live');
    });
    // Toast push happens via the store — the component re-renders on
    // the next React tick.
    const item = await screen.findByTestId('toast-success');
    expect(item).toBeInTheDocument();
    expect(item.textContent).toContain('Saved');
    expect(item.textContent).toContain('Your changes are live');
    fireEvent.click(screen.getByLabelText('Dismiss'));
    await waitFor(() => {
      expect(useToastStore.getState().toasts).toEqual([]);
    });
  });

  test('renders error / warning / info variants', async () => {
    render(<ToastContainer />);
    act(() => {
      toast.error('Boom');
      toast.warning('Be careful');
      toast.info('FYI');
    });
    expect(await screen.findByTestId('toast-error')).toBeInTheDocument();
    expect(await screen.findByTestId('toast-warning')).toBeInTheDocument();
    expect(await screen.findByTestId('toast-info')).toBeInTheDocument();
  });

  test('does not render description when omitted', async () => {
    render(<ToastContainer />);
    act(() => {
      toast.info('Title only');
    });
    const item = await screen.findByTestId('toast-info');
    expect(item.textContent).toBe('Title only');
  });
});
