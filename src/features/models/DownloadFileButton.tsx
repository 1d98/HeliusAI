import { Check, Download, Loader } from 'lucide-react';

import { useDownloadProgressStore } from './download-progress-store';

import { cn } from '@/lib/cn';

interface Props {
  repo: string;
  file: string;
  onClick: () => void;
  isPending: boolean;
}

export function DownloadFileButton({ repo, file, onClick, isPending }: Props) {
  const id = `${repo}/${file}`;
  const entry = useDownloadProgressStore((s) => s.entries.get(id));
  const isActive =
    isPending ||
    entry?.state === 'queued' ||
    entry?.state === 'starting' ||
    entry?.state === 'downloading';
  const isDone = entry?.state === 'completed';
  const isFailed = entry?.state === 'failed';

  return (
    <button
      type="button"
      onClick={onClick}
      className={cn(
        'h-7 px-2.5 rounded-md text-xs font-medium cursor-pointer active:scale-95 transition disabled:cursor-not-allowed disabled:opacity-60 inline-flex items-center gap-1.5 focus:outline-none focus:ring-2 focus:ring-zinc-300 dark:focus:ring-zinc-700',
        isFailed
          ? 'bg-red-600 dark:bg-red-500 text-white hover:bg-red-700 dark:hover:bg-red-600'
          : isDone
            ? 'bg-green-600 dark:bg-green-500 text-white'
            : 'bg-zinc-900 dark:bg-zinc-100 text-zinc-50 dark:text-zinc-900 hover:bg-zinc-800 dark:hover:bg-zinc-200',
      )}
      disabled={isActive || isDone}
      title={isActive ? 'Already downloading' : isDone ? 'Already downloaded' : undefined}
    >
      {isActive ? (
        <>
          <Loader size={12} className="animate-spin" />
          {entry?.state === 'downloading'
            ? `${((entry.bytes_done / (entry.bytes_total ?? 1)) * 100).toFixed(0)}%`
            : 'Starting'}
        </>
      ) : isDone ? (
        <>
          <Check size={12} />
          Done
        </>
      ) : isFailed ? (
        'Failed'
      ) : (
        <>
          <Download size={12} />
          Download
        </>
      )}
    </button>
  );
}
