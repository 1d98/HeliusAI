import { invoke } from '@tauri-apps/api/core';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
}));

import { SidecarSettings } from './SidecarSettings';

import { DEFAULT_SIDECAR_SETTINGS, useSidecarSettings } from '@/features/sidecar/settings-store';

describe('SidecarSettings', () => {
  beforeEach(() => {
    useSidecarSettings.setState({
      settings: { ...DEFAULT_SIDECAR_SETTINGS },
      loaded: false,
    });
    vi.mocked(invoke).mockReset();
  });

  afterEach(() => {
    cleanup();
    vi.restoreAllMocks();
  });

  test('renders all 5 fields', () => {
    render(<SidecarSettings />);
    expect(screen.getByText('Context size')).toBeInTheDocument();
    expect(screen.getByText('GPU layers')).toBeInTheDocument();
    expect(screen.getByText('Batch size')).toBeInTheDocument();
    expect(screen.getByText('Threads')).toBeInTheDocument();
    expect(screen.getByText('Extra arguments')).toBeInTheDocument();
  });

  test('all numeric inputs are type="text" (not type="number")', () => {
    render(<SidecarSettings />);
    const numeric = [
      screen.getByTestId('sidecar-context-size'),
      screen.getByTestId('sidecar-gpu-layers'),
      screen.getByTestId('sidecar-batch-size'),
      screen.getByTestId('sidecar-threads'),
    ];
    for (const input of numeric) {
      expect(input.getAttribute('type')).toBe('text');
    }
  });

  test('accepts any free-text input without blocking', () => {
    render(<SidecarSettings />);
    const ctx = screen.getByTestId('sidecar-context-size') as HTMLInputElement;
    fireEvent.change(ctx, { target: { value: '' } });
    expect(ctx.value).toBe('');
    fireEvent.change(ctx, { target: { value: '-1' } });
    expect(ctx.value).toBe('-1');
    fireEvent.change(ctx, { target: { value: 'abc' } });
    expect(ctx.value).toBe('abc');
    fireEvent.change(ctx, { target: { value: '999999' } });
    expect(ctx.value).toBe('999999');
  });

  test('Save with empty context_size shows inline error and does NOT persist', async () => {
    render(<SidecarSettings />);
    const ctx = screen.getByTestId('sidecar-context-size');
    fireEvent.change(ctx, { target: { value: '' } });
    fireEvent.click(screen.getByTestId('sidecar-save'));

    await waitFor(() => {
      expect(screen.getByText(/at least 128/)).toBeInTheDocument();
    });
    expect(invoke).not.toHaveBeenCalledWith(
      'settings_set',
      expect.objectContaining({ key: 'sidecar.options' }),
    );
  });

  test('Save with valid values persists and shows "Saved" feedback', async () => {
    vi.mocked(invoke).mockResolvedValueOnce(undefined);
    render(<SidecarSettings />);

    fireEvent.click(screen.getByTestId('sidecar-save'));

    await waitFor(() => {
      expect(screen.getByTestId('sidecar-saved-feedback')).toBeInTheDocument();
    });
    expect(invoke).toHaveBeenCalledWith(
      'settings_set',
      expect.objectContaining({ key: 'sidecar.options' }),
    );
  });

  test('Save with out-of-range context_size shows error', async () => {
    render(<SidecarSettings />);
    fireEvent.change(screen.getByTestId('sidecar-context-size'), {
      target: { value: '5' },
    });
    fireEvent.click(screen.getByTestId('sidecar-save'));

    await waitFor(() => {
      expect(screen.getByText(/at least 128/)).toBeInTheDocument();
    });
    expect(invoke).not.toHaveBeenCalledWith(
      'settings_set',
      expect.objectContaining({ key: 'sidecar.options' }),
    );
  });

  test('Reset returns all fields to defaults and clears errors', async () => {
    vi.mocked(invoke).mockResolvedValueOnce(undefined);
    render(<SidecarSettings />);

    // First produce a validation error
    fireEvent.change(screen.getByTestId('sidecar-context-size'), {
      target: { value: '5' },
    });
    fireEvent.click(screen.getByTestId('sidecar-save'));
    await waitFor(() => {
      expect(screen.getByText(/at least 128/)).toBeInTheDocument();
    });

    // Now click Reset — invoke is already mocked, but the reset
    // call path needs a fresh mock value (none needed for void).
    vi.mocked(invoke).mockResolvedValueOnce(undefined);
    fireEvent.click(screen.getByRole('button', { name: /Reset to defaults/i }));

    await waitFor(() => {
      const ctx = screen.getByTestId('sidecar-context-size') as HTMLInputElement;
      expect(ctx.value).toBe(String(DEFAULT_SIDECAR_SETTINGS.context_size));
    });
    expect(
      screen.queryByText(/at least 128/),
    ).not.toBeInTheDocument();
    expect(
      (screen.getByTestId('sidecar-gpu-layers') as HTMLInputElement).value,
    ).toBe(String(DEFAULT_SIDECAR_SETTINGS.gpu_layers));
  });

  test('info banner describes chat-driven auto-start', () => {
    // Regression: the banner used to mention a "Save & restart"
    // flow that no longer exists. Auto-start is now driven by
    // `chat_stream` on the backend, so the banner must describe
    // that instead.
    render(<SidecarSettings />);
    expect(
      screen.getByText(/automatically when you send a message/i),
    ).toBeInTheDocument();
    expect(screen.queryByText(/Save & restart/i)).not.toBeInTheDocument();
  });

  test('invalid gpu_layers (below -1) shows error', async () => {
    render(<SidecarSettings />);
    fireEvent.change(screen.getByTestId('sidecar-gpu-layers'), {
      target: { value: '-5' },
    });
    fireEvent.click(screen.getByTestId('sidecar-save'));

    await waitFor(() => {
      expect(screen.getByText(/at least -1/)).toBeInTheDocument();
    });
  });

  test('loads persisted settings on mount and populates form', async () => {
    const persisted = JSON.stringify({
      context_size: 262144,
      gpu_layers: -1,
      batch_size: 4096,
      threads: 0,
      extra_args: '',
    });
    vi.mocked(invoke).mockResolvedValueOnce(persisted);

    render(<SidecarSettings />);

    await waitFor(() => {
      const input = screen.getByTestId('sidecar-context-size') as HTMLInputElement;
      expect(input.value).toBe('262144');
    });
    expect((screen.getByTestId('sidecar-gpu-layers') as HTMLInputElement).value).toBe('-1');
    expect((screen.getByTestId('sidecar-batch-size') as HTMLInputElement).value).toBe('4096');
    expect(invoke).toHaveBeenCalledWith('settings_get', { key: 'sidecar.options' });
  });

  test('does not re-sync draft to defaults when store re-renders with the same reference', async () => {
    vi.mocked(invoke).mockResolvedValueOnce(
      JSON.stringify({
        context_size: 8192,
        gpu_layers: 0,
        batch_size: 256,
        threads: 4,
        extra_args: '',
      }),
    );

    render(<SidecarSettings />);

    await waitFor(() => {
      const input = screen.getByTestId('sidecar-context-size') as HTMLInputElement;
      expect(input.value).toBe('8192');
    });

    // User edits the form. The store settings reference is unchanged,
    // so the draft must not be reset to the stored value.
    fireEvent.change(screen.getByTestId('sidecar-context-size'), {
      target: { value: '12345' },
    });
    expect((screen.getByTestId('sidecar-context-size') as HTMLInputElement).value).toBe('12345');

    // Force a re-render with the same store state — the draft should
    // remain on the user's typed value, not snap back to 8192.
    useSidecarSettings.setState((s) => ({ ...s }));
    await waitFor(() => {
      expect(
        (screen.getByTestId('sidecar-context-size') as HTMLInputElement).value,
      ).toBe('12345');
    });
  });
});
