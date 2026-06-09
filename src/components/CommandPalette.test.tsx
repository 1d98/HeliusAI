import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';

import { CommandPalette } from './CommandPalette';

vi.mock('@/features/sessions/queries', () => ({
  useSessions: vi.fn(),
  useCreateSession: () => ({ mutate: vi.fn(), isPending: false }),
  useRenameSession: () => ({ mutate: vi.fn() }),
  usePinSession: () => ({ mutate: vi.fn() }),
  useArchiveSession: () => ({ mutate: vi.fn() }),
  useDeleteSession: () => ({ mutate: vi.fn() }),
}));

import type { ReactNode } from 'react';

import { useSessions } from '@/features/sessions/queries';
import { useSettingsStore } from '@/features/system/settings-store';
import { navigate } from '@/lib/navigation';

const useSessionsMock = vi.mocked(useSessions);

function makeWrapper() {
  const qc = new QueryClient({
    defaultOptions: { queries: { retry: 0, refetchOnWindowFocus: false } },
  });
  return function Wrapper({ children }: { children: ReactNode }) {
    return <QueryClientProvider client={qc}>{children}</QueryClientProvider>;
  };
}

describe('CommandPalette', () => {
  beforeEach(() => {
    useSessionsMock.mockReturnValue({
      data: undefined,
      isLoading: false,
      isError: false,
      // eslint-disable-next-line @typescript-eslint/no-explicit-any
    } as any);
    useSettingsStore.setState({
      theme: 'system',
      effectiveTheme: 'light',
      setTheme: useSettingsStore.getState().setTheme,
    });
    window.history.pushState({}, '', '/');
  });

  afterEach(() => {
    cleanup();
    vi.restoreAllMocks();
  });

  test('renders nothing when closed', () => {
    render(<CommandPalette open={false} onClose={() => {}} />, { wrapper: makeWrapper() });
    expect(document.body.querySelector('[data-testid="command-palette"]')).toBeNull();
  });

  test('renders when open', () => {
    render(<CommandPalette open onClose={() => {}} />, {
      wrapper: makeWrapper(),
    });
    expect(screen.getByTestId('command-palette')).toBeInTheDocument();
    expect(screen.getByTestId('command-palette-input')).toBeInTheDocument();
  });

  test('shows all built-in commands by default', () => {
    render(<CommandPalette open onClose={() => {}} />, {
      wrapper: makeWrapper(),
    });
    expect(screen.getByTestId('command-palette-item-new-chat')).toBeInTheDocument();
    expect(screen.getByTestId('command-palette-item-go-chat')).toBeInTheDocument();
    expect(screen.getByTestId('command-palette-item-go-models')).toBeInTheDocument();
    expect(screen.getByTestId('command-palette-item-go-settings')).toBeInTheDocument();
    expect(screen.getByTestId('command-palette-item-theme-dark')).toBeInTheDocument();
  });

  test('filters items by query (label substring)', () => {
    render(<CommandPalette open onClose={() => {}} />, {
      wrapper: makeWrapper(),
    });
    const input = screen.getByTestId('command-palette-input');
    fireEvent.change(input, { target: { value: 'settings' } });
    expect(screen.getByTestId('command-palette-item-go-settings')).toBeInTheDocument();
    expect(screen.queryByTestId('command-palette-item-theme-dark')).not.toBeInTheDocument();
  });

  test('filters items by keyword', () => {
    render(<CommandPalette open onClose={() => {}} />, {
      wrapper: makeWrapper(),
    });
    const input = screen.getByTestId('command-palette-input');
    fireEvent.change(input, { target: { value: 'create' } });
    expect(screen.getByTestId('command-palette-item-new-chat')).toBeInTheDocument();
  });

  test('shows empty state when no match and no query text', () => {
    render(<CommandPalette open onClose={() => {}} />, {
      wrapper: makeWrapper(),
    });
    // Whitespace-only queries should not surface the "Ask the model" item.
    const input = screen.getByTestId('command-palette-input');
    fireEvent.change(input, { target: { value: '   ' } });
    // No matches for whitespace -> the "Ask the model" guard requires a
    // non-empty trimmed query, so the empty state should still be shown.
    expect(screen.queryByTestId('command-palette-item-ask-model')).toBeNull();
  });

  test('shows "Ask the model" fallback when no match but query has text', () => {
    render(<CommandPalette open onClose={() => {}} />, {
      wrapper: makeWrapper(),
    });
    const input = screen.getByTestId('command-palette-input');
    fireEvent.change(input, { target: { value: 'zzzzzz' } });
    const item = screen.getByTestId('command-palette-item-ask-model');
    expect(item).toBeInTheDocument();
    expect(item.textContent).toContain('Ask the model');
    expect(screen.queryByTestId('command-palette-empty')).toBeNull();
  });

  test('clicking "Ask the model" dispatches helius:ask-model event', () => {
    render(<CommandPalette open onClose={() => {}} />, {
      wrapper: makeWrapper(),
    });
    const input = screen.getByTestId('command-palette-input');
    fireEvent.change(input, { target: { value: 'hello world' } });
    const handler = vi.fn();
    window.addEventListener('helius:ask-model', handler);
    // The palette fires the event on a setTimeout(100) for the route
    // transition to settle. Advance timers and re-check.
    vi.useFakeTimers();
    fireEvent.click(screen.getByTestId('command-palette-item-ask-model'));
    vi.advanceTimersByTime(150);
    expect(handler).toHaveBeenCalled();
    window.removeEventListener('helius:ask-model', handler);
    vi.useRealTimers();
  });

  test('Enter on highlighted item triggers its action', () => {
    const onNewChat = vi.fn();
    render(<CommandPalette open onClose={() => {}} onNewChat={onNewChat} />, {
      wrapper: makeWrapper(),
    });
    const newChatItem = screen.getByTestId('command-palette-item-new-chat');
    expect(newChatItem.getAttribute('data-idx')).toBe('0');
    fireEvent.keyDown(document, { key: 'Enter' });
    expect(onNewChat).toHaveBeenCalledTimes(1);
  });

  test('ArrowDown / ArrowUp moves the active index', () => {
    render(<CommandPalette open onClose={() => {}} />, {
      wrapper: makeWrapper(),
    });
    const newChatItem = screen.getByTestId('command-palette-item-new-chat');
    const goChatItem = screen.getByTestId('command-palette-item-go-chat');
    expect(newChatItem.getAttribute('data-idx')).toBe('0');
    expect(goChatItem.getAttribute('data-idx')).toBe('1');

    fireEvent.keyDown(document, { key: 'ArrowDown' });
    expect(goChatItem.className).toContain('bg-zinc-100');
    fireEvent.keyDown(document, { key: 'ArrowUp' });
    expect(newChatItem.className).toContain('bg-zinc-100');
  });

  test('Escape closes the palette', () => {
    const onClose = vi.fn();
    render(<CommandPalette open onClose={onClose} />, {
      wrapper: makeWrapper(),
    });
    fireEvent.keyDown(document, { key: 'Escape' });
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  test('clicking a session item fires onSelectSession', async () => {
    useSessionsMock.mockReturnValue({
      data: [
        {
          id: 's1',
          title: 'My chat',
          provider_id: 'llamacpp-local',
          model_id: 'm1',
          system_prompt: null,
          pinned: 0,
          archived: 0,
          created_at: 0,
          updated_at: 0,
        },
      ],
      isLoading: false,
      isError: false,
      // eslint-disable-next-line @typescript-eslint/no-explicit-any
    } as any);

    const onSelectSession = vi.fn();
    const onClose = vi.fn();
    render(<CommandPalette open onClose={onClose} onSelectSession={onSelectSession} />, {
      wrapper: makeWrapper(),
    });

    const item = await screen.findByTestId('command-palette-item-session-s1');
    fireEvent.click(item);
    expect(onSelectSession).toHaveBeenCalledWith('s1');
    expect(onClose).toHaveBeenCalled();
  });

  test('mouse enter updates active index', () => {
    render(<CommandPalette open onClose={() => {}} />, {
      wrapper: makeWrapper(),
    });
    const goChat = screen.getByTestId('command-palette-item-go-chat');
    fireEvent.mouseEnter(goChat);
    expect(goChat.className).toContain('bg-zinc-100');
  });

  test('clicking theme command changes theme and closes', () => {
    const setTheme = vi.fn();
    useSettingsStore.setState({
      theme: 'system',
      effectiveTheme: 'light',
      setTheme,
    });
    const onClose = vi.fn();
    render(<CommandPalette open onClose={onClose} />, {
      wrapper: makeWrapper(),
    });
    fireEvent.click(screen.getByTestId('command-palette-item-theme-dark'));
    expect(setTheme).toHaveBeenCalledWith('dark');
    expect(onClose).toHaveBeenCalled();
  });

  test('navigate to /models on go-models click', () => {
    const onClose = vi.fn();
    render(<CommandPalette open onClose={onClose} />, {
      wrapper: makeWrapper(),
    });
    fireEvent.click(screen.getByTestId('command-palette-item-go-models'));
    expect(navigate).toBeDefined();
    expect(window.location.pathname).toBe('/models');
    expect(onClose).toHaveBeenCalled();
  });

  test('ArrowUp at index 0 stays at 0', () => {
    render(<CommandPalette open onClose={() => {}} />, {
      wrapper: makeWrapper(),
    });
    const newChat = screen.getByTestId('command-palette-item-new-chat');
    fireEvent.keyDown(document, { key: 'ArrowUp' });
    expect(newChat.className).toContain('bg-zinc-100');
  });

  test('ArrowDown clamps at last item', () => {
    render(<CommandPalette open onClose={() => {}} />, {
      wrapper: makeWrapper(),
    });
    const items = document.querySelectorAll('[data-testid^="command-palette-item-"]');
    for (let i = 0; i < items.length + 5; i++) {
      fireEvent.keyDown(document, { key: 'ArrowDown' });
    }
    const last = items[items.length - 1];
    expect(last?.className ?? '').toContain('bg-zinc-100');
  });

  test('reset active index when query changes', async () => {
    render(<CommandPalette open onClose={() => {}} />, {
      wrapper: makeWrapper(),
    });
    fireEvent.keyDown(document, { key: 'ArrowDown' });
    fireEvent.keyDown(document, { key: 'ArrowDown' });
    const input = screen.getByTestId('command-palette-input');
    fireEvent.change(input, { target: { value: 'theme' } });
    await waitFor(() => {
      const items = document.querySelectorAll('[data-testid^="command-palette-item-"]');
      const active = Array.from(items).find((el) => el.className.includes('bg-zinc-100'));
      expect(active?.getAttribute('data-idx')).toBe('0');
    });
  });
});
