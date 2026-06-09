import { Check, ChevronDown, Download } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';

import { toast } from '@/components/ui/toast-store';
import { sessionsApi } from '@/features/sessions/api';
import { useT } from '@/i18n';
import { cn } from '@/lib/cn';

interface Props {
  sessionId: string;
  sessionTitle: string;
  disabled?: boolean;
}

type Format = 'markdown' | 'json';

export function ExportButton({ sessionId, sessionTitle, disabled }: Props) {
  const t = useT();
  const [open, setOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  const ref = useRef<HTMLDivElement>(null);

  const options: { value: Format; label: string; description: string }[] = [
    {
      value: 'markdown',
      label: t('export.markdown.label', 'Markdown'),
      description: t('export.markdown.description'),
    },
    {
      value: 'json',
      label: t('export.json.label', 'JSON'),
      description: t('export.json.description'),
    },
  ];

  useEffect(() => {
    if (!open) return;
    const onClick = (e: MouseEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node)) {
        setOpen(false);
      }
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setOpen(false);
    };
    document.addEventListener('mousedown', onClick);
    document.addEventListener('keydown', onKey);
    return () => {
      document.removeEventListener('mousedown', onClick);
      document.removeEventListener('keydown', onKey);
    };
  }, [open]);

  const handleSelect = async (format: Format) => {
    setOpen(false);
    if (busy) return;
    setBusy(true);
    try {
      const result = await sessionsApi.export(sessionId, format, sessionTitle);
      if (result) {
        toast.success(
          t('common.exported', 'Exported'),
          `${format.toUpperCase()} → ${result.path} (${result.bytes_written} B)`,
        );
      }
    } catch (e) {
      toast.error(t('common.exportFailed', 'Export failed'), String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div ref={ref} className="relative">
      <button
        type="button"
        onClick={() => !disabled && !busy && setOpen((o) => !o)}
        disabled={disabled || busy}
        aria-label={t('tt.export', 'Export')}
        title={t('tt.export', 'Export')}
        aria-expanded={open}
        aria-haspopup="menu"
        className={cn(
          'inline-flex items-center gap-1.5 px-2.5 h-8 rounded-md border text-sm transition cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed focus:outline-none focus:ring-2 focus:ring-zinc-300 dark:focus:ring-zinc-700',
          'border-zinc-200 dark:border-zinc-800 bg-white dark:bg-zinc-900 text-zinc-900 dark:text-zinc-100 hover:bg-zinc-50 dark:hover:bg-zinc-800',
        )}
      >
        <Download size={14} />
        <span>{t('tt.export', 'Export')}</span>
        <ChevronDown
          size={12}
          className={cn(
            'text-zinc-400 dark:text-zinc-500 transition-transform',
            open && 'rotate-180',
          )}
        />
      </button>
      {open && (
        <div
          role="menu"
          className="absolute right-0 top-full mt-1 w-72 max-w-[calc(100vw-1rem)] rounded-md border border-zinc-200 dark:border-zinc-800 bg-white dark:bg-zinc-900 shadow-xl py-1 z-50"
        >
          {options.map((opt) => (
            <button
              key={opt.value}
              type="button"
              role="menuitem"
              onClick={() => handleSelect(opt.value)}
              className="w-full flex flex-col items-start gap-0.5 px-2.5 py-2 text-left transition cursor-pointer focus:outline-none text-zinc-900 dark:text-zinc-100 hover:bg-zinc-100 dark:hover:bg-zinc-800"
            >
              <span className="flex items-center gap-2 w-full">
                <span className="text-sm font-medium">{opt.label}</span>
                <Check
                  size={12}
                  className="text-transparent ml-auto shrink-0"
                  aria-hidden
                />
              </span>
              <span className="text-xs text-zinc-500 dark:text-zinc-400">
                {opt.description}
              </span>
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
