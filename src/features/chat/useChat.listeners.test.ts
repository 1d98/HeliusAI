import { act, renderHook } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';

import type * as StoreModNS from './chat-store';
import type * as ChatModNS from './useChat';

const listenMock = vi.fn();
const invokeMock = vi.fn();

vi.mock('@tauri-apps/api/core', () => ({
  invoke: (...args: unknown[]) => invokeMock(...args),
}));

vi.mock('@tauri-apps/api/event', () => ({
  listen: (...args: unknown[]) => listenMock(...args),
}));

type Handler = (e: { payload: unknown }) => void;

const CHAT_EVENTS = [
  'chat://token',
  'chat://thinking',
  'chat://metrics',
  'chat://done',
  'chat://error',
  'chat://loading',
  'chat://tool_call',
  'chat://tool_result',
] as const;

// The hook and store are re-imported after `vi.resetModules()` in
// `beforeEach` so we get a fresh module instance per test. We
// type them with concrete names but assign via `any` only in
// the beforeEach helper — the `any` is contained so we don't
// leak it into the test bodies.
type UseChatFn = typeof ChatModNS.useChat;
type EnsureFn = typeof ChatModNS.ensureChatListeners;
type StoreState = ReturnType<typeof StoreModNS.useChatStore.getState>;

let useChat: UseChatFn;
let ensureChatListeners: EnsureFn;
let useChatStore: {
  getState: () => StoreState;
  setState: (s: Partial<StoreState>) => void;
};
let unlistenCalls: string[];

beforeEach(async () => {
  unlistenCalls = [];
  // Re-import the module so the `listenersInstalled` module
  // variable resets to false. Otherwise the second test would
  // see "already installed" and skip the listen() calls.
  vi.resetModules();
  listenMock.mockReset();
  invokeMock.mockReset();
  listenMock.mockImplementation(async (event: string, _h: Handler) => {
    return () => unlistenCalls.push(event);
  });
  invokeMock.mockImplementation(async (cmd: string) => {
    if (cmd === 'list_messages') return [];
    return undefined;
  });
  // Re-import AFTER resetModules so we get the same module
  // instance the SUT will use.
  const chatMod = await import('./useChat');
  useChat = chatMod.useChat;
  ensureChatListeners = chatMod.ensureChatListeners;
  chatMod._resetChatStateForTests();
  const storeMod = await import('./chat-store');
  useChatStore = storeMod.useChatStore;
  // Reset the store between tests so its state doesn't leak.
  useChatStore.setState({
    ...storeMod.initialChatState,
    dispatch: useChatStore.getState().dispatch,
  });
});

afterEach(() => {
  vi.useRealTimers();
});

