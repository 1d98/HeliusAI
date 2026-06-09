import { useQuery, useQueryClient } from '@tanstack/react-query';
import { listen } from '@tauri-apps/api/event';
import {
  Box,
  Check,
  ChevronDown,
  ChevronRight,
  Cpu,
  Loader2,
  Monitor,
  Moon,
  MoreHorizontal,
  PanelLeftClose,
  PanelLeftOpen,
  Search,
  Server,
  Settings as SettingsIcon,
  Sun,
} from 'lucide-react';
import { useEffect, useMemo, useRef, useState, type ComponentType } from 'react';

import { useSidebarVisibility } from './sidebar-visible-store';

import { CommandPalette } from '@/components/CommandPalette';
import { LocaleSwitcher } from '@/components/ui/LocaleSwitcher';
import { ToastContainer } from '@/components/ui/Toast';
import { toast } from '@/components/ui/toast-store';
import { modelsApi, type LocalModel } from '@/features/models/api';
import { useModelsStore } from '@/features/models/store';
import { providersApi, type ProviderInfo, type SidecarInfo } from '@/features/providers/api';
import { useProvidersStore } from '@/features/providers/store';
import { useCreateSession } from '@/features/sessions/queries';
import { useSessionsStore } from '@/features/sessions/store';
import { useSettingsStore, type Theme } from '@/features/system/settings-store';
import { useHotkey } from '@/hooks/useHotkey';
import { useT } from '@/i18n';
import { cn } from '@/lib/cn';
import { currentPath, navigate } from '@/lib/navigation';

const STATUS_VAR: Record<string, string> = {
  error: 'var(--color-status-error)',
  ready: 'var(--color-status-ready)',
  starting: 'var(--color-status-starting)',
  idle: 'var(--color-status-idle)',
};

function statusKey(
  sidecar: SidecarInfo | null,
  sidecarError: string | null,
  isStarting: boolean,
): 'error' | 'ready' | 'starting' | 'idle' {
  if (sidecarError) return 'error';
  if (isStarting || sidecar?.state === 'starting') return 'starting';
  if (sidecar?.state === 'ready') return 'ready';
  return 'idle';
}

function StatusDot({ status }: { status: 'error' | 'ready' | 'starting' | 'idle' }) {
  const color = STATUS_VAR[status] ?? STATUS_VAR.idle;
  const isAnimating = status === 'starting';
  return (
    <span
      aria-hidden
      className={cn(
        'inline-block w-1.5 h-1.5 rounded-full shrink-0',
        isAnimating && 'animate-pulse',
      )}
      style={{ background: color }}
    />
  );
}

function StatusLabel({ k }: { k: 'error' | 'ready' | 'starting' | 'idle' }) {
  const t = useT();
  return <span>{t(STATUS_KEY[k])}</span>;
}

const STATUS_KEY: Record<
  'error' | 'ready' | 'starting' | 'idle',
  'sidecar.error' | 'sidecar.ready' | 'sidecar.starting' | 'sidecar.idle'
> = {
  error: 'sidecar.error',
  ready: 'sidecar.ready',
  starting: 'sidecar.starting',
  idle: 'sidecar.idle',
};

interface ModelOption {
  id: string;
  label: string;
  modelPath?: string;
  contextLength?: number;
}

interface ModelPickerProps {
  providers: ProviderInfo[];
  activeProviderId: string;
  onProviderChange: (id: string) => void;
  availableModels: ModelOption[];
  selectedModelId: string | null;
  onModelChange: (id: string) => void;
  placeholder: string;
  disabled?: boolean;
  ollamaDown?: boolean;
  showStatus?: boolean;
  statusKey?: 'error' | 'ready' | 'starting' | 'idle';
  onClick?: () => void;
}

