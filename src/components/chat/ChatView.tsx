import { useQuery } from '@tanstack/react-query';
import { AlertCircle, Check } from 'lucide-react';
import { useCallback, useEffect, useState } from 'react';

import { ExportButton } from './ExportButton';
import { MessageInput } from './MessageInput';
import { MessageList } from './MessageList';

import { ToolApprovalDialog } from '@/components/tools/ToolApprovalDialog';
import { toast } from '@/components/ui/toast-store';
import { useChat } from '@/features/chat/useChat';
import { useToolApproval } from '@/features/chat/useToolApproval';
import { sessionsApi } from '@/features/sessions/api';
import { useSessionsStore } from '@/features/sessions/store';
import { useHotkey } from '@/hooks/useHotkey';
import { useT } from '@/i18n';

export function ChatView() {
  const { activeSessionId } = useSessionsStore();
  const { state, send, stop, regenerate, copyMessage, isStreaming } = useChat(activeSessionId);
  const [showCopied, setShowCopied] = useState(false);
  const t = useT();

  const { data: session } = useQuery({
    queryKey: ['session', activeSessionId],
    queryFn: () => (activeSessionId ? sessionsApi.get(activeSessionId) : Promise.resolve(null)),
    enabled: !!activeSessionId,
  });

  const { pending: pendingApproval, decide: decideApproval } = useToolApproval();

  const handleCopy = useCallback(
    async (text: string) => {
      await copyMessage(text);
      setShowCopied(true);
      setTimeout(() => setShowCopied(false), 1500);
    },
    [copyMessage],
  );

  const showCopiedFlash = useCallback(() => {
    setShowCopied(true);
    setTimeout(() => setShowCopied(false), 1500);
  }, []);

  useHotkey({
    key: 'T',
    meta: true,
    shift: true,
    description: 'Regenerate last response',
    handler: () => {
      void regenerate();
    },
  });

  useHotkey({
    key: 'S',
    meta: true,
    shift: true,
    description: 'Stop streaming',
    handler: () => {
      if (isStreaming) stop();
    },
  });

  useHotkey({
    key: 'C',
    meta: true,
    shift: true,
    description: 'Copy last assistant message',
    handler: async () => {
      const last = state.messages[state.messages.length - 1];
      if (last && last.role === 'assistant') {
        await copyMessage(last.content);
        showCopiedFlash();
      }
    },
  });

  useEffect(() => {
    if (!state.error) return;
    toast.error(t('chat.error'), state.error);
  }, [state.error, t]);

  useEffect(() => {
    const onAsk = (e: Event) => {
      const text = (e as CustomEvent<string>).detail;
      if (text && !isStreaming) {
        void send(text);
      }
    };
    window.addEventListener('helius:ask-model', onAsk);
    return () => window.removeEventListener('helius:ask-model', onAsk);
  }, [send, isStreaming]);

  return (
    <div className="flex flex-col h-full bg-zinc-50 dark:bg-zinc-950">
      <div className="h-10 px-3 flex items-center justify-between border-b border-zinc-200 dark:border-zinc-800 bg-white dark:bg-zinc-900 shrink-0">
        <div className="text-xs text-zinc-500 dark:text-zinc-400 truncate">
          {activeSessionId
            ? session?.title || t('common.unnamedSession', 'Untitled chat')
            : t('chat.empty')}
        </div>
        <div className="flex items-center gap-2">
          {showCopied && (
            <div className="text-xs px-2 py-0.5 rounded-full bg-green-50 dark:bg-green-950/40 text-green-700 dark:text-green-400 border border-green-200 dark:border-green-900 flex items-center gap-1">
              <Check size={12} />
              <span>{t('common.copied', 'Copied')}</span>
            </div>
          )}
          {activeSessionId && session && (
            <ExportButton sessionId={activeSessionId} sessionTitle={session.title} />
          )}
        </div>
      </div>

      {state.error && (
        <div className="px-4 py-2.5 text-sm flex items-start gap-2 bg-red-50 dark:bg-red-950/40 text-red-700 dark:text-red-400 border-b border-red-200 dark:border-red-900 shrink-0">
          <AlertCircle size={16} className="mt-0.5 shrink-0" />
          <span className="font-mono text-xs whitespace-pre-wrap break-all">{state.error}</span>
        </div>
      )}

      <MessageList
        sessionId={activeSessionId}
        messages={state.messages}
        streamingContent={state.streamingContent}
        streamingThinking={state.streamingThinking}
        streamingMetrics={state.streamingMetrics}
        loadingState={state.loadingState}
        isStreaming={isStreaming}
        toolResults={state.toolResults}
        onCopy={handleCopy}
        onRegenerate={regenerate}
      />

      {activeSessionId ? (
        <div className="border-t border-zinc-200 dark:border-zinc-800 bg-white dark:bg-zinc-900 p-3 shrink-0">
          <MessageInput
            onSend={send}
            onStop={stop}
            disabled={!activeSessionId}
            isStreaming={isStreaming}
          />
        </div>
      ) : (
        <div className="border-t border-zinc-200 dark:border-zinc-800 bg-zinc-50 dark:bg-zinc-950 p-8 text-center text-sm text-zinc-500 dark:text-zinc-400 shrink-0">
          {t('chat.emptyAction', 'Select a chat from the sidebar, or click + New chat to start.')}
        </div>
      )}

      <ToolApprovalDialog
        open={pendingApproval !== null}
        toolCall={pendingApproval}
        onClose={() => {
          // The dialog's own buttons call `decide` and then close.
          // This handler covers Escape / backdrop click — treat
          // them as "Deny" so the chat loop never hangs waiting
          // for an answer.
          if (pendingApproval) {
            void decideApproval(pendingApproval.id, 'deny', false);
          }
        }}
      />
    </div>
  );
}
