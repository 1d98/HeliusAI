import { Check, Download, Loader, Pause, Play, X, AlertCircle } from 'lucide-react';
import { useEffect } from 'react';

import { useDownloadProgressStore } from '@/features/models/download-progress-store';
import { useCancelDownload, usePauseDownload, useResumeDownload } from '@/features/models/queries';

function formatBytes(bytes: number): string {
  if (bytes <= 0) return '0 B';
  const units = ['B', 'KB', 'MB', 'GB', 'TB'];
  const i = Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), units.length - 1);
  return `${(bytes / 1024 ** i).toFixed(i === 0 ? 0 : 1)} ${units[i]}`;
}

function formatSpeed(bps: number): string {
  if (bps <= 0) return '0 B/s';
  const units = ['B/s', 'KB/s', 'MB/s', 'GB/s'];
  const i = Math.min(Math.floor(Math.log(bps) / Math.log(1024)), units.length - 1);
  return `${(bps / 1024 ** i).toFixed(i === 0 ? 0 : 1)} ${units[i]}`;
}

function formatEta(seconds: number | null): string {
  if (seconds == null || !isFinite(seconds) || seconds < 0) return '';
  if (seconds < 60) return `${Math.round(seconds)}s`;
  if (seconds < 3600) return `${Math.floor(seconds / 60)}m ${Math.round(seconds % 60)}s`;
  return `${Math.floor(seconds / 3600)}h ${Math.floor((seconds % 3600) / 60)}m`;
}

const ACTIVE_STATES = new Set(['downloading', 'paused', 'queued']);

export function DownloadProgress() {
  const init = useDownloadProgressStore((s) => s.init);
  const entries = useDownloadProgressStore((s) => s.entries);

  useEffect(() => {
    init();
  }, [init]);

  const pause = usePauseDownload();
  const resume = useResumeDownload();
  const cancel = useCancelDownload();

  if (entries.size === 0) {
    if (
      typeof window !== 'undefined' &&
      (window as unknown as { __heliusDebug?: boolean }).__heliusDebug
    ) {
      return (
        <div className="fixed bottom-4 right-4 w-72 p-3 rounded-md border border-zinc-200 dark:border-zinc-800 bg-white dark:bg-zinc-900 shadow-lg z-50 text-xs text-zinc-500 dark:text-zinc-400">
          Downloads · 0
        </div>
      );
    }
    return null;
  }

  return (
    <div
      className="fixed bottom-4 right-4 w-96 max-w-[calc(100vw-2rem)] rounded-lg border border-zinc-200 dark:border-zinc-800 bg-white dark:bg-zinc-900 shadow-2xl z-50"
      role="region"
      aria-label="Active downloads"
    >
      <div className="px-4 py-2.5 border-b border-zinc-200 dark:border-zinc-800 flex items-center justify-between">
        <h3 className="text-sm font-medium flex items-center gap-1.5 text-zinc-900 dark:text-zinc-100">
          <Download size={14} />
          Downloads · {entries.size}
        </h3>
      </div>
      <div className="p-2 space-y-1 max-h-80 overflow-auto">
        {Array.from(entries.values()).map((s) => {
          const total = s.bytes_total ?? 0;
          const pct = total > 0 ? (s.bytes_done / total) * 100 : 0;
          const isIndeterminate = total === 0;
          const eta =
            s.state === 'downloading' && s.speed_bps > 0 && total > 0
              ? (total - s.bytes_done) / s.speed_bps
              : null;
          const stateLabel =
            s.state === 'downloading'
              ? `${formatSpeed(s.speed_bps)}`
              : s.state === 'paused'
                ? 'paused'
                : s.state === 'queued'
                  ? 'queued'
                  : s.state === 'starting'
                    ? 'starting'
                    : s.state === 'completed'
                      ? 'done'
                      : s.state === 'failed'
                        ? 'failed'
                        : s.state === 'cancelled'
                          ? 'cancelled'
                          : s.state;
          const displayName = s.file ?? s.id.split('/').pop() ?? s.id;
          return (
            <div
              key={s.id}
              className="p-2.5 rounded-md hover:bg-zinc-50 dark:hover:bg-zinc-800/50 transition"
            >
              <div className="flex items-center justify-between gap-2">
                <span
                  className="text-sm font-medium truncate flex-1 text-zinc-900 dark:text-zinc-100"
                  title={s.id}
                >
                  {displayName}
                </span>
                <span className="text-xs text-zinc-500 dark:text-zinc-400 shrink-0 flex items-center gap-1">
                  {s.state === 'downloading' || s.state === 'starting' ? (
                    <Loader size={12} className="animate-spin" />
                  ) : s.state === 'completed' ? (
                    <Check size={12} className="text-green-600 dark:text-green-400" />
                  ) : s.state === 'failed' ? (
                    <AlertCircle size={12} className="text-red-600 dark:text-red-400" />
                  ) : null}
                  <span>{stateLabel}</span>
                </span>
              </div>
              <div className="text-xs text-zinc-500 dark:text-zinc-400 mt-0.5">
                {formatBytes(s.bytes_done)}
                {total > 0 && ` / ${formatBytes(total)}`}
                {!isIndeterminate && ` · ${pct.toFixed(1)}%`}
                {eta != null && ` · ~${formatEta(eta)} left`}
              </div>
              <div className="h-1 mt-1.5 rounded-full bg-zinc-100 dark:bg-zinc-800 overflow-hidden">
                <div
                  className="h-full transition-all duration-300"
                  style={{
                    width: isIndeterminate ? '100%' : `${Math.min(100, pct)}%`,
                    background:
                      s.state === 'failed'
                        ? 'var(--color-destructive)'
                        : s.state === 'completed'
                          ? 'var(--color-success)'
                          : s.state === 'cancelled'
                            ? 'var(--color-helius-muted)'
                            : 'var(--color-primary)',
                    opacity: isIndeterminate ? 0.5 : 1,
                  }}
                />
              </div>
              <div className="flex gap-2 mt-1.5">
                {s.state === 'downloading' && (
                  <button
                    onClick={() => pause.mutate(s.id)}
                    className="text-xs text-zinc-500 dark:text-zinc-400 hover:text-zinc-900 dark:hover:text-zinc-100 cursor-pointer inline-flex items-center gap-1 focus:outline-none disabled:opacity-50 disabled:cursor-not-allowed"
                    disabled={pause.isPending}
                  >
                    <Pause size={11} /> pause
                  </button>
                )}
                {s.state === 'paused' && (
                  <button
                    onClick={() => resume.mutate(s.id)}
                    className="text-xs text-zinc-500 dark:text-zinc-400 hover:text-zinc-900 dark:hover:text-zinc-100 cursor-pointer inline-flex items-center gap-1 focus:outline-none disabled:opacity-50 disabled:cursor-not-allowed"
                    disabled={resume.isPending}
                  >
                    <Play size={11} /> resume
                  </button>
                )}
                {ACTIVE_STATES.has(s.state) && (
                  <button
                    onClick={() => cancel.mutate(s.id)}
                    className="text-xs text-red-600 dark:text-red-400 hover:underline cursor-pointer inline-flex items-center gap-1 focus:outline-none disabled:opacity-50 disabled:cursor-not-allowed"
                    disabled={cancel.isPending}
                  >
                    <X size={11} /> cancel
                  </button>
                )}
              </div>
              {s.error && (
                <div className="text-xs mt-1 flex items-center gap-1 text-red-600 dark:text-red-400">
                  <AlertCircle size={11} />
                  <span>{s.error}</span>
                </div>
              )}
            </div>
          );
        })}
      </div>
    </div>
  );
}
