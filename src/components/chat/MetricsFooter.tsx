import { ArrowUp, Clock, Hash, Zap } from 'lucide-react';

import type { ChatMetrics } from '@/features/chat/types';

import { useT } from '@/i18n';

interface MetricsFooterProps {
  metrics: ChatMetrics;
  /**
   * Optional fallback when the provider did not report `prompt_tokens`
   * (older Ollama builds, edge cases). Roughly `chars / 4` is a
   * reasonable English heuristic. Prefix `~` signals an estimate.
   */
  promptChars?: number;
}

export function MetricsFooter({ metrics, promptChars }: MetricsFooterProps) {
  const { tps, completion_tokens, prompt_tokens, total_duration_ms } = metrics;
  const seconds = total_duration_ms / 1000;
  const t = useT();

  function unit(key: string, fallback: string): string {
    return t(key, fallback);
  }

  // Estimate prompt tokens from character count when the provider
  // didn't return them. The "~" prefix flags this as a rough value.
  const estimatedPrompt =
    prompt_tokens > 0 ? null : Math.max(0, Math.round((promptChars ?? 0) / 4));
  const displayPrompt = prompt_tokens > 0 ? prompt_tokens : (estimatedPrompt ?? 0);
  const promptIsEstimate = prompt_tokens === 0 && estimatedPrompt !== null;

  return (
    <div className="flex items-center gap-3 text-[10px] text-zinc-400 dark:text-zinc-500 mt-1.5 px-1 select-none flex-wrap">
      <span className="inline-flex items-center gap-1">
        <Zap size={10} />
        <span className="font-mono">{tps > 0 ? tps.toFixed(1) : '–'}</span>
        <span>{unit('chat.metricsTpsUnit', 'tok/s')}</span>
      </span>

      <span className="inline-flex items-center gap-1">
        <Clock size={10} />
        <span className="font-mono">{seconds.toFixed(2)}</span>
        <span>{unit('chat.metricsSecondsUnit', 's')}</span>
      </span>

      <span className="inline-flex items-center gap-1">
        <Hash size={10} />
        <span className="font-mono">{completion_tokens}</span>
        <span>{unit('chat.metricsTokensUnit', 'tokens')}</span>
      </span>

      {displayPrompt > 0 && (
        <span
          className="inline-flex items-center gap-1"
          title={
            promptIsEstimate
              ? 'Estimated from message length (provider did not report prompt tokens)'
              : ''
          }
        >
          <ArrowUp size={10} />
          <span className="font-mono">
            {promptIsEstimate ? `~${displayPrompt}` : displayPrompt}
          </span>
          <span>{unit('chat.metricsPromptUnit', 'prompt')}</span>
        </span>
      )}
    </div>
  );
}
