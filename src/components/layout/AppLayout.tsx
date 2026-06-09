import { useEffect } from 'react';

import { AppHeader } from './AppHeader';
import { AppSidebar } from './AppSidebar';
import { useSidebarVisibility } from './sidebar-visible-store';

import type { ReactNode } from 'react';

import { DownloadProgress } from '@/components/models/DownloadProgress';
import { ensureChatListeners } from '@/features/chat/useChat';

export function AppLayout({ children }: { children: ReactNode }) {
  const sidebarVisible = useSidebarVisibility((s) => s.sidebarVisible);

  // Register the chat event listeners at the root so they survive
  // every route change. The store they feed into is module-scope,
  // so navigating away from /chat (e.g. to /models or /settings)
  // mid-stream no longer drops buffered tokens.
  useEffect(() => {
    void ensureChatListeners();
  }, []);

  return (
    <div className="h-screen flex flex-col overflow-hidden bg-zinc-50 dark:bg-zinc-950 text-zinc-900 dark:text-zinc-100">
      <AppHeader />
      <div className="flex-1 flex overflow-hidden min-h-0">
        {sidebarVisible && <AppSidebar />}
        <main className="flex-1 overflow-hidden min-w-0">{children}</main>
      </div>
      <DownloadProgress />
    </div>
  );
}
