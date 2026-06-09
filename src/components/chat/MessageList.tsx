import { Brain, Loader2 } from 'lucide-react';
import { Fragment, useEffect, useRef } from 'react';

import { MessageItem } from './MessageItem';
import { ToolSummary } from './ToolSummary';

import type { ChatState, ToolResultItem } from '@/features/chat/chat-store';
import type { ChatMetrics } from '@/features/chat/types';
import type { ChatMessage } from '@/features/sessions/api';

import { useT } from '@/i18n';

interface Props {
  sessionId: string | null;
  messages: ChatMessage[];
  streamingContent: string;
  streamingThinking?: string;
  streamingMetrics?: ChatMetrics | null;
  /**
   * Granular loading state from the chat reducer. When `undefined`
   * (legacy callers), the indicator stays hidden.
   */
  loadingState?: ChatState['loadingState'];
  /**
   * True while a stream is in flight. When set, MessageList always
   * renders the streaming bubble (with its ThinkingBlock) — even
   * if no content / thinking has arrived yet — so the user sees an
   * immediate response to the request.
   */
  isStreaming?: boolean;
  /**
   * Tool results accumulated during the *current* stream. Used to
   * render a compact summary chip under the streaming bubble.
   */
  toolResults?: ToolResultItem[];
  onCopy?: (text: string) => void;
  onRegenerate?: () => void;
}

export function MessageList({
  sessionId,
  messages,
  streamingContent,
  streamingThinking,
  streamingMetrics,
  loadingState,
  isStreaming,
  toolResults,
  onCopy,
  onRegenerate,
}: Props) {
  const t = useT();
  const containerRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const el = containerRef.current;
    if (el) {
      el.scrollTop = el.scrollHeight;
    }
  }, [messages.length, streamingContent, streamingThinking, loadingState, toolResults?.length]);

  if (!sessionId) return null;

  // Tool messages are persisted for context but should never be
  // rendered as user-visible chat bubbles. The raw JSON in their
  // `content` would otherwise leak into the chat (especially after
  // a reload via `list_messages`).
  const visibleMessages = messages.filter((m) => m.role !== 'tool');

  // Build a map: assistant_message_id -> ordered list of tool names
  // it called. We reconstruct this from consecutive tool messages in
  // the *original* list, since tool messages aren't directly linked
  // back to the assistant via `tool_call_id` (which points at the
  // tool_call record, not the message).
  const toolSummaryByAssistantId = new Map<string, string[]>();
  for (let i = 0; i < messages.length; i += 1) {
    const m = messages[i];
    if (!m || m.role !== 'tool') continue;
    for (let j = i - 1; j >= 0; j -= 1) {
      const prev = messages[j];
      if (prev?.role === 'assistant') {
        const list = toolSummaryByAssistantId.get(prev.id) ?? [];
        if (m.name) list.push(m.name);
        toolSummaryByAssistantId.set(prev.id, list);
        break;
      }
      if (prev?.role === 'user' || prev?.role === 'system') break;
    }
  }

  // For each assistant message, estimate the prompt size in chars
  // (sum of all prior content + a reasonable system-prompt
  // allowance). Used as a fallback when the provider didn't report
  // `prompt_tokens` — typical Ollama builds.
  const SYSTEM_PROMPT_BUDGET = 1024;
  const promptCharsByAssistantId = new Map<string, number>();
  let running = SYSTEM_PROMPT_BUDGET;
  for (let i = 0; i < messages.length; i += 1) {
    const m = messages[i];
    if (!m) continue;
    if (m.role === 'assistant') {
      promptCharsByAssistantId.set(m.id, running);
    }
    running += m.content.length;
  }

  const lastVisibleIndex = visibleMessages.length - 1;
  const lastVisibleMsg = lastVisibleIndex >= 0 ? visibleMessages[lastVisibleIndex] : undefined;
  const isLastAssistant = lastVisibleMsg?.role === 'assistant';
  const showLoadingHint =
    loadingState !== undefined && loadingState !== 'idle' && loadingState !== 'complete';

  // While a stream is active we always want the streaming bubble
  // visible, even before the first content / thinking chunk
  // arrives. Otherwise the UI looks frozen for several seconds
  // while the model is loading and reasoning.
  const showStreamingBubble =
    !!isStreaming || !!streamingContent || !!streamingThinking;

  const streamingToolNames = (toolResults ?? [])
    .map((r) => r.name)
    .filter((n): n is string => !!n);

  return (
    <div ref={containerRef} className="flex-1 overflow-y-auto p-4 space-y-1">
      {visibleMessages.length === 0 && !showStreamingBubble ? (
        <div className="text-center text-zinc-500 dark:text-zinc-400 mt-12 text-sm">
          {t('chat.welcome', 'Send a message to start a conversation')}
        </div>
      ) : (
        <>
          {visibleMessages.map((m, i) => {
            const toolNames = toolSummaryByAssistantId.get(m.id) ?? [];
            return (
              <Fragment key={m.id}>
                {toolNames.length > 0 && <ToolSummary tools={toolNames} />}
                <MessageItem
                  message={m}
                  isLast={i === lastVisibleIndex}
                  promptChars={promptCharsByAssistantId.get(m.id)}
                  onCopy={onCopy}
                  onRegenerate={
                    isLastAssistant && i === lastVisibleIndex ? onRegenerate : undefined
                  }
                />
              </Fragment>
            );
          })}
          {showLoadingHint && (
            <div
              data-testid="chat-loading-indicator"
              data-loading-state={loadingState}
              className="flex items-center gap-2 text-xs text-zinc-500 dark:text-zinc-400 mt-2 px-3 py-2 rounded-md bg-zinc-100/50 dark:bg-zinc-900/50"
            >
              {loadingState === 'starting' ? (
                <Loader2 size={12} className="animate-spin" />
              ) : (
                <Brain size={12} className="animate-pulse" />
              )}
              <span>
                {loadingState === 'starting'
                  ? t('sidecar.loading', 'Loading model…')
                  : t('common.modelIsThinking', 'Model is thinking…')}
              </span>
            </div>
          )}
          {isStreaming && streamingToolNames.length > 0 && (
            <ToolSummary tools={streamingToolNames} />
          )}
          {showStreamingBubble && (
            <MessageItem
              message={{
                id: 'streaming',
                role: 'assistant',
                content: streamingContent,
                created_at: 0,
                thinking: streamingThinking,
                metrics: streamingMetrics ?? undefined,
              }}
              isStreaming
              promptChars={running}
            />
          )}
        </>
      )}
    </div>
  );
}