function ModelPicker({
  providers,
  activeProviderId,
  onProviderChange,
  availableModels,
  selectedModelId,
  onModelChange,
  placeholder,
  disabled,
  ollamaDown,
  showStatus,
  statusKey: status,
  onClick,
}: ModelPickerProps) {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  const t = useT();
  const activeProvider = providers.find((p) => p.id === activeProviderId);
  const selectedModel = availableModels.find((m) => m.id === selectedModelId);

  useEffect(() => {
    if (!open) return;
    const onClickOutside = (e: MouseEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node)) {
        setOpen(false);
      }
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setOpen(false);
    };
    document.addEventListener('mousedown', onClickOutside);
    document.addEventListener('keydown', onKey);
    return () => {
      document.removeEventListener('mousedown', onClickOutside);
      document.removeEventListener('keydown', onKey);
    };
  }, [open]);

  return (
    <div ref={ref} className="relative shrink min-w-0">
      <button
        type="button"
        onClick={() => {
          if (onClick && !open) onClick();
          if (disabled) return;
          setOpen((o) => !o);
        }}
        disabled={disabled}
        aria-label={t('tt.model')}
        aria-haspopup="dialog"
        aria-expanded={open}
        data-testid="model-picker-trigger"
        title={selectedModel?.label ?? placeholder}
        className={cn(
          'flex items-center gap-1.5 h-8 pl-2 pr-2 rounded-md border text-sm transition cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed focus:outline-none focus:ring-2 focus:ring-zinc-300 dark:focus:ring-zinc-700',
          'border-zinc-200 dark:border-zinc-800 bg-white dark:bg-zinc-900 text-zinc-900 dark:text-zinc-100 hover:bg-zinc-50 dark:hover:bg-zinc-800',
          'max-w-[min(420px,calc(100vw-14rem))]',
        )}
      >
        {showStatus && status && (
          <span className="shrink-0" data-testid="sidecar-status" data-status={status}>
            <StatusDot status={status} />
          </span>
        )}
        <span className="shrink-0 text-zinc-500 dark:text-zinc-400">
          {activeProvider?.kind === 'ollama' ? <Box size={14} /> : <Server size={14} />}
        </span>
        <span className="truncate text-left">
          {selectedModel ? (
            <span className="font-medium">{selectedModel.label}</span>
          ) : (
            <span className="text-zinc-500 dark:text-zinc-400">{placeholder}</span>
          )}
        </span>
        {ollamaDown && (
          <span
            className="shrink-0 text-[10px] font-medium px-1.5 py-0.5 rounded bg-red-100 dark:bg-red-950/50 text-red-700 dark:text-red-300"
            title={t('sidecar.ollamaDown', 'Ollama unreachable — start ollama serve')}
          >
            {t('common.offline', 'offline')}
          </span>
        )}
        <ChevronDown
          size={12}
          className={cn(
            'text-zinc-400 dark:text-zinc-500 shrink-0 transition-transform',
            open && 'rotate-180',
          )}
        />
      </button>
      {open && (
        <div
          role="dialog"
          aria-label={t('tt.model')}
          className="absolute top-full mt-1 w-[min(420px,calc(100vw-1.5rem))] left-0 rounded-lg border border-zinc-200 dark:border-zinc-800 bg-white dark:bg-zinc-900 shadow-2xl z-50 overflow-hidden"
        >
          {providers.length > 1 && (
            <div className="p-1.5 border-b border-zinc-200 dark:border-zinc-800">
              <div className="px-2 py-1 text-[10px] uppercase tracking-wider text-zinc-500 dark:text-zinc-400 font-medium">
                {t('tt.provider')}
              </div>
              {providers.map((p) => {
                const Icon = p.kind === 'ollama' ? Cpu : Server;
                const isActive = p.id === activeProviderId;
                return (
                  <button
                    key={p.id}
                    type="button"
                    onClick={() => {
                      onProviderChange(p.id);
                      setOpen(false);
                    }}
                    data-testid={`provider-option-${p.id}`}
                    className={cn(
                      'w-full flex items-center gap-2 px-2 py-1.5 rounded-md text-sm text-left transition cursor-pointer focus:outline-none',
                      isActive
                        ? 'bg-zinc-100 dark:bg-zinc-800 text-zinc-900 dark:text-zinc-100'
                        : 'text-zinc-700 dark:text-zinc-300 hover:bg-zinc-100 dark:hover:bg-zinc-800',
                    )}
                  >
                    <Icon size={14} className="text-zinc-500 dark:text-zinc-400 shrink-0" />
                    <span className="flex-1 min-w-0 truncate">{p.name}</span>
                    {isActive && <Check size={14} className="shrink-0" aria-hidden />}
                  </button>
                );
              })}
            </div>
          )}
          <div className="p-1.5 max-h-[60vh] overflow-y-auto">
            <div className="px-2 py-1 text-[10px] uppercase tracking-wider text-zinc-500 dark:text-zinc-400 font-medium">
              {t('tt.model')}
            </div>
            {availableModels.length === 0 ? (
              <div className="px-2 py-3 text-sm text-zinc-500 dark:text-zinc-400">
                {placeholder}
              </div>
            ) : (
              availableModels.map((m) => {
                const isSelected = m.id === selectedModelId;
                return (
                  <button
                    key={m.id}
                    type="button"
                    onClick={() => {
                      onModelChange(m.id);
                      setOpen(false);
                    }}
                    data-testid={`model-option-${m.id}`}
                    className={cn(
                      'w-full flex items-center gap-2 px-2 py-1.5 rounded-md text-sm text-left transition cursor-pointer focus:outline-none',
                      isSelected
                        ? 'bg-zinc-100 dark:bg-zinc-800 text-zinc-900 dark:text-zinc-100'
                        : 'text-zinc-700 dark:text-zinc-300 hover:bg-zinc-100 dark:hover:bg-zinc-800',
                    )}
                  >
                    <span className="flex-1 min-w-0 truncate">{m.label}</span>
                    {m.contextLength ? (
                      <span className="text-[10px] font-mono text-zinc-500 dark:text-zinc-400 shrink-0">
                        {(m.contextLength / 1024).toFixed(0)}K
                      </span>
                    ) : null}
                    {isSelected && <Check size={14} className="shrink-0" aria-hidden />}
                  </button>
                );
              })
            )}
          </div>
        </div>
      )}
    </div>
  );
}

