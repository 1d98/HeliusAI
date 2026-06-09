import { Brain, ChevronDown, ChevronUp, Loader2 } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';

import { useT } from '@/i18n';

interface ThinkingBlockProps {
  content: string;
  isStreaming: boolean;
}

export function ThinkingBlock({ content, isStreaming }: ThinkingBlockProps) {
  const [expanded, setExpanded] = useState(true);
  const [userToggled, setUserToggled] = useState(false);
  const [elapsed, setElapsed] = useState(0);
  const bodyRef = useRef<HTMLDivElement>(null);
  const t = useT();

  // Auto-expand during streaming, auto-collapse when long + done
  if (!userToggled) {
    const desired = isStreaming ? true : content.length <= 500;
    if (desired !== expanded) {
      setExpanded(desired);
    }
  }

  // Tick elapsed time while streaming. We reset the displayed
  // value via a render-time computation guarded by `isStreaming`
  // (rather than calling setElapsed inside the effect body — that
  // would cascade renders and trip `react-hooks/set-state-in-effect`).
  useEffect(() => {
    if (!isStreaming) return;
    const start = Date.now();
    const interval = window.setInterval(() => {
      setElapsed(Date.now() - start);
    }, 100);
    return () => window.clearInterval(interval);
  }, [isStreaming]);

  // When streaming stops, show 0ms/0.0s rather than the last tick.
  const displayElapsed = isStreaming ? elapsed : 0;

  // Auto-scroll
  useEffect(() => {
    if (!expanded || !bodyRef.current) return;
    bodyRef.current.scrollTop = bodyRef.current.scrollHeight;
  }, [content, expanded]);

  // Show nothing only when truly empty AND not streaming. While
  // streaming we render the "Starting…" placeholder so the user
  // sees the block light up the moment the provider accepts the
  // request, even before the first reasoning chunk arrives.
  if (!content && !isStreaming) return null;

  // Rough token estimate: ~4 chars per token
  const tokenEstimate = Math.max(1, Math.floor(content.length / 4));

  const formatElapsed = (ms: number): string => {
    if (ms < 1000) return `${ms}ms`;
    return `${(ms / 1000).toFixed(1)}s`;
  };

  return (
    <div
      data-testid="thinking-block"
      data-streaming={isStreaming ? 'true' : 'false'}
      className="mb-2 border-l-2 border-zinc-200 dark:border-zinc-800 bg-zinc-50/50 dark:bg-zinc-900/50 rounded-r-md overflow-hidden"
    >
      <button
        type="button"
        onClick={() => {
          setUserToggled(true);
          setExpanded((prev) => !prev);
        }}
        className="w-full flex items-center gap-2 px-3 py-1.5 text-xs text-zinc-500 dark:text-zinc-400 hover:text-zinc-700 dark:hover:text-zinc-300 hover:bg-zinc-100/50 dark:hover:bg-zinc-800/50 transition cursor-pointer"
        aria-expanded={expanded}
      >
        {isStreaming ? (
          <Loader2
            size={12}
            className="animate-spin text-zinc-400"
            data-testid="thinking-spinner"
          />
        ) : (
          <Brain size={12} className="text-zinc-400" />
        )}
        <span className="font-medium">{t('common.thinking')}</span>
        {isStreaming && (
          <span
            className="text-zinc-400 dark:text-zinc-500 font-mono"
            data-testid="thinking-elapsed"
          >
            · {formatElapsed(displayElapsed)} · ~{tokenEstimate} tokens
          </span>
        )}
        {!isStreaming && content.length > 0 && (
          <span
            className="text-zinc-400 dark:text-zinc-500 font-mono"
            data-testid="thinking-token-estimate"
          >
            · {tokenEstimate} tokens
          </span>
        )}
        <span className="ml-auto">
          {expanded ? <ChevronUp size={12} /> : <ChevronDown size={12} />}
        </span>
      </button>

      {expanded && (
        <div
          ref={bodyRef}
          className="px-3 py-2 text-xs font-mono text-zinc-600 dark:text-zinc-400 max-h-48 overflow-y-auto whitespace-pre-wrap break-words"
        >
          {content ||
            (isStreaming ? (
              <span className="text-zinc-400 italic" data-testid="thinking-starting">
                Starting…
              </span>
            ) : null)}
          {isStreaming && <span className="streaming-cursor" aria-hidden="true" />}
        </div>
      )}
    </div>
  );
}
