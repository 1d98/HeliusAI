import {
  ArrowRight,
  Cpu,
  Hash,
  MessageSquarePlus,
  Monitor,
  Moon,
  PanelLeftClose,
  PanelLeftOpen,
  Search,
  Settings,
  Square,
  Sun,
} from 'lucide-react';
import { useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { createPortal } from 'react-dom';

import { useSessions } from '@/features/sessions/queries';
import { useSettingsStore, type Theme } from '@/features/system/settings-store';
import { useT } from '@/i18n';
import { cn } from '@/lib/cn';
import { currentPath, navigate } from '@/lib/navigation';

type CommandItem = {
  id: string;
  type: 'command' | 'session';
  label: string;
  hint?: string;
  icon: ReactNode;
  shortcut?: string;
  action: () => void | Promise<void>;
  keywords?: string[];
};

interface Props {
  open: boolean;
  onClose: () => void;
  onNewChat?: () => void;
  onSelectSession?: (id: string) => void;
  onStopStreaming?: () => void;
  onToggleSidebar?: () => void;
  sidebarHidden?: boolean;
}

function NewChatIcon() {
  return <MessageSquarePlus size={14} aria-hidden />;
}

function StopIcon() {
  return <Square size={14} aria-hidden />;
}

export function CommandPalette({
  open,
  onClose,
  onNewChat,
  onSelectSession,
  onStopStreaming,
  onToggleSidebar,
  sidebarHidden = false,
}: Props) {
  const [query, setQuery] = useState('');
  const [activeIdx, setActiveIdx] = useState(0);
  const [prevOpen, setPrevOpen] = useState(open);
  const [prevQuery, setPrevQuery] = useState('');
  const inputRef = useRef<HTMLInputElement>(null);
  const listRef = useRef<HTMLDivElement>(null);
  const { data: sessions } = useSessions(false);
  const { setTheme } = useSettingsStore();
  const t = useT();

  if (open !== prevOpen) {
    setPrevOpen(open);
    if (open) {
      setQuery('');
      setPrevQuery('');
      setActiveIdx(0);
    }
  } else if (query !== prevQuery) {
    setPrevQuery(query);
    setActiveIdx(0);
  }

  useEffect(() => {
    if (!open) return;
    const t = window.setTimeout(() => inputRef.current?.focus(), 30);
    return () => window.clearTimeout(t);
  }, [open]);

  const items = useMemo<CommandItem[]>(() => {
    const cmds: CommandItem[] = [
      {
        id: 'new-chat',
        type: 'command',
        label: t('common.chat'),
        hint: t('onboarding.welcome.body').slice(0, 40),
        icon: <NewChatIcon />,
        shortcut: 'Cmd+N',
        action: () => {
          onNewChat?.();
          navigate('/');
          onClose();
        },
        keywords: ['create', 'conversation', 'message'],
      },
      {
        id: 'go-chat',
        type: 'command',
        label: t('common.chat'),
        hint: t('chat.welcome'),
        icon: <NewChatIcon />,
        action: () => {
          navigate('/');
          onClose();
        },
        keywords: ['home', 'messages'],
      },
      {
        id: 'go-models',
        type: 'command',
        label: t('common.models'),
        hint: t('models.subtitle').slice(0, 40),
        icon: <Cpu size={14} aria-hidden />,
        shortcut: 'Cmd+M',
        action: () => {
          navigate('/models');
          onClose();
        },
        keywords: ['library', 'download', 'huggingface'],
      },
      {
        id: 'go-settings',
        type: 'command',
        label: t('common.settings'),
        hint: t('settings.subtitle').slice(0, 40),
        icon: <Settings size={14} aria-hidden />,
        shortcut: 'Cmd+,',
        action: () => {
          navigate('/settings');
          onClose();
        },
        keywords: ['preferences', 'config', 'options'],
      },
      {
        id: 'toggle-sidebar',
        type: 'command',
        label: sidebarHidden ? t('tt.showSidebar') : t('tt.hideSidebar'),
        hint: t('tt.hideSidebar'),
        icon: sidebarHidden ? (
          <PanelLeftOpen size={14} aria-hidden />
        ) : (
          <PanelLeftClose size={14} aria-hidden />
        ),
        shortcut: 'Cmd+/',
        action: () => {
          onToggleSidebar?.();
          onClose();
        },
        keywords: ['hide', 'show', 'panel', 'session'],
      },
      {
        id: 'stop-streaming',
        type: 'command',
        label: t('chat.stop'),
        hint: t('chat.stop'),
        icon: <StopIcon />,
        action: () => {
          onStopStreaming?.();
          onClose();
        },
        keywords: ['cancel', 'abort', 'stop'],
      },
      {
        id: 'theme-light',
        type: 'command',
        label: t('theme.light'),
        icon: <Sun size={14} aria-hidden />,
        action: () => {
          setTheme('light');
          onClose();
        },
        keywords: ['appearance', 'light mode', 'sun'],
      },
      {
        id: 'theme-dark',
        type: 'command',
        label: t('theme.dark'),
        icon: <Moon size={14} aria-hidden />,
        action: () => {
          setTheme('dark');
          onClose();
        },
        keywords: ['appearance', 'dark mode', 'moon'],
      },
      {
        id: 'theme-system',
        type: 'command',
        label: t('theme.system'),
        icon: <Monitor size={14} aria-hidden />,
        action: () => {
          setTheme('system');
          onClose();
        },
        keywords: ['appearance', 'auto', 'os'],
      },
    ];

    const sessionItems: CommandItem[] = (sessions ?? []).slice(0, 20).map((s) => ({
      id: `session-${s.id}`,
      type: 'session' as const,
      label: s.title || t('common.unnamedSession', 'Untitled chat'),
      hint: t('common.session', 'Session'),
      icon: <Hash size={14} aria-hidden />,
      action: () => {
        navigate('/');
        onSelectSession?.(s.id);
        onClose();
      },
    }));

    return [...cmds, ...sessionItems];
  }, [
    sessions,
    setTheme,
    onClose,
    onNewChat,
    onSelectSession,
    onStopStreaming,
    onToggleSidebar,
    sidebarHidden,
    t,
  ]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return items;
    return items.filter((it) => {
      const inLabel = it.label.toLowerCase().includes(q);
      const inHint = it.hint?.toLowerCase().includes(q);
      const inKw = it.keywords?.some((k) => k.toLowerCase().includes(q));
      return inLabel || inHint || inKw;
    });
  }, [items, query]);

  // "Ask the model" fallback: surface a one-shot item that pipes
  // the query text into ChatView via a CustomEvent.
  const askModelItem = useMemo<CommandItem | null>(() => {
    const q = query.trim();
    if (!q) return null;
    if (filtered.length > 0) return null;
    return {
      id: 'ask-model',
      type: 'command',
      label: `${t('common.askModel')}: "${q}"`,
      hint: t('common.askModel'),
      icon: <MessageSquarePlus size={14} aria-hidden />,
      shortcut: '↵',
      action: () => {
        if (currentPath() !== '/') navigate('/');
        window.setTimeout(() => {
          window.dispatchEvent(new CustomEvent<string>('helius:ask-model', { detail: q }));
        }, 100);
        onClose();
      },
      keywords: [],
    };
  }, [query, filtered.length, onClose, t]);

  const allItems = useMemo(
    () => (askModelItem ? [askModelItem, ...filtered] : filtered),
    [askModelItem, filtered],
  );

  const safeActiveIdx = allItems.length === 0 ? 0 : Math.min(activeIdx, allItems.length - 1);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        onClose();
        return;
      }
      if (e.key === 'ArrowDown') {
        e.preventDefault();
        setActiveIdx((i) => {
          if (allItems.length === 0) return 0;
          return Math.min(allItems.length - 1, i + 1);
        });
        return;
      }
      if (e.key === 'ArrowUp') {
        e.preventDefault();
        setActiveIdx((i) => Math.max(0, i - 1));
        return;
      }
      if (e.key === 'Enter') {
        e.preventDefault();
        const item = allItems[safeActiveIdx];
        if (item) {
          void item.action();
        }
      }
    };
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
  }, [open, allItems, safeActiveIdx, onClose]);

  useEffect(() => {
    if (!listRef.current) return;
    const el = listRef.current.querySelector<HTMLElement>(`[data-idx="${safeActiveIdx}"]`);
    if (el && typeof el.scrollIntoView === 'function') {
      el.scrollIntoView({ block: 'nearest' });
    }
  }, [safeActiveIdx]);

  if (!open) return null;
  if (typeof document === 'undefined') return null;

  return createPortal(
    <div
      className="fixed inset-0 z-[200] flex items-start justify-center bg-zinc-950/50 backdrop-blur-sm pt-[15vh]"
      onClick={onClose}
      role="dialog"
      aria-modal="true"
      aria-label="Command palette"
    >
      <div
        className="w-full max-w-2xl mx-4 bg-white dark:bg-zinc-900 rounded-lg border border-zinc-200 dark:border-zinc-800 shadow-2xl overflow-hidden"
        onClick={(e) => e.stopPropagation()}
        data-testid="command-palette"
      >
        <div className="flex items-center gap-2 px-4 py-3 border-b border-zinc-200 dark:border-zinc-800">
          <Search size={16} className="text-zinc-400 shrink-0" aria-hidden />
          <input
            ref={inputRef}
            type="text"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder={`${t('common.search')}…`}
            data-testid="command-palette-input"
            className="flex-1 bg-transparent text-sm text-zinc-900 dark:text-zinc-100 placeholder-zinc-400 outline-none"
            autoComplete="off"
            spellCheck={false}
          />
          <kbd className="hidden sm:inline-block text-[10px] px-1.5 py-0.5 rounded bg-zinc-100 dark:bg-zinc-800 text-zinc-500 dark:text-zinc-400 font-mono">
            Esc
          </kbd>
        </div>

        <div
          ref={listRef}
          className="max-h-[60vh] overflow-y-auto py-1"
          data-testid="command-palette-list"
        >
          {allItems.length === 0 ? (
            <div
              className="px-4 py-8 text-center text-sm text-zinc-500 dark:text-zinc-400"
              data-testid="command-palette-empty"
            >
              {t('common.search')}: &quot;{query}&quot;
            </div>
          ) : (
            allItems.map((item, idx) => {
              const isActive = idx === safeActiveIdx;
              return (
                <button
                  key={item.id}
                  type="button"
                  data-idx={idx}
                  data-testid={`command-palette-item-${item.id}`}
                  onClick={() => void item.action()}
                  onMouseEnter={() => setActiveIdx(idx)}
                  className={cn(
                    'w-full flex items-center gap-3 px-4 py-2 text-left transition cursor-pointer focus:outline-none',
                    isActive
                      ? 'bg-zinc-100 dark:bg-zinc-800 text-zinc-900 dark:text-zinc-100'
                      : 'text-zinc-700 dark:text-zinc-300 hover:bg-zinc-50 dark:hover:bg-zinc-800/50',
                  )}
                >
                  <span
                    className={cn(
                      'shrink-0',
                      isActive ? 'text-zinc-900 dark:text-zinc-100' : 'text-zinc-400',
                    )}
                  >
                    {item.icon}
                  </span>
                  <span className="flex-1 min-w-0">
                    <span className="block text-sm font-medium truncate">{item.label}</span>
                    {item.hint && (
                      <span className="block text-xs text-zinc-500 dark:text-zinc-400 truncate">
                        {item.hint}
                      </span>
                    )}
                  </span>
                  {item.shortcut && (
                    <kbd className="hidden sm:inline-block text-[10px] px-1.5 py-0.5 rounded bg-zinc-100 dark:bg-zinc-800 text-zinc-500 dark:text-zinc-400 font-mono shrink-0">
                      {item.shortcut}
                    </kbd>
                  )}
                  {isActive && (
                    <ArrowRight size={12} className="text-zinc-400 shrink-0" aria-hidden />
                  )}
                </button>
              );
            })
          )}
        </div>

        <div className="flex items-center gap-3 px-4 py-2 border-t border-zinc-200 dark:border-zinc-800 text-[10px] text-zinc-500 dark:text-zinc-400 bg-zinc-50 dark:bg-zinc-900/50">
          <span className="inline-flex items-center gap-1">
            <kbd className="px-1 rounded bg-zinc-200 dark:bg-zinc-800 font-mono">↑↓</kbd>
            navigate
          </span>
          <span className="inline-flex items-center gap-1">
            <kbd className="px-1 rounded bg-zinc-200 dark:bg-zinc-800 font-mono">↵</kbd>
            select
          </span>
          <span className="inline-flex items-center gap-1">
            <kbd className="px-1 rounded bg-zinc-200 dark:bg-zinc-800 font-mono">esc</kbd>
            close
          </span>
          <div className="flex-1" />
          <span>HeliusAI</span>
        </div>
      </div>
    </div>,
    document.body,
  );
}

export type { Theme };