function OverflowMenu() {
  const theme = useSettingsStore((s) => s.theme);
  const setTheme = useSettingsStore((s) => s.setTheme);
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  const t = useT();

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

  const themes: {
    value: Theme;
    label: string;
    icon: ComponentType<{ size?: number; className?: string }>;
  }[] = [
    { value: 'light', label: t('theme.light'), icon: Sun },
    { value: 'dark', label: t('theme.dark'), icon: Moon },
    { value: 'system', label: t('theme.system'), icon: Monitor },
  ];

  return (
    <div ref={ref} className="relative">
      <button
        type="button"
        onClick={() => setOpen((o) => !o)}
        aria-label={t('common.more')}
        aria-haspopup="menu"
        aria-expanded={open}
        data-testid="overflow-menu-trigger"
        className="h-8 w-8 inline-flex items-center justify-center rounded-md text-zinc-500 dark:text-zinc-400 hover:bg-zinc-100 dark:hover:bg-zinc-800 hover:text-zinc-900 dark:hover:text-zinc-100 transition cursor-pointer focus:outline-none focus:ring-2 focus:ring-zinc-300 dark:focus:ring-zinc-700"
      >
        <MoreHorizontal size={16} aria-hidden />
      </button>
      {open && (
        <div
          role="menu"
          className="absolute right-0 top-full mt-1 w-60 max-w-[calc(100vw-1rem)] rounded-md border border-zinc-200 dark:border-zinc-800 bg-white dark:bg-zinc-900 shadow-xl py-1 z-50"
        >
          <div className="px-2.5 py-1 text-[10px] uppercase tracking-wider text-zinc-500 dark:text-zinc-400 font-medium">
            {t('tt.theme')}
          </div>
          {themes.map(({ value, label, icon: Icon }) => (
            <button
              key={value}
              type="button"
              role="menuitemradio"
              aria-checked={theme === value}
              onClick={() => {
                setTheme(value);
                setOpen(false);
              }}
              data-testid={`overflow-theme-${value}`}
              className={cn(
                'w-full flex items-center gap-2 px-2.5 py-1.5 text-sm text-left transition cursor-pointer focus:outline-none',
                theme === value
                  ? 'bg-zinc-100 dark:bg-zinc-800 text-zinc-900 dark:text-zinc-100'
                  : 'text-zinc-700 dark:text-zinc-300 hover:bg-zinc-100 dark:hover:bg-zinc-800',
              )}
            >
              <Icon size={14} className="text-zinc-500 dark:text-zinc-400 shrink-0" />
              <span className="flex-1">{label}</span>
              {theme === value && <Check size={14} className="shrink-0" aria-hidden />}
            </button>
          ))}
          <div className="my-1 h-px bg-zinc-200 dark:bg-zinc-800" />
          <div className="px-2.5 py-1 text-[10px] uppercase tracking-wider text-zinc-500 dark:text-zinc-400 font-medium flex items-center justify-between">
            <span>{t('tt.language')}</span>
            <ChevronRight size={12} className="opacity-0" />
          </div>
          <div className="px-1">
            <LocaleSwitcher compact />
          </div>
          <div className="my-1 h-px bg-zinc-200 dark:bg-zinc-800" />
          <button
            type="button"
            role="menuitem"
            onClick={() => {
              // Clicking the active route's nav link takes the user
              // back to the home chat (logo-style gesture). This
              // keeps the previous "tap-again-to-go-home" affordance
              // even after collapsing the nav into the overflow menu.
              if (currentPath().startsWith('/models')) {
                navigate('/');
              } else {
                navigate('/models');
              }
              setOpen(false);
            }}
            data-testid="nav-models"
            className="w-full flex items-center gap-2 px-2.5 py-1.5 text-sm text-left text-zinc-700 dark:text-zinc-300 hover:bg-zinc-100 dark:hover:bg-zinc-800 cursor-pointer focus:outline-none"
          >
            <Cpu size={14} className="text-zinc-500 dark:text-zinc-400 shrink-0" />
            <span className="flex-1">{t('common.models')}</span>
          </button>
          <button
            type="button"
            role="menuitem"
            onClick={() => {
              if (currentPath().startsWith('/settings')) {
                navigate('/');
              } else {
                navigate('/settings');
              }
              setOpen(false);
            }}
            data-testid="nav-settings"
            className="w-full flex items-center gap-2 px-2.5 py-1.5 text-sm text-left text-zinc-700 dark:text-zinc-300 hover:bg-zinc-100 dark:hover:bg-zinc-800 cursor-pointer focus:outline-none"
          >
            <SettingsIcon size={14} className="text-zinc-500 dark:text-zinc-400 shrink-0" />
            <span className="flex-1">{t('common.settings')}</span>
          </button>
        </div>
      )}
    </div>
  );
}

