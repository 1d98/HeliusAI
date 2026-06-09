/**
 * Module-scope zustand store for the active chat session.
 *
 * Why module-scope and not a hook-local `useReducer`?
 *
 * The chat stream is a long-lived async process driven by the Rust
 * backend. When the user navigates away from the chat route (e.g.
 * opens `/models` or `/settings`), the React tree under that route
 * unmounts. If the chat state lived in a per-component `useReducer`,
 * the entire buffer (`streamingContent`, `streamingThinking`,
 * `messages`) would be discarded for the duration of the detour,
 * and the events emitted by the backend while the user was away
 * would be dropped on the floor — the new `useChat` instance only
 * sees the events that arrive *after* it mounts, so the user
 * watches an empty bubble until the stream completes.
 *
 * Keeping the state in a singleton zustand store means the buffer
 * survives every React unmount, and the listener registration is
 * decoupled from the lifetime of any individual component.
 */

import { create } from 'zustand';
import { persist } from 'zustand/middleware';
import { useShallow } from 'zustand/react/shallow';

import type { ChatMetrics } from './types';
import type { ChatMessage } from '@/features/sessions/api';


export interface ChatUsage {
  prompt_tokens: number;
  completion_tokens: number;
  total_tokens: number;
}

export interface ToolResultItem {
  id: string;
  name: string;
  content: unknown;
  isError: boolean;
}

export interface ChatState {
  messages: ChatMessage[];
  streamingContent: string;
  streamingThinking: string;
  streamingMetrics: ChatMetrics | null;
  toolCalls: ChatMessage['tool_calls'];
  toolResults: ToolResultItem[];
  error: string | null;
  usage: ChatUsage | null;
  finishReason: string | null;
  status: 'idle' | 'streaming';
  loadingState: 'idle' | 'starting' | 'started' | 'complete';
}

export const initialChatState: ChatState = {
  messages: [],
  streamingContent: '',
  streamingThinking: '',
  streamingMetrics: null,
  toolCalls: undefined,
  toolResults: [],
  error: null,
  usage: null,
  finishReason: null,
  status: 'idle',
  loadingState: 'idle',
};

export type ChatAction =
  | { type: 'SET_MESSAGES'; messages: ChatMessage[] }
  | { type: 'SEND'; message: ChatMessage }
  | { type: 'TOKEN'; content: string }
  | { type: 'THINKING_APPEND'; delta: string }
  | { type: 'METRICS'; metrics: ChatMetrics }
  | { type: 'TOOL_CALL'; id: string; name: string; args: unknown }
  | { type: 'TOOL_RESULT'; toolCallId: string; name: string; content: unknown; isError: boolean }
  | { type: 'LOADING'; state: ChatState['loadingState'] }
  | { type: 'DONE'; message: ChatMessage; usage: ChatUsage | null; finishReason: string }
  | { type: 'ERROR'; message: string }
  | { type: 'STOP' }
  | { type: 'RESET_STREAMING' }
  | { type: 'RESET' };

const TOOL_CALL_DEDUP_WINDOW = 50;

