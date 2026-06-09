import {
  Clock,
  Copy,
  FilePlus2,
  FileSearch,
  FileSymlink,
  FileText,
  FileType,
  FileX,
  FolderPlus,
  FolderTree,
  Globe,
  Network,
  RotateCcw,
  Save,
  Terminal,
} from 'lucide-react';
import { useEffect, useState } from 'react';

import { usePermissionsStore, type PermissionScope } from '@/features/tools/permissions-store';
import { useT } from '@/i18n';
import { cn } from '@/lib/cn';

interface ToolDef {
  id: string;
  name: string;
  display_name: string;
  description: string;
  icon: React.ComponentType<{ size?: number; className?: string }>;
  category: string;
}

const BUILTIN_TOOLS: ToolDef[] = [
  {
    id: 'read_file',
    name: 'read_file',
    display_name: 'Read file',
    description: 'Read UTF-8 text file contents',
    icon: FileText,
    category: 'filesystem',
  },
  {
    id: 'write_file',
    name: 'write_file',
    display_name: 'Write file',
    description: 'Write text to a file (destructive)',
    icon: FilePlus2,
    category: 'filesystem',
  },
  {
    id: 'list_directory',
    name: 'list_directory',
    display_name: 'List directory',
    description: 'List directory entries',
    icon: FolderTree,
    category: 'filesystem',
  },
  {
    id: 'create_directory',
    name: 'create_directory',
    display_name: 'Create directory',
    description: 'Create a new directory (mkdir -p)',
    icon: FolderPlus,
    category: 'filesystem',
  },
  {
    id: 'delete_file',
    name: 'delete_file',
    display_name: 'Delete file',
    description: 'Delete file or directory (destructive)',
    icon: FileX,
    category: 'filesystem',
  },
  {
    id: 'move_file',
    name: 'move_file',
    display_name: 'Move / rename',
    description: 'Move or rename a file/directory',
    icon: FileSymlink,
    category: 'filesystem',
  },
  {
    id: 'copy_file',
    name: 'copy_file',
    display_name: 'Copy file',
    description: 'Copy a file to a new location',
    icon: Copy,
    category: 'filesystem',
  },
  {
    id: 'search_files',
    name: 'search_files',
    display_name: 'Search files',
    description: 'Find files by name or grep content',
    icon: FileSearch,
    category: 'filesystem',
  },
  {
    id: 'find_files',
    name: 'find_files',
    display_name: 'Find files (recursive)',
    description: 'Recursively find files by name pattern',
    icon: FileType,
    category: 'filesystem',
  },
  {
    id: 'file_info',
    name: 'file_info',
    display_name: 'File info',
    description: 'Get file metadata (size, mtime, perms)',
    icon: FileText,
    category: 'filesystem',
  },
  {
    id: 'shell',
    name: 'shell',
    display_name: 'Run shell command',
    description: 'Execute a shell command (dangerous)',
    icon: Terminal,
    category: 'system',
  },
  {
    id: 'http_fetch',
    name: 'http_fetch',
    display_name: 'HTTP fetch',
    description: 'Fetch an HTTP/HTTPS URL',
    icon: Network,
    category: 'network',
  },
  {
    id: 'web_search',
    name: 'web_search',
    display_name: 'Web search',
    description: 'Search the web via DuckDuckGo',
    icon: Globe,
    category: 'network',
  },
  {
    id: 'datetime',
    name: 'datetime',
    display_name: 'Datetime',
    description: 'Get current UTC date/time',
    icon: Clock,
    category: 'time',
  },
];

const SCOPES: { value: PermissionScope; label: string; description: string }[] = [
  { value: 'always', label: 'Always', description: 'Skip the approval dialog' },
  { value: 'ask', label: 'Ask', description: 'Show approval dialog every time' },
  { value: 'deny', label: 'Deny', description: 'Reject all calls to this tool' },
];

const DEFAULT_SCOPE: PermissionScope = 'ask';

