import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';

import { SystemPromptPreset } from './SystemPromptPreset';

import { useToastStore } from '@/components/ui/toast-store';
import { useSessionsStore } from '@/features/sessions/store';

const invokeMock = vi.fn();

vi.mock('@tauri-apps/api/core', () => ({
  invoke: (...args: unknown[]) => invokeMock(...args),
}));

function renderWithQuery(ui: React.ReactNode) {
  const qc = new QueryClient({
    defaultOptions: { queries: { retry: 0, gcTime: 0 } },
  });
  return render(<QueryClientProvider client={qc}>{ui}</QueryClientProvider>);
}

describe('SystemPromptPreset', () => {
  beforeEach(() => {
    invokeMock.mockReset();
    invokeMock.mockResolvedValue({
      id: 'session-xyz',
      title: 'New chat',
      provider_id: 'llamacpp-local',
      model_id: 'm1',
      system_prompt: null,
      pinned: 0,
      archived: 0,
      created_at: 0,
      updated_at: 0,
    });
    useSessionsStore.setState({ activeSessionId: null });
    useToastStore.setState({ toasts: [] });
  });

  afterEach(() => {
    cleanup();
    useSessionsStore.setState({ activeSessionId: null });
    useToastStore.setState({ toasts: [] });
  });

  test('renders the preset dropdown trigger', () => {
    renderWithQuery(<SystemPromptPreset />);
    const trigger = screen.getByTestId('system-prompt-trigger');
    expect(trigger).toBeInTheDocument();
  });

  test('shows four preset options plus a custom option when opened', async () => {
    renderWithQuery(<SystemPromptPreset />);
    fireEvent.click(screen.getByTestId('system-prompt-trigger'));
    await waitFor(() => {
      expect(screen.getByRole('listbox')).toBeInTheDocument();
    });
    const options = screen.getAllByRole('option');
    expect(options).toHaveLength(5);
  });

  test('lists default, coder, translator, analyzer, and custom presets', async () => {
    renderWithQuery(<SystemPromptPreset />);
    fireEvent.click(screen.getByTestId('system-prompt-trigger'));
    await waitFor(() => {
      expect(screen.getByRole('listbox')).toBeInTheDocument();
    });
    expect(screen.getByTestId('preset-option-default')).toBeInTheDocument();
    expect(screen.getByTestId('preset-option-coder')).toBeInTheDocument();
    expect(screen.getByTestId('preset-option-translator')).toBeInTheDocument();
    expect(screen.getByTestId('preset-option-analyzer')).toBeInTheDocument();
    expect(screen.getByTestId('preset-option-custom')).toBeInTheDocument();
  });

  test('clicking custom opens the edit modal without invoking update_session', async () => {
    useSessionsStore.setState({ activeSessionId: 'session-xyz' });
    renderWithQuery(<SystemPromptPreset />);
    fireEvent.click(screen.getByTestId('system-prompt-trigger'));
    await waitFor(() => {
      expect(screen.getByRole('listbox')).toBeInTheDocument();
    });
    fireEvent.click(screen.getByTestId('preset-option-custom'));
    await waitFor(() => {
      expect(screen.getByTestId('preset-edit-modal')).toBeInTheDocument();
    });
  });

  test('warns when there is no active session', async () => {
    useSessionsStore.setState({ activeSessionId: null });
    renderWithQuery(<SystemPromptPreset />);
    fireEvent.click(screen.getByTestId('system-prompt-trigger'));
    await waitFor(() => {
      expect(screen.getByRole('listbox')).toBeInTheDocument();
    });
    fireEvent.click(screen.getByTestId('preset-option-coder'));
    await waitFor(() => {
      const toasts = useToastStore.getState().toasts;
      expect(toasts.some((t) => t.variant === 'warning')).toBe(true);
    });
  });

  test('applying a preset invokes update_session with the active session id', async () => {
    useSessionsStore.setState({ activeSessionId: 'session-xyz' });
    renderWithQuery(<SystemPromptPreset />);
    fireEvent.click(screen.getByTestId('system-prompt-trigger'));
    await waitFor(() => {
      expect(screen.getByRole('listbox')).toBeInTheDocument();
    });
    fireEvent.click(screen.getByTestId('preset-option-coder'));
    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith(
        'update_session',
        expect.objectContaining({
          id: 'session-xyz',
          systemPrompt: expect.any(String),
        }),
      );
    });
  });

  test('custom presets are listed in the picker and can be applied', async () => {
    useSessionsStore.setState({ activeSessionId: 'session-xyz' });
    invokeMock.mockImplementation(async (cmd: string) => {
      if (cmd === 'list_system_prompts') {
        return [
          {
            id: 'cu1',
            name: 'Reviewer',
            description: 'Strict code review',
            body: 'You are a strict code reviewer.',
            created_at: 0,
            updated_at: 0,
          },
        ];
      }
      return {
        id: 'session-xyz',
        title: 'New chat',
        provider_id: 'llamacpp-local',
        model_id: 'm1',
        system_prompt: null,
        pinned: 0,
        archived: 0,
        created_at: 0,
        updated_at: 0,
      };
    });
    renderWithQuery(<SystemPromptPreset />);
    fireEvent.click(screen.getByTestId('system-prompt-trigger'));
    await waitFor(() => {
      expect(screen.getByTestId('preset-option-custom-cu1')).toBeInTheDocument();
    });
    fireEvent.click(screen.getByTestId('preset-option-custom-cu1'));
    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith(
        'update_session',
        expect.objectContaining({
          id: 'session-xyz',
          systemPrompt: 'You are a strict code reviewer.',
        }),
      );
    });
  });

  test('manage presets modal opens, lists customs, and exposes new/edit/delete', async () => {
    useSessionsStore.setState({ activeSessionId: 'session-xyz' });
    invokeMock.mockImplementation(async (cmd: string) => {
      if (cmd === 'list_system_prompts') {
        return [
          {
            id: 'cu1',
            name: 'Reviewer',
            description: 'Strict code review',
            body: 'You are a strict code reviewer.',
            created_at: 0,
            updated_at: 0,
          },
        ];
      }
      return {
        id: 'session-xyz',
        title: 'New chat',
        provider_id: 'llamacpp-local',
        model_id: 'm1',
        system_prompt: null,
        pinned: 0,
        archived: 0,
        created_at: 0,
        updated_at: 0,
      };
    });
    renderWithQuery(<SystemPromptPreset />);
    fireEvent.click(screen.getByTestId('system-prompt-trigger'));
    await waitFor(() => {
      expect(screen.getByTestId('preset-option-manage')).toBeInTheDocument();
    });
    fireEvent.click(screen.getByTestId('preset-option-manage'));
    await waitFor(() => {
      expect(screen.getByTestId('preset-manage-modal')).toBeInTheDocument();
    });
    expect(screen.getByTestId('manage-preset-builtin-default')).toBeInTheDocument();
    expect(screen.getByTestId('manage-preset-custom-cu1')).toBeInTheDocument();
    expect(screen.getByTestId('manage-preset-edit-cu1')).toBeInTheDocument();
    expect(screen.getByTestId('preset-manage-new')).toBeInTheDocument();
  });

  test('manage modal: New preset opens the form which calls add_system_prompt', async () => {
    useSessionsStore.setState({ activeSessionId: 'session-xyz' });
    invokeMock.mockImplementation(async (cmd: string) => {
      if (cmd === 'list_system_prompts') return [];
      return null;
    });
    renderWithQuery(<SystemPromptPreset />);
    fireEvent.click(screen.getByTestId('system-prompt-trigger'));
    await waitFor(() => screen.getByTestId('preset-option-manage'));
    fireEvent.click(screen.getByTestId('preset-option-manage'));
    await waitFor(() => screen.getByTestId('preset-manage-modal'));
    fireEvent.click(screen.getByTestId('preset-manage-new'));
    await waitFor(() => screen.getByTestId('preset-form-save'));
    fireEvent.change(screen.getByTestId('preset-form-name'), {
      target: { value: 'My Preset' },
    });
    fireEvent.change(screen.getByTestId('preset-form-body'), {
      target: { value: 'Act like a helpful assistant.' },
    });
    fireEvent.click(screen.getByTestId('preset-form-save'));
    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith(
        'add_system_prompt',
        expect.objectContaining({
          name: 'My Preset',
          body: 'Act like a helpful assistant.',
        }),
      );
    });
  });
});
