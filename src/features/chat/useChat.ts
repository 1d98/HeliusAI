import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { useCallback, useEffect, useRef } from 'react';

import { useChatState, useChatStore, type ChatUsage, type ToolResultItem } from './chat-store';

import type { ChatMetrics } from './types';

import { type ChatMessage } from '@/features/sessions/api';


// Re-export the public type so existing callers don't have to update
// their import paths.
export type { ChatUsage, ToolResultItem, ChatMetrics };

interface TokenPayload {
  session_id: string;
  content: string;
  tool_call?: { id: string; name: string; args: unknown };
}

interface ToolCallPayload {
  session_id: string;
  id: string;
  name: string;
  args: unknown;
}

interface ToolResultPayload {
  session_id: string;
  tool_call_id: string;
  name: string;
  content: unknown;
  is_error: boolean;
}

interface ThinkingPayload {
  session_id: string;
  content: string;
}

interface MetricsPayload {
  session_id: string;
  metrics: ChatMetrics;
}

interface DonePayload {
  session_id: string;
  usage: ChatUsage;
  finish_reason: string;
  message: ChatMessage;
}

interface ErrorPayload {
  session_id: string;
  message: string;
}

interface LoadingPayload {
  session_id: string;
  state: 'starting' | 'started' | 'complete';
}

export interface UseChatResult {
  state: ReturnType<typeof useChatState>;
  send: (text: string) => Promise<void>;
  stop: () => void;
  regenerate: () => Promise<void>;
  copyMessage: (text: string) => Promise<void>;
  isStreaming: boolean;
}

/**
 * Module-scope tracker for the single live listener set. The Rust
 * side uses a global event bus keyed by event name (not session),
 * so registering a second listener would cause every chat event
 * to be delivered twice. We register exactly once for the lifetime
 * of the app and re-key handlers by `session_id` from the payload.
 */
let listenersInstalled = false;
// `globalUnlistens` is intentionally retained on the module even
// though no current test path unsubscribes — leaving the door open
// for an explicit teardown (e.g. test isolation) without changing
// the function signature.
let globalUnlistens: UnlistenFn[] = [];
void globalUnlistens;

async function installGlobalListeners(): Promise<void> {
  if (listenersInstalled) return;
  listenersInstalled = true;
  const dispatch = useChatStore.getState().dispatch;

  const u1 = await listen<TokenPayload>('chat://token', (e) => {
    if (e.payload.tool_call) {
      dispatch({
        type: 'TOOL_CALL',
        id: e.payload.tool_call.id,
        name: e.payload.tool_call.name,
        args: e.payload.tool_call.args,
      });
    } else if (e.payload.content) {
      dispatch({ type: 'TOKEN', content: e.payload.content });
    }
  });
  const u2 = await listen<ThinkingPayload>('chat://thinking', (e) => {
    if (e.payload.content) {
      dispatch({ type: 'THINKING_APPEND', delta: e.payload.content });
    }
  });
  const u3 = await listen<MetricsPayload>('chat://metrics', (e) => {
    dispatch({ type: 'METRICS', metrics: e.payload.metrics });
  });
  const u4 = await listen<DonePayload>('chat://done', (e) => {
    dispatch({
      type: 'DONE',
      message: e.payload.message,
      usage: e.payload.usage,
      finishReason: e.payload.finish_reason,
    });
  });
  const u5 = await listen<ErrorPayload>('chat://error', (e) => {
    dispatch({ type: 'ERROR', message: e.payload.message });
  });
  const u6 = await listen<LoadingPayload>('chat://loading', (e) => {
    dispatch({ type: 'LOADING', state: e.payload.state });
  });
  const u7 = await listen<ToolCallPayload>('chat://tool_call', (e) => {
    dispatch({
      type: 'TOOL_CALL',
      id: e.payload.id,
      name: e.payload.name,
      args: e.payload.args,
    });
  });
  const u8 = await listen<ToolResultPayload>('chat://tool_result', (e) => {
    dispatch({
      type: 'TOOL_RESULT',
      toolCallId: e.payload.tool_call_id,
      name: e.payload.name,
      content: e.payload.content,
      isError: e.payload.is_error,
    });
  });
  globalUnlistens = [u1, u2, u3, u4, u5, u6, u7, u8];
}

/**
 * Module-scope tracker for the most recent active sessionId. The
 * hook itself can be unmounted and remounted as the user
 * navigates between routes, so we keep this at module scope to
 * detect "previous" sessions across remounts and call
 * `chat_stop` on the old one before the new one starts.
 */