export function ToolsPermissions() {
  const t = useT();
  const { permissions, loaded, load, set, resetAll } = usePermissionsStore();
  const [pendingChanges, setPendingChanges] = useState<Record<string, PermissionScope>>({});
  const [saved, setSaved] = useState(false);

  useEffect(() => {
    void load();
  }, [load]);

  if (!loaded) {
    return (
      <div className="text-sm text-zinc-500 dark:text-zinc-400" data-testid="tools-loading">
        {t('common.loading')}
      </div>
    );
  }

  const currentScope = (toolId: string): PermissionScope => {
    if (toolId in pendingChanges) {
      const v = pendingChanges[toolId];
      if (v) return v;
    }
    const existing = permissions.find((p) => p.tool_id === toolId);
    return existing?.scope ?? DEFAULT_SCOPE;
  };

  const handleSave = async () => {
    for (const [tool_id, scope] of Object.entries(pendingChanges)) {
      if (scope) await set(tool_id, scope);
    }
    setPendingChanges({});
    setSaved(true);
    window.setTimeout(() => setSaved(false), 1500);
  };

  const handleReset = async () => {
    await resetAll();
    setPendingChanges({});
  };

  const hasChanges = Object.keys(pendingChanges).length > 0;

  return (
    <div className="space-y-3" data-testid="tools-permissions">
      <div
        className="p-3 rounded-md bg-blue-50 dark:bg-blue-950/30 border border-blue-200 dark:border-blue-900 text-xs text-blue-700 dark:text-blue-300"
        data-testid="tools-intro"
      >
        {t('settings.tools.intro')}
      </div>

      <div className="space-y-2">
        {BUILTIN_TOOLS.map((tool) => {
          const scope = currentScope(tool.id);
          const Icon = tool.icon;
          return (
            <div
              key={tool.id}
              className="p-3 rounded-md border border-zinc-200 dark:border-zinc-800 bg-white dark:bg-zinc-900"
              data-testid={`tools-row-${tool.id}`}
            >
              <div className="flex items-center gap-2 mb-2">
                <Icon size={16} className="text-zinc-500 dark:text-zinc-400" />
                <div className="flex-1">
                  <div className="text-sm font-medium text-zinc-900 dark:text-zinc-100">
                    {tool.display_name}
                  </div>
                  <div className="text-xs text-zinc-500 dark:text-zinc-400">{tool.description}</div>
                </div>
                <span className="text-[10px] px-1.5 py-0.5 rounded-full bg-zinc-100 dark:bg-zinc-800 text-zinc-500 dark:text-zinc-400 font-mono">
                  {tool.id}
                </span>
              </div>
              <div
                className="flex gap-1"
                role="radiogroup"
                aria-label={`${tool.display_name} scope`}
              >
                {SCOPES.map((s) => {
                  const active = scope === s.value;
                  return (
                    <button
                      key={s.value}
                      type="button"
                      role="radio"
                      aria-checked={active}
                      onClick={() => setPendingChanges((prev) => ({ ...prev, [tool.id]: s.value }))}
                      title={s.description}
                      data-testid={`tools-scope-${tool.id}-${s.value}`}
                      className={cn(
                        'h-8 px-3 rounded-md text-xs font-medium transition cursor-pointer focus:outline-none',
                        active
                          ? 'bg-zinc-900 dark:bg-zinc-100 text-zinc-50 dark:text-zinc-900'
                          : 'bg-zinc-100 dark:bg-zinc-800 text-zinc-600 dark:text-zinc-400 hover:bg-zinc-200 dark:hover:bg-zinc-700',
                      )}
                    >
                      {s.label}
                    </button>
                  );
                })}
              </div>
            </div>
          );
        })}
      </div>

      <div className="flex items-center gap-2 pt-2 border-t border-zinc-200 dark:border-zinc-800">
        <button
          type="button"
          onClick={handleReset}
          disabled={!hasChanges && permissions.length === 0}
          className="h-9 px-3 inline-flex items-center gap-1.5 text-sm text-zinc-600 dark:text-zinc-400 hover:text-zinc-900 dark:hover:text-zinc-100 hover:bg-zinc-100 dark:hover:bg-zinc-800 rounded-md transition cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed focus:outline-none"
        >
          <RotateCcw size={14} /> {t('settings.tools.resetAll', 'Reset all to defaults')}
        </button>
        <div className="flex-1" />
        {saved && (
          <span
            className="text-xs text-green-600 dark:text-green-400"
            data-testid="tools-saved-feedback"
          >
            {t('settings.sidecar.saved')}
          </span>
        )}
        <button
          type="button"
          onClick={handleSave}
          disabled={!hasChanges}
          data-testid="tools-save"
          className="h-9 px-4 inline-flex items-center gap-1.5 text-sm rounded-md bg-zinc-900 dark:bg-zinc-100 text-zinc-50 dark:text-zinc-900 hover:bg-zinc-800 dark:hover:bg-zinc-200 active:scale-[0.98] transition cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed focus:outline-none"
        >
          <Save size={14} />
          <span>{t('common.save')}</span>
        </button>
      </div>
    </div>
  );
}
