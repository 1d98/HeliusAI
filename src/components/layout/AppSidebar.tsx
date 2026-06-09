import { useQueryClient } from '@tanstack/react-query';
import { useCallback, useEffect, useMemo } from 'react';

import type { Session } from '@/features/sessions/api';

import { NewChatButton } from '@/components/sidebar/NewChatButton';
import { SessionItem } from '@/components/sidebar/SessionItem';
import { SystemPromptPreset } from '@/components/sidebar/SystemPromptPreset';
import { useModelsStore } from '@/features/models/store';
import { useProvidersStore } from '@/features/providers/store';
import { useCreateSession, useSessions } from '@/features/sessions/queries';
import { useSessionsStore } from '@/features/sessions/store';
import { useT } from '@/i18n';
import { currentPath, navigate } from '@/lib/navigation';

export function AppSidebar() {
  const { data: sessions } = useSessions(false);
  const { activeSessionId, setActiveSessionId } = useSessionsStore();
  const activeProviderId = useProvidersStore((s) => s.activeProviderId);
  const selectedLocalModelId = useModelsStore((s) => s.selectedLocalModelId);
  const activeRemoteModelId = useModelsStore((s) => s.activeRemoteModelId);
  const create = useCreateSession();
  const qc = useQueryClient();
  const t = useT();

  const handleNewChat = useCallback(() => {
    const modelId =
      activeProviderId === 'ollama-local'
        ? (activeRemoteModelId ?? 'default')
        : (selectedLocalModelId ?? 'default');
    create.mutate(
      { title: t('models.newChat', 'New chat'), providerId: activeProviderId, modelId },
      {
        onSuccess: (session) => {
          setActiveSessionId(session.id);
          qc.invalidateQueries({ queryKey: ['sessions'] });
          // If we're on a non-chat page (e.g. /models or /settings),
          // route back to the chat so the user immediately sees
          // the new conversation instead of being stranded on the
          // old page.
          const p = currentPath();
          if (p !== '/') navigate('/');
        },
      },
    );
  }, [
    activeProviderId,
    activeRemoteModelId,
    selectedLocalModelId,
    create,
    setActiveSessionId,
    qc,
    t,
  ]);

  // Selecting a session from the sidebar should always return the
  // user to the chat view. Without this, a click while on /models
  // or /settings would update the active session but leave the
  // wrong page rendered.
  const handleSelectSession = useCallback(
    (id: string) => {
      setActiveSessionId(id);
      const p = currentPath();
      if (p !== '/') navigate('/');
    },
    [setActiveSessionId],
  );

  useEffect(() => {
    const onNewChat = () => handleNewChat();
    const onSelect = (e: Event) => {
      const id = (e as CustomEvent<string>).detail;
      if (typeof id === 'string' && id.length > 0) {
        handleSelectSession(id);
      }
    };
    window.addEventListener('helius:new-chat', onNewChat);
    window.addEventListener('helius:select-session', onSelect);
    return () => {
      window.removeEventListener('helius:new-chat', onNewChat);
      window.removeEventListener('helius:select-session', onSelect);
    };
  }, [handleNewChat, handleSelectSession]);

  const { pinned, recent, archived } = useMemo(() => {
    const all = sessions ?? [];
    return {
      pinned: all.filter((s) => s.pinned === 1).sort((a, b) => b.updated_at - a.updated_at),
      recent: all
        .filter((s) => s.pinned === 0)
        .sort((a, b) => b.updated_at - a.updated_at)
        .slice(0, 20),
      archived: all.filter((s) => s.archived === 1).sort((a, b) => b.updated_at - a.updated_at),
    };
  }, [sessions]);

  const isEmpty = pinned.length === 0 && recent.length === 0 && archived.length === 0;

  return (
    <aside className="w-72 shrink-0 border-r border-zinc-200 dark:border-zinc-800 bg-zinc-50 dark:bg-zinc-950 flex flex-col">
      <div className="p-3 space-y-2">
        <NewChatButton onCreate={handleNewChat} disabled={create.isPending} />
        <SystemPromptPreset />
      </div>

      <div className="flex-1 overflow-y-auto px-2 pb-2">
        {pinned.length > 0 && (
          <Section
            title={t('common.pinned')}
            items={pinned}
            activeId={activeSessionId}
            onSelect={handleSelectSession}
          />
        )}
        {recent.length > 0 && (
          <Section
            title={t('common.recent')}
            items={recent}
            activeId={activeSessionId}
            onSelect={handleSelectSession}
          />
        )}
        {archived.length > 0 && (
          <Section
            title={t('common.archived')}
            items={archived}
            activeId={activeSessionId}
            onSelect={handleSelectSession}
          />
        )}
        {isEmpty && (
          <div className="p-8 text-center text-sm text-zinc-500 dark:text-zinc-400">
            {t('sidebar.empty', 'No chats yet — start one above.')}
          </div>
        )}
      </div>
    </aside>
  );
}

function Section({
  title,
  items,
  activeId,
  onSelect,
}: {
  title: string;
  items: Session[];
  activeId: string | null;
  onSelect: (id: string) => void;
}) {
  return (
    <div className="mb-2">
      <h3 className="text-[11px] uppercase text-zinc-500 dark:text-zinc-400 px-2.5 mb-1 tracking-wider font-medium">
        {title}
      </h3>
      <div className="space-y-0.5">
        {items.map((s) => (
          <SessionItem key={s.id} session={s} active={s.id === activeId} onSelect={onSelect} />
        ))}
      </div>
    </div>
  );
}
