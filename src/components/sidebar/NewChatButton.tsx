import { Plus } from 'lucide-react';

import { useT } from '@/i18n';

interface Props {
  onCreate?: () => void;
  disabled?: boolean;
}

export function NewChatButton({ onCreate, disabled = false }: Props) {
  const t = useT();
  return (
    <button
      type="button"
      onClick={() => onCreate?.()}
      className="w-full flex items-center justify-center gap-1.5 h-9 px-3 rounded-md bg-zinc-900 dark:bg-zinc-100 text-zinc-100 dark:text-zinc-900 text-sm font-medium hover:bg-zinc-800 dark:hover:bg-zinc-200 active:scale-[0.98] transition disabled:opacity-50 disabled:cursor-not-allowed cursor-pointer focus:outline-none focus:ring-2 focus:ring-zinc-300 dark:focus:ring-zinc-700"
      disabled={disabled}
    >
      <Plus size={16} />
      <span>{t('common.chat')}</span>
    </button>
  );
}
