import { AlertTriangle, CheckCircle2, Info, X, XCircle } from 'lucide-react';

import { useToastStore, type ToastVariant } from './toast-store';

import type { ReactNode } from 'react';

import { cn } from '@/lib/cn';

const VARIANT_STYLES: Record<ToastVariant, { icon: ReactNode; className: string }> = {
  success: {
    icon: <CheckCircle2 size={16} className="text-green-500" />,
    className: 'border-green-200 dark:border-green-900 bg-green-50 dark:bg-green-950/30',
  },
  error: {
    icon: <XCircle size={16} className="text-red-500" />,
    className: 'border-red-200 dark:border-red-900 bg-red-50 dark:bg-red-950/30',
  },
  warning: {
    icon: <AlertTriangle size={16} className="text-amber-500" />,
    className: 'border-amber-200 dark:border-amber-900 bg-amber-50 dark:bg-amber-950/30',
  },
  info: {
    icon: <Info size={16} className="text-blue-500" />,
    className: 'border-blue-200 dark:border-blue-900 bg-blue-50 dark:bg-blue-950/30',
  },
};

export function ToastContainer() {
  const toasts = useToastStore((s) => s.toasts);
  const dismiss = useToastStore((s) => s.dismiss);
  if (toasts.length === 0) return null;
  return (
    <div
      className="fixed top-16 left-1/2 -translate-x-1/2 z-[300] flex flex-col gap-2 pointer-events-none"
      data-testid="toast-container"
    >
      {toasts.map((t) => {
        const styles = VARIANT_STYLES[t.variant];
        return (
          <div
            key={t.id}
            role="status"
            aria-live="polite"
            data-testid={`toast-${t.variant}`}
            className={cn(
              'pointer-events-auto flex items-start gap-2 px-3 py-2 rounded-md border shadow-lg min-w-[280px] max-w-[420px] bg-white dark:bg-zinc-900',
              styles.className,
            )}
          >
            <span className="shrink-0 mt-0.5">{styles.icon}</span>
            <div className="flex-1 min-w-0">
              <div className="text-sm font-medium text-zinc-900 dark:text-zinc-100 truncate">
                {t.title}
              </div>
              {t.description && (
                <div className="text-xs text-zinc-600 dark:text-zinc-400 mt-0.5 line-clamp-2">
                  {t.description}
                </div>
              )}
            </div>
            <button
              type="button"
              onClick={() => dismiss(t.id)}
              className="shrink-0 p-0.5 rounded text-zinc-500 dark:text-zinc-400 hover:bg-zinc-200 dark:hover:bg-zinc-800 hover:text-zinc-900 dark:hover:text-zinc-100 transition cursor-pointer focus:outline-none"
              aria-label="Dismiss"
            >
              <X size={12} />
            </button>
          </div>
        );
      })}
    </div>
  );
}
