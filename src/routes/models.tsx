import { useEffect, useState } from 'react';

import { HuggingFaceBrowser } from '@/components/models/HuggingFaceBrowser';
import { ModelLibrary } from '@/components/models/ModelLibrary';
import { useT } from '@/i18n';
import { cn } from '@/lib/cn';

type Tab = 'library' | 'browse';

export default function ModelsRoute() {
  const [tab, setTab] = useState<Tab>('library');
  const t = useT();

  useEffect(() => {
    document.title = `${t('models.title')} — HeliusAI`;
  }, [t]);

  return (
    <div className="h-full overflow-y-auto p-6 max-w-5xl mx-auto text-zinc-900 dark:text-zinc-100">
      <header className="mb-4">
        <h1 className="text-2xl font-semibold">{t('models.title')}</h1>
        <p className="text-sm text-zinc-500 dark:text-zinc-400 mt-1">
          {t('models.subtitle')}
        </p>
      </header>

      <nav
        className="flex gap-1 mb-4 border-b border-zinc-200 dark:border-zinc-800"
        role="tablist"
        aria-label={t('models.tabs.ariaLabel', 'Models sections')}
      >
        <button
          type="button"
          role="tab"
          aria-selected={tab === 'library'}
          onClick={() => setTab('library')}
          className={cn(
            'px-3 h-9 text-sm font-medium transition cursor-pointer border-b-2 -mb-px focus:outline-none',
            tab === 'library'
              ? 'border-zinc-900 dark:border-zinc-100 text-zinc-900 dark:text-zinc-100'
              : 'border-transparent text-zinc-500 dark:text-zinc-400 hover:text-zinc-900 dark:hover:text-zinc-100',
          )}
        >
          {t('models.library')}
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === 'browse'}
          onClick={() => setTab('browse')}
          className={cn(
            'px-3 h-9 text-sm font-medium transition cursor-pointer border-b-2 -mb-px focus:outline-none',
            tab === 'browse'
              ? 'border-zinc-900 dark:border-zinc-100 text-zinc-900 dark:text-zinc-100'
              : 'border-transparent text-zinc-500 dark:text-zinc-400 hover:text-zinc-900 dark:hover:text-zinc-100',
          )}
        >
          {t('models.browseHF')}
        </button>
      </nav>

      {tab === 'library' ? <ModelLibrary /> : <HuggingFaceBrowser />}
    </div>
  );
}