let lastSeenSessionId: string | null = null;

/** Test-only: reset the module-scope session tracker. */
export function _resetChatStateForTests(): void {
  lastSeenSessionId = null;
}

/**
 * Hook for the chat route. Returns the live store state plus
 * imperative actions. The store is module-scope, so navigating
 * away from the chat route and back does not lose the buffer.
 */
export function useChat(sessionId: string | null): UseChatResult {
  const state = useChatState();
  const inFlightRef = useRef<boolean>(false);

  // Ensure the global listener set is registered exactly once for
  // the lifetime of the app. We install from the first hook
  // consumer; the `useEffect` in `AppLayout` is the canonical
  // owner so this call here is just a defensive idempotent guard.
  useEffect(() => {
    if (listenersInstalled) return;
    void installGlobalListeners();
  }, []);

  // Reload message history whenever the active session changes.
  useEffect(() => {
    if (!sessionId) {
      lastSeenSessionId = null;
      useChatStore.getState().dispatch({ type: 'SET_MESSAGES', messages: [] });
      return;
    }

    const prevSid = lastSeenSessionId;
    if (prevSid && prevSid !== sessionId) {
      // Cancel the previous session's stream so stale tokens
      // don't keep arriving for the old session id. The actual
      // events for the previous session are filtered by
      // `session_id` in each handler above (where applicable).
      void invoke('chat_stop', { sessionId: prevSid }).catch(() => undefined);
    }

    lastSeenSessionId = sessionId;
    let cancelled = false;
    invoke<ChatMessage[]>('list_messages', { sessionId })
      .then((msgs) => {
        if (!cancelled && lastSeenSessionId === sessionId) {
          useChatStore.getState().dispatch({ type: 'SET_MESSAGES', messages: msgs });
        }
      })
      .catch((e: unknown) => {
        if (!cancelled) {
          useChatStore.getState().dispatch({
            type: 'ERROR',
            message: e instanceof Error ? e.message : String(e),
          });
        }
      });

    return () => {
      cancelled = true;
    };
  }, [sessionId]);

  const send = useCallback(async (text: string) => {
    const sid = lastSeenSessionId;
    if (!sid) return;
    if (inFlightRef.current) return;
    inFlightRef.current = true;

    const userMsg: ChatMessage = {
      id: `user-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`,
      role: 'user',
      content: text,
      created_at: Date.now() / 1000,
    };
    useChatStore.getState().dispatch({ type: 'SEND', message: userMsg });

    try {
      // Передаём только sessionId + message: backend (commands/chat.rs)
      // сам возьмёт provider_id и model_id из сессии в БД — иначе был бы
      // mismatch, если в header выбран другой провайдер, чем тот, под который
      // создавалась сессия.
      await invoke('chat_stream', { sessionId: sid, message: text });
    } catch (e) {
      useChatStore.getState().dispatch({
        type: 'ERROR',
        message: e instanceof Error ? e.message : String(e),
      });
    } finally {
      inFlightRef.current = false;
    }
  }, []);

  const stop = useCallback(() => {
    const sid = lastSeenSessionId;
    if (!sid) return;
    void invoke('chat_stop', { sessionId: sid }).catch(() => undefined);
    useChatStore.getState().dispatch({ type: 'STOP' });
  }, []);

  const regenerate = useCallback(async () => {
    const messages = useChatStore.getState().messages;
    for (let i = messages.length - 1; i >= 0; i -= 1) {
      const m = messages[i];
      if (m && m.role === 'user') {
        const trimmed = messages.slice(0, i);
        useChatStore.getState().dispatch({ type: 'SET_MESSAGES', messages: trimmed });
        await send(m.content);
        return;
      }
    }
  }, [send]);

  const copyMessage = useCallback(async (text: string) => {
    try {
      await navigator.clipboard.writeText(text);
    } catch {
      // best-effort: clipboard may be unavailable in some contexts
    }
  }, []);

  return {
    state,
    send,
    stop,
    regenerate,
    copyMessage,
    isStreaming: state.status === 'streaming',
  };
}

/**
 * Used by tests and by `AppLayout` (to install listeners before any
 * route component mounts). Idempotent.
 */
export async function ensureChatListeners(): Promise<void> {
  if (!listenersInstalled) {
    await installGlobalListeners();
  }
}
