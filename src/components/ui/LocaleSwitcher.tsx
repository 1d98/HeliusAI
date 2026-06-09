import { Languages } from 'lucide-react';

import { Dropdown } from '@/components/ui/Dropdown';
import { SUPPORTED_LOCALES, useLocale, type Locale } from '@/i18n';
import { cn } from '@/lib/cn';

const LABELS: Record<Locale, string> = {
  en: 'English',
  ru: 'Русский',
};

interface Props {
  /** When true, renders just the language label without the leading icon. */
  compact?: boolean;
  className?: string;
}

export function LocaleSwitcher({ compact, className }: Props) {
  const locale = useLocale((s) => s.locale);
  const setLocale = useLocale((s) => s.setLocale);

  return (
    <Dropdown
      ariaLabel="Language"
      value={locale}
      onChange={(v) => setLocale(v as Locale)}
      options={SUPPORTED_LOCALES.map((l) => ({ value: l, label: LABELS[l] }))}
      className={cn(compact ? 'w-full' : 'min-w-[120px]', className)}
      renderSelected={(opt) => (
        <span className="flex items-center gap-1.5">
          {!compact && <Languages size={14} aria-hidden />}
          <span>{opt?.label ?? ''}</span>
        </span>
      )}
    />
  );
}
