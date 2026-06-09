import { useEffect, useState } from 'react';

import { McpServers } from '@/components/providers/McpServers';
import { OllamaSettings } from '@/components/providers/OllamaSettings';
import { SidecarSettings } from '@/components/providers/SidecarSettings';
import { ToolsPermissions } from '@/components/providers/ToolsPermissions';
import { useProvidersStore } from '@/features/providers/store';
import { useT } from '@/i18n';
import { cn } from '@/lib/cn';

type Tab = 'llamacpp' | 'ollama' | 'tools' | 'mcp';

export default function SettingsRoute() {
  const { activeProviderId } = useProvidersStore();
  const t = useT();
  const [userTab, setUserTab] = useState<Tab | null>(null);

  useEffect(() => {
    document.title = `${t('settings.title')} — HeliusAI`;
  }, [t]);

  const tab: Tab =
    userTab ?? (activeProviderId === 'ollama-local' ? 'ollama' : 'llamacpp');
  const setTab = (next: Tab) => setUserTab(next);

  return (
    <div
      className="h-full overflow-y-auto p-6 max-w-3xl mx-auto text-zinc-900 dark:text-zinc-100"
      data-testid="settings-route"
    >
      <header className="mb-4">
        <h1 className="text-2xl font-semibold">{t('settings.title')}</h1>
        <p className="text-sm text-zinc-500 dark:text-zinc-400 mt-1">
          {t('settings.subtitle')}
        </p>
      </header>

      <nav
        className="flex gap-1 mb-4 border-b border-zinc-200 dark:border-zinc-800"
        role="tablist"
        aria-label={t('settings.tabs.ariaLabel')}
      >
        <button
          type="button"
          role="tab"
          aria-selected={tab === 'llamacpp'}
          onClick={() => setTab('llamacpp')}
          data-testid="settings-tab-llamacpp"
          className={cn(
            'px-3 h-9 text-sm font-medium transition cursor-pointer border-b-2 -mb-px focus:outline-none',
            tab === 'llamacpp'
              ? 'border-zinc-900 dark:border-zinc-100 text-zinc-900 dark:text-zinc-100'
              : 'border-transparent text-zinc-500 dark:text-zinc-400 hover:text-zinc-900 dark:hover:text-zinc-100',
          )}
        >
          {t('settings.llamacpp')}
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === 'ollama'}
          onClick={() => setTab('ollama')}
          data-testid="settings-tab-ollama"
          className={cn(
            'px-3 h-9 text-sm font-medium transition cursor-pointer border-b-2 -mb-px focus:outline-none',
            tab === 'ollama'
              ? 'border-zinc-900 dark:border-zinc-100 text-zinc-900 dark:text-zinc-100'
              : 'border-transparent text-zinc-500 dark:text-zinc-400 hover:text-zinc-900 dark:hover:text-zinc-100',
          )}
        >
          {t('settings.ollama')}
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === 'tools'}
          onClick={() => setTab('tools')}
          data-testid="settings-tab-tools"
          className={cn(
            'px-3 h-9 text-sm font-medium transition cursor-pointer border-b-2 -mb-px focus:outline-none',
            tab === 'tools'
              ? 'border-zinc-900 dark:border-zinc-100 text-zinc-900 dark:text-zinc-100'
              : 'border-transparent text-zinc-500 dark:text-zinc-400 hover:text-zinc-900 dark:hover:text-zinc-100',
          )}
        >
          {t('settings.tools')}
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === 'mcp'}
          onClick={() => setTab('mcp')}
          data-testid="settings-tab-mcp"
          className={cn(
            'px-3 h-9 text-sm font-medium transition cursor-pointer border-b-2 -mb-px focus:outline-none',
            tab === 'mcp'
              ? 'border-zinc-900 dark:border-zinc-100 text-zinc-900 dark:text-zinc-100'
              : 'border-transparent text-zinc-500 dark:text-zinc-400 hover:text-zinc-900 dark:hover:text-zinc-100',
          )}
        >
          {t('settings.mcp')}
        </button>
      </nav>

      {tab === 'llamacpp' ? (
        <SidecarSettings />
      ) : tab === 'ollama' ? (
        <OllamaSettings />
      ) : tab === 'tools' ? (
        <ToolsPermissions />
      ) : (
        <McpServers />
      )}
    </div>
  );
}