export function AppHeader() {
  const {
    providers,
    setProviders,
    sidecar,
    setSidecar,
    sidecarError,
    setSidecarError,
    isStarting,
    setIsStarting,
    activeProviderId,
    setActiveProviderId,
    setActiveModelId,
  } = useProvidersStore();
  const {
    selectedLocalModelId,
    setSelectedLocalModelId,
    selectedRemoteModelId,
    setSelectedRemoteModelId,
    setActiveRemoteModelId,
  } = useModelsStore();
  const { activeSessionId, setActiveSessionId } = useSessionsStore();
  const createSession = useCreateSession();
  const qc = useQueryClient();
  const { sidebarVisible, toggleSidebar } = useSidebarVisibility();
  const t = useT();

  const handleGoHome = () => {
    if (currentPath() === '/') {
      const input = document.querySelector<HTMLTextAreaElement>('textarea');
      input?.focus();
      return;
    }
    if (!activeSessionId) {
      const modelId =
        activeProviderId === 'ollama-local'
          ? (useModelsStore.getState().activeRemoteModelId ?? 'default')
          : (useModelsStore.getState().selectedLocalModelId ?? 'default');
      createSession.mutate(
        { title: 'New chat', providerId: activeProviderId, modelId },
        {
          onSuccess: (session) => {
            setActiveSessionId(session.id);
            qc.invalidateQueries({ queryKey: ['sessions'] });
          },
        },
      );
    }
    navigate('/');
  };

  const providersQuery = useQuery({
    queryKey: ['providers'],
    queryFn: () => providersApi.list(),
  });
  useEffect(() => {
    if (providersQuery.data) setProviders(providersQuery.data);
  }, [providersQuery.data, setProviders]);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let cancelled = false;
    void listen<SidecarInfo>('sidecar://state', (e) => {
      if (cancelled) return;
      const next = e.payload;
      setSidecar(next);
      setIsStarting(next.state === 'starting');
      setSidecarError(next.state === 'failed' ? 'Sidecar failed' : null);
      if (next.state === 'ready') {
        toast.success(
          t('sidecar.ready', 'Ready'),
          t(
            'sidecar.readyOnPort',
            { value: String(next.port) },
            `Model loaded on port ${next.port}`,
          ),
        );
      } else if (next.state === 'failed') {
        toast.error(t('sidecar.failed', 'Sidecar failed'), t('common.error', 'Error'));
      } else if (next.state === 'stopped') {
        toast.info(t('sidecar.idle', 'Idle'));
      }
    }).then((u) => {
      if (cancelled) u();
      else unlisten = u;
    });
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [setSidecar, setIsStarting, setSidecarError, t]);

  useEffect(() => {
    if (activeProviderId === 'llamacpp-local') {
      setSidecar(null);
      setIsStarting(false);
      setSidecarError(null);
      providersApi.sidecarStatus().then((s) => {
        if (s) setSidecar(s);
      });
    } else {
      setSidecar(null);
      setIsStarting(false);
      setSidecarError(null);
    }
  }, [activeProviderId, setSidecar, setIsStarting, setSidecarError]);

  const { data: localModels } = useQuery({
    queryKey: ['local-models'],
    queryFn: () => modelsApi.list(),
  });

  const providerModelsQuery = useQuery({
    queryKey: ['provider-models', activeProviderId, sidecar?.state],
    queryFn: () => providersApi.listModels(activeProviderId),
    enabled: !!activeProviderId,
    retry: 1,
    refetchInterval: sidecar?.state === 'starting' ? 2000 : false,
  });
  const providerModels = providerModelsQuery.data;
  const ollamaDown = activeProviderId === 'ollama-local' && providerModelsQuery.isError;

  const chatProviderModels = useMemo(
    () => (providerModels ?? []).filter((m) => !m.is_embedding_only),
    [providerModels],
  );

  useEffect(() => {
    if (activeProviderId !== 'ollama-local') return;
    if (!chatProviderModels || chatProviderModels.length === 0) return;
    if (ollamaDown) return;

    const currentActive = useModelsStore.getState().activeRemoteModelId;
    const stillExists = currentActive && chatProviderModels.some((m) => m.id === currentActive);

    if (!stillExists) {
      const first = chatProviderModels[0];
      if (!first) return;
      useModelsStore.getState().setActiveRemoteModelId(first.id);
      if (useProvidersStore.getState().activeModelId !== first.id) {
        useProvidersStore.getState().setActiveModelId(first.id);
      }
    }
  }, [activeProviderId, chatProviderModels, ollamaDown]);

  let availableModels: ModelOption[] = [];
  let selectedModelId: string | null = null;
  if (activeProviderId === 'llamacpp-local' && localModels) {
    availableModels = (localModels as LocalModel[]).map((m) => ({
      id: m.id,
      label: m.display_name,
      modelPath: m.path,
      contextLength: m.context_length,
    }));
    selectedModelId = selectedLocalModelId;
  } else if (activeProviderId === 'ollama-local' && providerModels && !ollamaDown) {
    availableModels = chatProviderModels.map((m) => ({
      id: m.id,
      label: m.display_name,
      contextLength: m.context_length ?? undefined,
    }));
    selectedModelId = selectedRemoteModelId;
  }

  const handleModelChange = (newId: string) => {
    if (activeProviderId === 'llamacpp-local') {
      setSelectedLocalModelId(newId);
      setActiveModelId(newId);
    } else if (activeProviderId === 'ollama-local') {
      setSelectedRemoteModelId(newId);
      setActiveRemoteModelId(newId);
      setActiveModelId(null);
    }
  };

  const dotKey = statusKey(sidecar, sidecarError, isStarting);
  const noModels = availableModels.length === 0;
  const placeholder = ollamaDown
    ? t('sidecar.ollamaUnreachable', 'Ollama unreachable')
    : activeProviderId === 'ollama-local'
      ? providerModels
        ? t('tt.model', 'Model') + '…'
        : t('sidecar.startModel', 'Loading model…')
      : noModels
        ? t('models.noModels', 'No models yet')
        : t('tt.model', 'Model') + '…';

  const [paletteOpen, setPaletteOpen] = useState(false);

  useHotkey({
    key: 'k',
    meta: true,
    description: 'Open command palette',
    handler: () => setPaletteOpen((o) => !o),
  });
  useHotkey({
    key: 'n',
    meta: true,
    description: 'New chat',
    handler: () => {
      window.dispatchEvent(new CustomEvent('helius:new-chat'));
    },
  });
  useHotkey({
    key: ',',
    meta: true,
    description: 'Open settings',
    handler: () => {
      navigate('/settings');
    },
  });
  useHotkey({
    key: 'm',
    meta: true,
    description: 'Open models',
    handler: () => {
      navigate('/models');
    },
  });
  useHotkey({
    key: '/',
    meta: true,
    description: 'Toggle sidebar',
    handler: toggleSidebar,
  });

  // Keep the legacy `data-testid="sidecar-status"` and `data-status`
  // attrs in the DOM for tests, even when the dot is inside the
  // model picker. We surface them via a small visible badge that
  // also doubles as a status label.
  const showStatus = activeProviderId === 'llamacpp-local';

  return (
    <header className="sticky top-0 z-40 flex items-center gap-1.5 h-12 px-2 sm:px-3 border-b border-zinc-200 dark:border-zinc-800 bg-white/85 dark:bg-zinc-900/85 backdrop-blur-sm min-w-0">
      <button
        type="button"
        onClick={handleGoHome}
        data-testid="header-home"
        className="flex items-center gap-1.5 font-semibold text-sm tracking-tight px-1.5 py-0.5 rounded hover:bg-zinc-100 dark:hover:bg-zinc-800 transition cursor-pointer shrink-0"
        aria-label="HeliusAI home"
      >
        <span>HeliusAI</span>
      </button>

      {showStatus && (
        <div
          className="hidden md:flex items-center gap-1.5 text-xs text-zinc-500 dark:text-zinc-400 whitespace-nowrap shrink-0"
          data-testid="sidecar-status"
          data-status={dotKey}
          title={
            dotKey === 'error'
              ? (sidecarError ?? t('sidecar.error'))
              : sidecar?.port
                ? `${t('sidecar.ready', 'Ready')} · ${sidecar.port}`
                : t(STATUS_KEY[dotKey])
          }
        >
          <StatusDot status={dotKey} />
          <StatusLabel k={dotKey} />
          {dotKey === 'starting' && (
            <Loader2 size={11} className="animate-spin opacity-60" aria-hidden />
          )}
        </div>
      )}

      <div className="flex-1 min-w-0 flex items-center">
        <ModelPicker
          providers={providers}
          activeProviderId={activeProviderId}
          onProviderChange={setActiveProviderId}
          availableModels={availableModels}
          selectedModelId={selectedModelId}
          onModelChange={handleModelChange}
          placeholder={placeholder}
          disabled={noModels && activeProviderId === 'llamacpp-local'}
          ollamaDown={ollamaDown}
          showStatus={false}
        />
      </div>

      <div className="flex items-center gap-1 shrink-0">
        <button
          type="button"
          onClick={toggleSidebar}
          data-testid="toggle-sidebar"
          aria-label={sidebarVisible ? t('tt.hideSidebar') : t('tt.showSidebar')}
          title={sidebarVisible ? `${t('tt.hideSidebar')} (⌘/)` : `${t('tt.showSidebar')} (⌘/)`}
          className="h-8 w-8 inline-flex items-center justify-center rounded-md text-zinc-500 dark:text-zinc-400 hover:bg-zinc-100 dark:hover:bg-zinc-800 hover:text-zinc-900 dark:hover:text-zinc-100 transition cursor-pointer focus:outline-none focus:ring-2 focus:ring-zinc-300 dark:focus:ring-zinc-700"
        >
          {sidebarVisible ? (
            <PanelLeftClose size={16} aria-hidden />
          ) : (
            <PanelLeftOpen size={16} aria-hidden />
          )}
        </button>

        <button
          type="button"
          onClick={() => setPaletteOpen(true)}
          data-testid="open-command-palette"
          aria-label={t('tt.search')}
          title={`${t('tt.search')} (⌘K)`}
          className="hidden sm:inline-flex h-8 w-8 items-center justify-center rounded-md text-zinc-500 dark:text-zinc-400 hover:bg-zinc-100 dark:hover:bg-zinc-800 hover:text-zinc-900 dark:hover:text-zinc-100 transition cursor-pointer focus:outline-none focus:ring-2 focus:ring-zinc-300 dark:focus:ring-zinc-700"
        >
          <Search size={15} aria-hidden />
        </button>

        <OverflowMenu />
      </div>

      <CommandPalette
        open={paletteOpen}
        onClose={() => setPaletteOpen(false)}
        onNewChat={() => window.dispatchEvent(new CustomEvent('helius:new-chat'))}
        onSelectSession={(id) =>
          window.dispatchEvent(new CustomEvent('helius:select-session', { detail: id }))
        }
        onToggleSidebar={toggleSidebar}
        sidebarHidden={!sidebarVisible}
      />
      <ToastContainer />
    </header>
  );
}