export function chatReducer(state: ChatState, action: ChatAction): ChatState {
  switch (action.type) {
    case 'SET_MESSAGES':
      return {
        ...state,
        messages: action.messages,
        streamingContent: '',
        streamingThinking: '',
        streamingMetrics: null,
        toolCalls: undefined,
        toolResults: [],
        error: null,
        status: 'idle',
        loadingState: 'idle',
      };
    case 'SEND':
      return {
        ...state,
        messages: [...state.messages, action.message],
        status: 'streaming',
        loadingState: 'starting',
        error: null,
        streamingContent: '',
        streamingThinking: '',
        streamingMetrics: null,
        toolCalls: undefined,
        toolResults: [],
      };
    case 'TOKEN':
      if (state.status !== 'streaming') return state;
      return {
        ...state,
        streamingContent: state.streamingContent + action.content,
        loadingState: 'started',
      };
    case 'THINKING_APPEND':
      if (state.status !== 'streaming') return state;
      return { ...state, streamingThinking: state.streamingThinking + action.delta };
    case 'METRICS':
      if (state.status !== 'streaming') return state;
      return { ...state, streamingMetrics: action.metrics };
    case 'TOOL_CALL': {
      if (state.status !== 'streaming') return state;
      // Deduplicate: model may emit the same tool_call id via both
      // `chat://token { tool_call }` and `chat://tool_call`. Keep
      // the first occurrence.
      const existing = state.toolCalls ?? [];
      if (existing.some((c) => c && c.id === action.id)) return state;
      const incoming = {
        id: action.id,
        name: action.name,
        args: action.args as Record<string, unknown>,
      };
      const merged = [...existing, incoming];
      return { ...state, toolCalls: merged.slice(-TOOL_CALL_DEDUP_WINDOW) };
    }
    case 'TOOL_RESULT': {
      const filtered = state.toolResults.filter((r) => r.id !== action.toolCallId);
      const item: ToolResultItem = {
        id: action.toolCallId,
        name: action.name,
        content: action.content,
        isError: action.isError,
      };
      return { ...state, toolResults: [...filtered, item] };
    }
    case 'LOADING':
      return { ...state, loadingState: action.state };
    case 'DONE': {
      const thinking =
        action.message.thinking ?? (state.streamingThinking || undefined);
      const metrics =
        action.message.metrics ?? (state.streamingMetrics ?? undefined);
      const assistantMsg: ChatMessage = {
        id: action.message.id,
        role: 'assistant',
        content: state.streamingContent,
        created_at: action.message.created_at,
        tool_calls: state.toolCalls,
        thinking,
        metrics,
      };
      return {
        ...state,
        messages: [...state.messages, assistantMsg],
        streamingContent: '',
        streamingThinking: '',
        streamingMetrics: null,
        toolCalls: undefined,
        toolResults: [],
        status: 'idle',
        loadingState: 'idle',
        usage: action.usage,
        finishReason: action.finishReason,
      };
    }
    case 'ERROR': {
      // Preserve any prior messages (including the optimistic user
      // message) so the chat log isn't wiped on a transient error.
      // If we were mid-stream, snapshot the partial content +
      // thinking as a final assistant error bubble so the user can
      // see what came through before the failure.
      let nextMessages = state.messages;
      if (
        state.status === 'streaming' &&
        (state.streamingContent || state.streamingThinking)
      ) {
        const assistantMsg: ChatMessage = {
          id: `assistant-err-${Date.now()}-${Math.random()
            .toString(36)
            .slice(2, 8)}`,
          role: 'assistant',
          content: state.streamingContent,
          created_at: Date.now() / 1000,
          thinking: state.streamingThinking || undefined,
          is_error: true,
        };
        nextMessages = [...state.messages, assistantMsg];
      }
      return {
        ...state,
        messages: nextMessages,
        streamingContent: '',
        streamingThinking: '',
        streamingMetrics: null,
        toolCalls: undefined,
        toolResults: [],
        status: 'idle',
        loadingState: 'idle',
        error: action.message,
      };
    }
    case 'STOP':
      return { ...state, status: 'idle', loadingState: 'idle' };
    case 'RESET_STREAMING':
      return { ...state, streamingThinking: '', streamingMetrics: null };
    case 'RESET':
      return { ...initialChatState };
    default:
      return state;
  }
}

interface ChatStore extends ChatState {
  dispatch: (action: ChatAction) => void;
}

/**
 * The chat store lives at module scope so its state outlives any
 * component. We don't persist it (chat content is already mirrored
 * to disk on the Rust side, and persisting streamed text into
 * localStorage would balloon the browser budget).
 */
export const useChatStore = create<ChatStore>()((set) => ({
  ...initialChatState,
  dispatch: (action) => set((s) => chatReducer(s, action)),
}));

/**
 * Convenience hook for components that only need the current state
 * shape (without the `dispatch` function). Subscribes to the store
 * and re-renders on any change.
 *
 * `useShallow` does a per-field `Object.is` comparison so the new
 * selector object we build on every render doesn't trigger an
 * infinite re-render loop. (Without it, every call produces a
 * fresh object and zustand's default reference equality always
 * reports "changed".)
 */
export function useChatState(): ChatState {
  return useChatStore(
    useShallow((s) => ({
      messages: s.messages,
      streamingContent: s.streamingContent,
      streamingThinking: s.streamingThinking,
      streamingMetrics: s.streamingMetrics,
      toolCalls: s.toolCalls,
      toolResults: s.toolResults,
      error: s.error,
      usage: s.usage,
      finishReason: s.finishReason,
      status: s.status,
      loadingState: s.loadingState,
    })),
  );
}

// Silence the unused-import warning for `persist` — kept here as a
// breadcrumb in case a future caller wants to enable persistence of
// the *non-streaming* slice (e.g. last read message id) for crash
// recovery.
void persist;
