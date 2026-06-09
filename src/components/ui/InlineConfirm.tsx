import { useEffect, useState, type ComponentType } from 'react';

import { cn } from '@/lib/cn';

interface Props {
  onConfirm: () => void;
  isPending?: boolean;
  confirmLabel?: string;
  cancelLabel?: string;
  triggerLabel: string;
  triggerClassName?: string;
  triggerStyle?: React.CSSProperties;
  triggerIcon?: ComponentType<{ size?: number; className?: string }>;
  variant?: 'default' | 'danger';
}

export function InlineConfirm({
  onConfirm,
  isPending,
  confirmLabel = 'Confirm?',
  cancelLabel = 'Cancel',
  triggerLabel,
  triggerClassName,
  triggerStyle,
  triggerIcon: TriggerIcon,
  variant = 'default',
}: Props) {
  const [confirming, setConfirming] = useState(false);

  useEffect(() => {
    if (!confirming) return;
    const t = window.setTimeout(() => setConfirming(false), 5000);
    return () => window.clearTimeout(t);
  }, [confirming]);

  if (confirming) {
    return (
      <div className="flex flex-col gap-1">
        <button
          type="button"
          onClick={onConfirm}
          disabled={isPending}
          className={cn(
            'h-8 px-3 text-sm rounded-md text-white cursor-pointer transition active:scale-95 disabled:opacity-50 focus:outline-none focus:ring-2 focus:ring-zinc-300 dark:focus:ring-zinc-700 inline-flex items-center justify-center',
            variant === 'danger'
              ? 'bg-red-600 dark:bg-red-500 hover:bg-red-700 dark:hover:bg-red-600'
              : 'bg-zinc-900 dark:bg-zinc-100 text-zinc-50 dark:text-zinc-900 hover:bg-zinc-800 dark:hover:bg-zinc-200',
          )}
        >
          {isPending ? 'Working…' : confirmLabel}
        </button>
        <button
          type="button"
          onClick={() => setConfirming(false)}
          className="h-7 px-2 text-xs rounded-md border border-zinc-200 dark:border-zinc-800 bg-white dark:bg-zinc-900 text-zinc-700 dark:text-zinc-300 cursor-pointer hover:bg-zinc-100 dark:hover:bg-zinc-800 transition focus:outline-none"
        >
          {cancelLabel}
        </button>
      </div>
    );
  }

  return (
    <button
      type="button"
      onClick={() => setConfirming(true)}
      className={cn(
        triggerClassName,
        'h-8 px-3 inline-flex items-center justify-center gap-1.5 rounded-md border text-xs font-medium transition cursor-pointer focus:outline-none focus:ring-2 focus:ring-zinc-300 dark:focus:ring-zinc-700',
        variant === 'danger'
          ? 'border-red-200 dark:border-red-900 bg-white dark:bg-zinc-900 text-red-600 dark:text-red-400 hover:bg-red-50 dark:hover:bg-red-950/40'
          : 'border-zinc-200 dark:border-zinc-800 bg-white dark:bg-zinc-900 text-zinc-700 dark:text-zinc-300 hover:bg-zinc-100 dark:hover:bg-zinc-800',
      )}
      style={triggerStyle}
    >
      {TriggerIcon && <TriggerIcon size={12} className="opacity-80" />}
      <span>{triggerLabel}</span>
    </button>
  );
}
