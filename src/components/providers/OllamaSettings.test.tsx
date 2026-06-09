import { invoke } from '@tauri-apps/api/core';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
}));

import { OllamaSettings } from './OllamaSettings';

describe('OllamaSettings', () => {
  beforeEach(() => {
    vi.mocked(invoke).mockReset();
  });

  afterEach(() => {
    cleanup();
    vi.restoreAllMocks();
  });

  test('renders all 3 fields', async () => {
    vi.mocked(invoke).mockResolvedValueOnce(null);
    render(<OllamaSettings />);
    expect(screen.getByText('Base URL')).toBeInTheDocument();
    expect(screen.getByText('Request timeout (seconds)')).toBeInTheDocument();
    expect(screen.getByText('Think mode')).toBeInTheDocument();
  });

  test('all inputs are type="text" (not type="number")', async () => {
    vi.mocked(invoke).mockResolvedValueOnce(null);
    render(<OllamaSettings />);
    expect(screen.getByTestId('ollama-base-url').getAttribute('type')).toBe('text');
    expect(screen.getByTestId('ollama-timeout').getAttribute('type')).toBe('text');
  });

  test('accepts any free-text input without blocking', async () => {
    vi.mocked(invoke).mockResolvedValueOnce(null);
    render(<OllamaSettings />);
    const url = screen.getByTestId('ollama-base-url') as HTMLInputElement;
    fireEvent.change(url, { target: { value: 'not a url' } });
    expect(url.value).toBe('not a url');
    const timeout = screen.getByTestId('ollama-timeout') as HTMLInputElement;
    fireEvent.change(timeout, { target: { value: 'abc' } });
    expect(timeout.value).toBe('abc');
  });

  test('invalid base URL shows error and does NOT persist', async () => {
    vi.mocked(invoke).mockResolvedValueOnce(null);
    render(<OllamaSettings />);

    const url = screen.getByTestId('ollama-base-url');
    fireEvent.change(url, { target: { value: 'not a url' } });
    fireEvent.click(screen.getByTestId('ollama-save'));

    await waitFor(() => {
      expect(screen.getByTestId('ollama-base-url-error')).toBeInTheDocument();
    });
    expect(invoke).not.toHaveBeenCalledWith(
      'settings_set',
      expect.objectContaining({ key: 'ollama.config' }),
    );
  });

  test('timeout below 5 seconds shows error', async () => {
    vi.mocked(invoke).mockResolvedValueOnce(null);
    render(<OllamaSettings />);

    fireEvent.change(screen.getByTestId('ollama-timeout'), { target: { value: '2' } });
    fireEvent.click(screen.getByTestId('ollama-save'));

    await waitFor(() => {
      expect(screen.getByTestId('ollama-timeout-error')).toBeInTheDocument();
    });
  });

  test('timeout above 3600 shows error', async () => {
    vi.mocked(invoke).mockResolvedValueOnce(null);
    render(<OllamaSettings />);

    fireEvent.change(screen.getByTestId('ollama-timeout'), { target: { value: '7200' } });
    fireEvent.click(screen.getByTestId('ollama-save'));

    await waitFor(() => {
      expect(screen.getByTestId('ollama-timeout-error')).toBeInTheDocument();
    });
  });

  test('Save with valid values persists and shows "Saved" feedback', async () => {
    vi.mocked(invoke).mockResolvedValueOnce(null); // initial load
    vi.mocked(invoke).mockResolvedValueOnce(undefined); // save
    render(<OllamaSettings />);

    fireEvent.click(screen.getByTestId('ollama-save'));

    await waitFor(() => {
      expect(screen.getByTestId('ollama-saved-feedback')).toBeInTheDocument();
    });
    expect(invoke).toHaveBeenCalledWith(
      'settings_set',
      expect.objectContaining({ key: 'ollama.config' }),
    );
  });

  test('think mode select supports all three options', async () => {
    vi.mocked(invoke).mockResolvedValueOnce(null);
    render(<OllamaSettings />);
    const select = screen.getByTestId('ollama-think-mode') as HTMLSelectElement;
    expect(select.options).toHaveLength(3);
    expect(Array.from(select.options).map((o) => o.value)).toEqual([
      'auto',
      'on',
      'off',
    ]);
    fireEvent.change(select, { target: { value: 'on' } });
    expect(select.value).toBe('on');
  });

  test('Reset returns fields to defaults and clears errors', async () => {
    vi.mocked(invoke).mockResolvedValueOnce(null);
    render(<OllamaSettings />);

    fireEvent.change(screen.getByTestId('ollama-base-url'), {
      target: { value: 'not a url' },
    });
    fireEvent.click(screen.getByTestId('ollama-save'));
    await waitFor(() => {
      expect(screen.getByTestId('ollama-base-url-error')).toBeInTheDocument();
    });

    fireEvent.click(screen.getByRole('button', { name: /Reset/i }));

    await waitFor(() => {
      const url = screen.getByTestId('ollama-base-url') as HTMLInputElement;
      expect(url.value).toBe('http://localhost:11434');
    });
    expect(
      screen.queryByTestId('ollama-base-url-error'),
    ).not.toBeInTheDocument();
  });
});