describe('useChat listener setup (module-scope)', () => {
  test('listeners are installed exactly once for the app lifetime', async () => {
    const handlers: Record<string, Handler> = {};
    listenMock.mockImplementation(async (event: string, h: Handler) => {
      handlers[event] = h;
      return () => unlistenCalls.push(event);
    });

    // First install happens via ensureChatListeners (called by
    // AppLayout in the real app). Mimic that here.
    await act(async () => {
      await ensureChatListeners();
    });
    expect(listenMock).toHaveBeenCalledTimes(CHAT_EVENTS.length);

    // Subsequent hook mounts do NOT register additional listeners.
    const { unmount } = renderHook(() => useChat('s1'));
    await act(async () => {
      await Promise.resolve();
    });
    expect(listenMock).toHaveBeenCalledTimes(CHAT_EVENTS.length);

    // Unmounting the hook does NOT unlisten (listeners outlive
    // the route component).
    unmount();
    expect(unlistenCalls).toEqual([]);

    // All events must have been registered.
    for (const ev of CHAT_EVENTS) {
      expect(listenMock.mock.calls.map((c) => c[0])).toContain(ev);
    }
  });

  test('events dispatched after the route unmount still update the store', async () => {
    // This is the bug fix: in the old per-component model, the
    // listeners were torn down on unmount and tokens arriving
    // while the user was on /models or /settings were lost.
    // With module-scope listeners + a module-scope store, the
    // buffer survives every React unmount.
    const handlers: Record<string, Handler> = {};
    listenMock.mockImplementation(async (event: string, h: Handler) => {
      handlers[event] = h;
      return () => undefined;
    });

    const { result, unmount } = renderHook(() => useChat('s1'));

    await act(async () => {
      await Promise.resolve();
    });

    // Start a "stream" — SEND puts the chat into streaming state.
    act(() => {
      result.current.send('hello');
    });
    await act(async () => {
      await Promise.resolve();
    });
    expect(useChatStore.getState().status).toBe('streaming');
    expect(useChatStore.getState().messages).toHaveLength(1);

    // Unmount the hook (simulate navigating to /models).
    unmount();

    // Tokens arrive AFTER unmount — they must still reach the
    // store. In the old model, the cancelled flag would have
    // dropped them.
    act(() => {
      handlers['chat://token']!({
        payload: { session_id: 's1', content: 'world' },
      });
    });

    expect(useChatStore.getState().streamingContent).toBe('world');
  });

  test('events for other sessions are still routed to the store (no per-component filter)', async () => {
    // We don't filter at the handler level any more — the store
    // is the single source of truth, and the active session is
    // the responsibility of the consumer. This test pins the
    // new behavior so we don't regress.
    const handlers: Record<string, Handler> = {};
    listenMock.mockImplementation(async (event: string, h: Handler) => {
      handlers[event] = h;
      return () => undefined;
    });

    const { result } = renderHook(() => useChat('s-active'));

    await act(async () => {
      await Promise.resolve();
    });

    // Start a stream on the active session.
    act(() => {
      result.current.send('hi');
    });
    await act(async () => {
      await Promise.resolve();
    });

    // Token for a different session is still appended to the
    // streamingContent. The store has no notion of "active
    // session" — it just accumulates.
    act(() => {
      handlers['chat://token']!({
        payload: { session_id: 's-other', content: 'noise' },
      });
    });
    expect(useChatStore.getState().streamingContent).toBe('noise');
  });

  test('switching sessionId calls chat_stop on the previous one', async () => {
    renderHook(() => useChat('s1'));
    await act(async () => {
      await Promise.resolve();
    });
    invokeMock.mockClear();
    renderHook(() => useChat('s2'));
    await act(async () => {
      await Promise.resolve();
    });
    expect(invokeMock).toHaveBeenCalledWith('chat_stop', { sessionId: 's1' });
  });

  test('CRIT-2 regression: send() preserves the user message when chat_stream throws', async () => {
    invokeMock.mockImplementation(async (cmd: string) => {
      if (cmd === 'list_messages') return [];
      if (cmd === 'chat_stream') throw new Error('Model not found');
      return undefined;
    });

    const { result } = renderHook(() => useChat('s1'));
    await act(async () => {
      await Promise.resolve();
    });

    await act(async () => {
      await result.current.send('hello world');
    });

    expect(result.current.state.messages).toHaveLength(1);
    expect(result.current.state.messages[0]?.role).toBe('user');
    expect(result.current.state.messages[0]?.content).toBe('hello world');
    expect(result.current.state.error).toBe('Model not found');
    expect(result.current.state.streamingContent).toBe('');
    expect(result.current.state.status).toBe('idle');
    expect(result.current.isStreaming).toBe(false);
  });

  test('store state survives a full hook unmount + remount cycle', async () => {
    const { result, unmount } = renderHook(() => useChat('s1'));
    await act(async () => {
      await Promise.resolve();
    });
    act(() => {
      result.current.send('first');
    });
    await act(async () => {
      await Promise.resolve();
    });
    const beforeUnmount = useChatStore.getState();
    expect(beforeUnmount.messages).toHaveLength(1);

    unmount();

    // Re-mount with a different sessionId.
    const { result: result2 } = renderHook(() => useChat('s2'));
    await act(async () => {
      await Promise.resolve();
    });
    // The new hook pulls list_messages ([]) and SET_MESSAGES,
    // so the prior session's user message is gone. The store
    // wasn't "corrupted" — the hook is the right place to do
    // session-scoped loading.
    expect(result2.current.state.messages).toEqual([]);
  });
});
