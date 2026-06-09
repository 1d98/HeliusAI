import { Check, Copy, RefreshCw } from 'lucide-react';
import { memo, useState } from 'react';
import ReactMarkdown from 'react-markdown';
import { Prism as SyntaxHighlighter } from 'react-syntax-highlighter';
import { vscDarkPlus } from 'react-syntax-highlighter/dist/esm/styles/prism';
import remarkGfm from 'remark-gfm';


import { MetricsFooter } from './MetricsFooter';
import { ThinkingBlock } from './ThinkingBlock';

import type { ChatMessage } from '@/features/sessions/api';

import { useT } from '@/i18n';
import { cn } from '@/lib/cn';

interface Props {
  message: ChatMessage;
  isStreaming?: boolean;
  isLast?: boolean;
  /**
   * Estimated prompt char count (sum of prior messages + system
   * prompt budget). Used by `MetricsFooter` as a fallback when
   * the provider did not report `prompt_tokens`.
   */
  promptChars?: number;
  onCopy?: (text: string) => void;
  onRegenerate?: () => void;
}

function CopyButton({ text, onCopy }: { text: string; onCopy?: (text: string) => void }) {
  const t = useT();
  const [copied, setCopied] = useState(false);
  return (
    <button
      type="button"
      onClick={() => {
        onCopy?.(text);
        setCopied(true);
        window.setTimeout(() => setCopied(false), 1200);
      }}
      className="text-zinc-500 dark:text-zinc-400 hover:text-zinc-900 dark:hover:text-zinc-100 hover:bg-zinc-100 dark:hover:bg-zinc-800 cursor-pointer transition inline-flex items-center gap-1 px-1.5 py-0.5 rounded text-xs focus:outline-none"
      aria-label={t('common.copy', 'Copy')}
    >
      {copied ? <Check size={11} /> : <Copy size={11} />}
      <span>{copied ? t('common.copied', 'Copied') : t('common.copy', 'Copy')}</span>
    </button>
  );
}

export const MessageItem = memo(function MessageItem({
  message,
  isStreaming,
  isLast,
  promptChars,
  onCopy,
  onRegenerate,
}: Props) {
  const t = useT();
  // Defense in depth: tool messages hold raw JSON payloads and are
  // never user-facing. MessageList already filters them out, but if
  // a future caller forgets, we still refuse to render the bubble
  // so the chat log can't leak tool internals.
  if (message.role === 'tool') return null;

  const isUser = message.role === 'user';
  const showActions =
    message.role === 'assistant' && !isStreaming && !!message.content;

  return (
    <div
      className={cn('flex mb-3 group', isUser ? 'justify-end' : 'justify-start')}
      data-message-id={message.id}
    >
      <div
        className={cn(
          'max-w-[80%] rounded-lg px-3.5 py-2 text-sm break-words',
          isUser
            ? 'bg-zinc-900 dark:bg-zinc-100 text-zinc-50 dark:text-zinc-900'
            : 'bg-white dark:bg-zinc-900 border border-zinc-200 dark:border-zinc-800 text-zinc-900 dark:text-zinc-100',
        )}
      >
        {!isUser && (message.thinking || isStreaming) && (
          <ThinkingBlock content={message.thinking ?? ''} isStreaming={!!isStreaming} />
        )}
        {isUser ? (
          <div className="whitespace-pre-wrap">{message.content}</div>
        ) : (
          <div className="md text-sm max-w-none">
            <ReactMarkdown
              remarkPlugins={[remarkGfm]}
              components={{
                code({ className, children, ...rest }) {
                  const match = /language-(\w+)/.exec(className || '');
                  const codeText = String(children).replace(/\n$/, '');
                  if (match) {
                    return (
                      <div className="relative">
                        <div className="absolute top-1 right-1 z-10">
                          <CopyButton text={codeText} onCopy={onCopy} />
                        </div>
                        <SyntaxHighlighter
                          style={vscDarkPlus}
                          language={match[1]}
                          PreTag="div"
                          customStyle={{ borderRadius: '0.375rem', fontSize: '0.85em' }}
                        >
                          {codeText}
                        </SyntaxHighlighter>
                      </div>
                    );
                  }
                  return (
                    <code className={className} {...rest}>
                      {children}
                    </code>
                  );
                },
              }}
            >
              {message.content}
            </ReactMarkdown>
            {isStreaming && <span className="streaming-cursor" aria-hidden="true" />}
          </div>
        )}
        {showActions && (
          <div
            className={cn(
              'flex gap-1 mt-1.5 transition',
              isUser
                ? 'opacity-0 group-hover:opacity-100'
                : 'opacity-0 group-hover:opacity-100',
            )}
          >
            <button
              type="button"
              onClick={() => onCopy?.(message.content)}
              className="text-zinc-500 dark:text-zinc-400 hover:text-zinc-900 dark:hover:text-zinc-100 hover:bg-zinc-100 dark:hover:bg-zinc-800 cursor-pointer transition inline-flex items-center gap-1 px-1.5 py-0.5 rounded text-xs focus:outline-none"
              title={t('chat.copyMessage', 'Copy message')}
              aria-label={t('chat.copyMessage', 'Copy message')}
            >
              <Copy size={11} />
              <span>{t('common.copy', 'Copy')}</span>
            </button>
            {isLast && onRegenerate && (
              <button
                type="button"
                onClick={onRegenerate}
                className="text-zinc-500 dark:text-zinc-400 hover:text-zinc-900 dark:hover:text-zinc-100 hover:bg-zinc-100 dark:hover:bg-zinc-800 cursor-pointer transition inline-flex items-center gap-1 px-1.5 py-0.5 rounded text-xs focus:outline-none"
                title={t('chat.regenerateResponse', 'Regenerate response')}
                aria-label={t('chat.regenerateResponse', 'Regenerate response')}
              >
                <RefreshCw size={11} />
                <span>{t('chat.regenerate', 'Regenerate')}</span>
              </button>
            )}
          </div>
        )}
        {!isUser && !isStreaming && message.metrics && (
          <MetricsFooter metrics={message.metrics} promptChars={promptChars} />
        )}
      </div>
    </div>
  );
});
