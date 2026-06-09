import { Check, ChevronDown } from 'lucide-react';
import { useEffect, useRef, useState, type ReactNode } from 'react';

import { cn } from '@/lib/cn';

export interface DropdownOption {
  value: string;
  label: ReactNode;
  description?: string;
  disabled?: boolean;
}

interface Props {
  value: string | null;
  options: DropdownOption[];
  onChange: (value: string) => void;
  placeholder?: ReactNode;
  renderSelected?: (opt: DropdownOption | undefined) => ReactNode;
  className?: string;
  align?: 'left' | 'right';
  ariaLabel?: string;
  disabled?: boolean;
}

export function Dropdown({
  value,
  options,
  onChange,
  placeholder = 'Select…',
  renderSelected,
  className,
  align = 'left',
  ariaLabel,
  disabled = false,
}: Props) {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  const selected = options.find((o) => o.value === value);

  useEffect(() => {
    if (!open) return;
    const handler = (e: MouseEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node)) {
        setOpen(false);
      }
    };
    const escHandler = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setOpen(false);
    };
    document.addEventListener('mousedown', handler);
    document.addEventListener('keydown', escHandler);
    return () => {
      document.removeEventListener('mousedown', handler);
      document.removeEventListener('keydown', escHandler);
    };
  }, [open]);

  return (
    <div ref={ref} className={cn('relative', className)}>
      <button
        type="button"
        onClick={() => !disabled && setOpen((o) => !o)}
        disabled={disabled}
        className={cn(
          'w-full flex items-center gap-2 px-2.5 h-8 rounded-md border text-sm transition cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed focus:outline-none focus:ring-2 focus:ring-zinc-300 dark:focus:ring-zinc-700',
          'border-zinc-200 dark:border-zinc-800 bg-white dark:bg-zinc-900 text-zinc-900 dark:text-zinc-100 hover:bg-zinc-50 dark:hover:bg-zinc-800',
        )}
        aria-label={ariaLabel}
        aria-expanded={open}
        aria-haspopup="listbox"
      >
        <span className="flex-1 min-w-0 text-left truncate">
          {selected ? (
            renderSelected ? (
              renderSelected(selected)
            ) : (
              selected.label
            )
          ) : (
            <span className="text-zinc-400 dark:text-zinc-500">{placeholder}</span>
          )}
        </span>
        <ChevronDown
          size={14}
          className={cn(
            'text-zinc-400 dark:text-zinc-500 shrink-0 transition-transform',
            open && 'rotate-180',
          )}
        />
      </button>
      {open && (
        <div
          className={cn(
            'absolute top-full mt-1 min-w-[200px] rounded-md border border-zinc-200 dark:border-zinc-800 bg-white dark:bg-zinc-900 shadow-xl py-1 z-50',
            align === 'right' ? 'right-0' : 'left-0',
          )}
          role="listbox"
        >
          {options.length === 0 && (
            <div className="px-3 py-2 text-sm text-zinc-500 dark:text-zinc-400">No options</div>
          )}
          {options.map((opt) => {
            const isSelected = opt.value === value;
            return (
              <button
                key={opt.value}
                type="button"
                role="option"
                aria-selected={isSelected}
                disabled={opt.disabled}
                onClick={() => {
                  if (opt.disabled) return;
                  onChange(opt.value);
                  setOpen(false);
                }}
                className={cn(
                  'w-full flex items-center gap-2 px-2.5 py-1.5 text-sm text-left transition cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed focus:outline-none',
                  opt.disabled
                    ? 'text-zinc-400 dark:text-zinc-500'
                    : 'text-zinc-900 dark:text-zinc-100 hover:bg-zinc-100 dark:hover:bg-zinc-800',
                )}
              >
                <span className="flex-1 min-w-0 truncate">{opt.label}</span>
                {opt.description && (
                  <span className="text-xs text-zinc-500 dark:text-zinc-400 shrink-0">
                    {opt.description}
                  </span>
                )}
                {isSelected && (
                  <Check size={14} className="text-zinc-500 dark:text-zinc-400 shrink-0" />
                )}
              </button>
            );
          })}
        </div>
      )}
    </div>
  );
}
