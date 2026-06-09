import { describe, expect, it } from 'vitest';

import { chatReducer, initialChatState } from './chat-store';

import type { ChatMetrics } from './types';
import type { ChatMessage } from '@/features/sessions/api';

const streamingState = {
  messages: [],
  streamingContent: 'hello',
  streamingThinking: '',
  streamingMetrics: null,
  toolCalls: undefined,
  toolResults: [],
  error: null,
  usage: null,
  finishReason: null,
  status: 'streaming' as const,
  loadingState: 'started' as const,
};

const initial = initialChatState;

const metrics: ChatMetrics = {
  prompt_tokens: 10,
  completion_tokens: 20,
  total_duration_ms: 1000,
  first_token_ms: 100,
  tps: 20,
};

describe('chatReducer', () => {
  describe('THINKING_APPEND', () => {
    it('appends delta to streamingThinking', () => {
      const next = chatReducer(streamingState, { type: 'THINKING_APPEND', delta: 'a' });
      expect(next.streamingThinking).toBe('a');
      const next2 = chatReducer(next, { type: 'THINKING_APPEND', delta: 'bc' });
      expect(next2.streamingThinking).toBe('abc');
    });

    it('ignores THINKING_APPEND when not streaming', () => {
      const idle = { ...streamingState, status: 'idle' as const };
      const next = chatReducer(idle, { type: 'THINKING_APPEND', delta: 'x' });
      expect(next).toBe(idle);
    });

    it('CRIT-1: accepts a payload-shape adapter that maps content -> delta', () => {
      // The Rust side emits `chat://thinking` events with
      // `{ session_id, content }`. The hook's listener adapts that
      // to a THINKING_APPEND action via `delta: e.payload.content`.
      // We simulate the adapter here to lock in the contract: feeding
      // a "content" string must produce the same reducer output as
      // feeding the equivalent "delta" string.
      const adapted = (content: string) =>
        chatReducer(streamingState, { type: 'THINKING_APPEND', delta: content });
      expect(adapted('reasoning').streamingThinking).toBe('reasoning');
      expect(
        adapted('multi-byte ✓').streamingThinking,
      ).toBe('multi-byte ✓');
    });
  });

  describe('METRICS', () => {
    it('sets streamingMetrics', () => {
      const next = chatReducer(streamingState, { type: 'METRICS', metrics });
      expect(next.streamingMetrics).toEqual(metrics);
    });

    it('ignores METRICS when not streaming', () => {
      const idle = { ...streamingState, status: 'idle' as const };
      const next = chatReducer(idle, { type: 'METRICS', metrics });
      expect(next).toBe(idle);
    });
  });

  describe('RESET_STREAMING', () => {
    it('clears thinking and metrics', () => {
      const dirty = {
        ...streamingState,
        streamingThinking: 'reasoning',
        streamingMetrics: metrics,
      };
      const next = chatReducer(dirty, { type: 'RESET_STREAMING' });
      expect(next.streamingThinking).toBe('');
      expect(next.streamingMetrics).toBeNull();
    });
  });

  describe('ERROR', () => {
    it('CRIT-2: preserves the user message when streaming was empty', () => {
      // Regression: when chat_stream fails synchronously (e.g. backend
      // permission reject, model not found) no TOKEN / THINKING_APPEND
      // events arrive → streamingContent === ''. The ERROR reducer
      // must still keep the user message in `state.messages` so the
      // user sees their own input after a failed turn.
      const userMsg = {
        id: 'u1',
        role: 'user' as const,
        content: 'hello',
        created_at: 100,
      };
      const afterSend = chatReducer(initial, { type: 'SEND', message: userMsg });
      expect(afterSend.messages).toHaveLength(1);
      const afterError = chatReducer(afterSend, { type: 'ERROR', message: 'Model not found' });
      expect(afterError.messages.length).toBeGreaterThanOrEqual(1);
      expect(afterError.messages[0]?.id).toBe('u1');
      expect(afterError.messages[0]?.content).toBe('hello');
      expect(afterError.error).toBe('Model not found');
      // Streaming accumulators must be cleared on error.
      expect(afterError.streamingContent).toBe('');
      expect(afterError.streamingThinking).toBe('');
      expect(afterError.status).toBe('idle');
    });

    it('CRIT-2: appends an error bubble with the partial stream when one exists', () => {
      // If TOKEN events did arrive before the error, the partial
      // content is shown as an assistant error bubble — the user
      // message is still preserved before it.
      const userMsg = {
        id: 'u1',
        role: 'user' as const,
        content: 'hello',
        created_at: 100,
      };
      const mid = {
        ...streamingState,
        messages: [userMsg],
        streamingContent: 'half an answer',
        streamingThinking: 'half a thought',
      };
      const afterError = chatReducer(mid, { type: 'ERROR', message: 'connection lost' });
      expect(afterError.messages).toHaveLength(2);
      expect(afterError.messages[0]?.id).toBe('u1');
      expect(afterError.messages[1]?.role).toBe('assistant');
      expect(afterError.messages[1]?.is_error).toBe(true);
      expect(afterError.messages[1]?.content).toBe('half an answer');
      expect(afterError.messages[1]?.thinking).toBe('half a thought');
    });
  });

  describe('SEND', () => {
    it('resets streaming thinking and metrics when starting new message', () => {
      const dirty = {
        ...streamingState,
        streamingThinking: 'old',
        streamingMetrics: metrics,
      };
      const userMsg = {
        id: 'u1',
        role: 'user' as const,
        content: 'hi',
        created_at: 0,
      };
      const next = chatReducer(dirty, { type: 'SEND', message: userMsg });
      expect(next.streamingThinking).toBe('');
      expect(next.streamingMetrics).toBeNull();
      expect(next.messages).toContainEqual(userMsg);
    });
  });

  describe('SET_MESSAGES', () => {
    it('clears stale streaming content, thinking, metrics, and status on session switch', () => {
      // Regression: если юзер переключит сессию во время стрима, старые
      // токены не должны оставаться в streaming-полях для новой сессии.
      const dirty = {
        ...streamingState,
        streamingContent: 'old content',
        streamingThinking: 'old reasoning',
        streamingMetrics: metrics,
        toolCalls: [
          { id: 't1', name: 'fn', args: { x: 1 } },
        ],
        error: 'old error',
      };
      const next = chatReducer(dirty, { type: 'SET_MESSAGES', messages: [] });
      expect(next.streamingContent).toBe('');
      expect(next.streamingThinking).toBe('');
      expect(next.streamingMetrics).toBeNull();
      expect(next.toolCalls).toBeUndefined();
      expect(next.error).toBeNull();
      expect(next.status).toBe('idle');
    });
  });

  describe('DONE', () => {
    it('persists thinking and metrics from the action.message payload', () => {
      const dirty = {
        ...streamingState,
        streamingContent: 'final answer',
        streamingThinking: 'reasoning text',
        streamingMetrics: metrics,
      };
      const persisted: ChatMessage = {
        id: 'a1',
        role: 'assistant',
        content: 'final answer',
        created_at: 100,
        thinking: 'reasoning text',
        metrics,
      };
      const next = chatReducer(dirty, {
        type: 'DONE',
        message: persisted,
        usage: {
          prompt_tokens: 1,
          completion_tokens: 1,
          total_tokens: 2,
        },
        finishReason: 'stop',
      });
      const last = next.messages[next.messages.length - 1];
      expect(last).toBeDefined();
      expect(last?.thinking).toBe('reasoning text');
      expect(last?.metrics).toEqual(metrics);
    });

    it('prefers action.message.thinking/metrics over in-memory streaming values', () => {
      // If the Rust side persisted values that differ from the
      // in-memory accumulators (e.g. stop triggered before final
      // chunk), the persisted values must win.
      const dirty = {
        ...streamingState,
        streamingContent: 'partial',
        streamingThinking: 'partial reasoning',
        streamingMetrics: metrics,
      };
      const persisted: ChatMessage = {
        id: 'a2',
        role: 'assistant',
        content: 'partial',
        created_at: 50,
        thinking: 'final reasoning',
        metrics: {
          prompt_tokens: 99,
          completion_tokens: 99,
          total_duration_ms: 999,
          first_token_ms: null,
          tps: 0,
        },
      };
      const next = chatReducer(dirty, {
        type: 'DONE',
        message: persisted,
        usage: null,
        finishReason: 'stopped',
      });
      const last = next.messages[next.messages.length - 1];
      expect(last?.thinking).toBe('final reasoning');
      expect(last?.metrics?.prompt_tokens).toBe(99);
    });
  });

  describe('LOADING', () => {
    it('LOADING sets loadingState', () => {
      const next = chatReducer(initial, { type: 'LOADING', state: 'starting' });
      expect(next.loadingState).toBe('starting');
      const next2 = chatReducer(next, { type: 'LOADING', state: 'started' });
      expect(next2.loadingState).toBe('started');
      const next3 = chatReducer(next2, { type: 'LOADING', state: 'complete' });
      expect(next3.loadingState).toBe('complete');
    });

    it('DONE resets loadingState to idle', () => {
      const state = { ...initial, loadingState: 'started' as const };
      const next = chatReducer(state, {
        type: 'DONE',
        message: {
          id: 'a',
          role: 'assistant',
          content: 'hi',
          created_at: 0,
        },
        usage: null,
        finishReason: 'stop',
      });
      expect(next.loadingState).toBe('idle');
    });

    it('ERROR resets loadingState to idle', () => {
      const state = { ...initial, loadingState: 'started' as const };
      const next = chatReducer(state, { type: 'ERROR', message: 'boom' });
      expect(next.loadingState).toBe('idle');
    });

    it('STOP resets loadingState to idle', () => {
      const state = { ...initial, loadingState: 'started' as const };
      const next = chatReducer(state, { type: 'STOP' });
      expect(next.loadingState).toBe('idle');
    });

    it('SEND sets loadingState to starting', () => {
      const next = chatReducer(initial, {
        type: 'SEND',
        message: {
          id: 'u1',
          role: 'user',
          content: 'hi',
          created_at: 0,
        },
      });
      expect(next.loadingState).toBe('starting');
    });
  });

  describe('TOOL_CALL', () => {
    it('appends a call to toolCalls', () => {
      const next = chatReducer(streamingState, {
        type: 'TOOL_CALL',
        id: 't1',
        name: 'read_file',
        args: { path: '/x' },
      });
      expect(next.toolCalls).toEqual([
        { id: 't1', name: 'read_file', args: { path: '/x' } },
      ]);
    });

    it('preserves order across multiple calls', () => {
      const a = chatReducer(streamingState, {
        type: 'TOOL_CALL',
        id: 'a',
        name: 'read_file',
        args: { path: '/a' },
      });
      const b = chatReducer(a, {
        type: 'TOOL_CALL',
        id: 'b',
        name: 'list_directory',
        args: { path: '/b' },
      });
      expect(b.toolCalls?.map((c: { id: string }) => c.id)).toEqual(['a', 'b']);
    });

    it('ignores TOOL_CALL when not streaming', () => {
      const idle = { ...streamingState, status: 'idle' as const };
      const next = chatReducer(idle, {
        type: 'TOOL_CALL',
        id: 't1',
        name: 'read_file',
        args: {},
      });
      expect(next).toBe(idle);
    });
  });

  describe('TOOL_RESULT', () => {
    it('appends a result entry to toolResults', () => {
      const next = chatReducer(streamingState, {
        type: 'TOOL_RESULT',
        toolCallId: 't1',
        name: 'read_file',
        content: { text: 'hello' },
        isError: false,
      });
      expect(next.toolResults).toEqual([
        {
          id: 't1',
          name: 'read_file',
          content: { text: 'hello' },
          isError: false,
        },
      ]);
    });

    it('preserves is_error flag from the back-end', () => {
      const next = chatReducer(streamingState, {
        type: 'TOOL_RESULT',
        toolCallId: 't1',
        name: 'shell',
        content: { error: 'denied' },
        isError: true,
      });
      expect(next.toolResults[0]?.isError).toBe(true);
    });

    it('replaces any prior result with the same id (idempotent)', () => {
      const a = chatReducer(streamingState, {
        type: 'TOOL_RESULT',
        toolCallId: 't1',
        name: 'read_file',
        content: { text: 'old' },
        isError: false,
      });
      const b = chatReducer(a, {
        type: 'TOOL_RESULT',
        toolCallId: 't1',
        name: 'read_file',
        content: { text: 'new' },
        isError: false,
      });
      expect(b.toolResults).toHaveLength(1);
      expect(b.toolResults[0]?.content).toEqual({ text: 'new' });
    });

    it('DONE clears toolResults', () => {
      const dirty = {
        ...streamingState,
        toolResults: [
          { id: 't1', name: 'read_file', content: {}, isError: false },
        ],
      };
      const next = chatReducer(dirty, {
        type: 'DONE',
        message: {
          id: 'a1',
          role: 'assistant',
          content: 'done',
          created_at: 0,
        },
        usage: null,
        finishReason: 'stop',
      });
      expect(next.toolResults).toEqual([]);
    });

    it('SET_MESSAGES clears toolResults on session switch', () => {
      const dirty = {
        ...streamingState,
        toolResults: [
          { id: 't1', name: 'read_file', content: {}, isError: false },
        ],
      };
      const next = chatReducer(dirty, { type: 'SET_MESSAGES', messages: [] });
      expect(next.toolResults).toEqual([]);
    });
  });
});
