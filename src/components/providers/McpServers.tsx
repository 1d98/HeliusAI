import { Plus, RefreshCw, Server, Sparkles, Star, Trash2 } from 'lucide-react';
import { useEffect, useState } from 'react';

import { useMcpStore, type McpConfig, type McpServer, type McpTransport } from '@/features/mcp/store';
import { useT } from '@/i18n';
import { cn } from '@/lib/cn';

interface McpPreset {
  id: string;
  nameKey: string;
  descKey: string;
  transport: 'stdio' | 'sse';
  config: McpConfig;
  popular?: boolean;
}

const MCP_PRESETS: McpPreset[] = [
  {
    id: 'filesystem',
    nameKey: 'settings.mcp.preset.filesystem.name',
    descKey: 'settings.mcp.preset.filesystem.desc',
    transport: 'stdio',
    config: {
      type: 'stdio',
      command: 'npx',
      args: ['-y', '@modelcontextprotocol/server-filesystem', '/tmp'],
      env: {},
      cwd: null,
    },
    popular: true,
  },
  {
    id: 'fetch',
    nameKey: 'settings.mcp.preset.fetch.name',
    descKey: 'settings.mcp.preset.fetch.desc',
    transport: 'stdio',
    config: {
      type: 'stdio',
      command: 'uvx',
      args: ['mcp-server-fetch'],
      env: {},
      cwd: null,
    },
  },
  {
    id: 'github',
    nameKey: 'settings.mcp.preset.github.name',
    descKey: 'settings.mcp.preset.github.desc',
    transport: 'stdio',
    config: {
      type: 'stdio',
      command: 'npx',
      args: ['-y', '@modelcontextprotocol/server-github'],
      env: {},
      cwd: null,
    },
    popular: true,
  },
  {
    id: 'brave-search',
    nameKey: 'settings.mcp.preset.braveSearch.name',
    descKey: 'settings.mcp.preset.braveSearch.desc',
    transport: 'stdio',
    config: {
      type: 'stdio',
      command: 'npx',
      args: ['-y', '@modelcontextprotocol/server-brave-search'],
      env: {},
      cwd: null,
    },
  },
  {
    id: 'typeui-sh-docs',
    nameKey: 'settings.mcp.preset.typeuiShDocs.name',
    descKey: 'settings.mcp.preset.typeuiShDocs.desc',
    transport: 'sse',
    config: {
      type: 'sse',
      url: 'https://mcpservers.org/servers/www-typeui-sh-docs-mcp-server',
      headers: {},
    },
  },
  {
    id: 'custom',
    nameKey: 'settings.mcp.preset.custom.name',
    descKey: 'settings.mcp.preset.custom.desc',
    transport: 'stdio',
    config: {
      type: 'stdio',
      command: 'npx',
      args: ['-y', '@your/mcp-server'],
      env: {},
      cwd: null,
    },
  },
];

function StatusDot({ status }: { status: McpServer['status'] }) {
  const t = useT();
  const colour = (() => {
    switch (status.state) {
      case 'connected':
        return 'bg-green-500';
      case 'connecting':
        return 'bg-yellow-500 animate-pulse';
      case 'failed':
        return 'bg-red-500';
      case 'disabled':
        return 'bg-zinc-400';
      case 'idle':
      default:
        return 'bg-zinc-400';
    }
  })();
  const label = (() => {
    if (status.state === 'connected') {
      return t('settings.mcp.status.connectedWithTools', { count: status.tool_count });
    }
    if (status.state === 'failed') {
      return t('settings.mcp.status.failedWithMessage', { message: status.message });
    }
    return t(`settings.mcp.status.${status.state}`);
  })();
  return (
    <span
      className="inline-flex items-center gap-1.5 text-[10px] text-zinc-500 dark:text-zinc-400"
      data-testid={`mcp-status-${status.state}`}
    >
      <span className={cn('w-2 h-2 rounded-full', colour)} aria-hidden />
      {label}
    </span>
  );
}

function configSummary(c: McpConfig): string {
  if (c.type === 'stdio') {
    return `${c.command} ${c.args.join(' ')}`.trim();
  }
  return c.url;
}

interface RowProps {
  server: McpServer;
  onRemove: (name: string) => void;
  onReconnect: (name: string) => void;
  onToggle: (name: string, enabled: boolean) => void;
}

function McpServerRow({ server, onRemove, onReconnect, onToggle }: RowProps) {
  const t = useT();
  return (
    <div
      className="p-3 rounded-md border border-zinc-200 dark:border-zinc-800 bg-white dark:bg-zinc-900"
      data-testid={`mcp-row-${server.name}`}
    >
      <div className="flex items-center gap-2 mb-2">
        <Server size={16} className="text-zinc-500 dark:text-zinc-400" />
        <div className="flex-1 min-w-0">
          <div className="text-sm font-medium text-zinc-900 dark:text-zinc-100 truncate">
            {server.name}
          </div>
          <div className="text-xs text-zinc-500 dark:text-zinc-400 truncate font-mono">
            {server.transport} · {configSummary(server.config)}
          </div>
        </div>
        <StatusDot status={server.status} />
      </div>
      <div className="flex items-center gap-1">
        <label className="flex items-center gap-1.5 text-xs text-zinc-600 dark:text-zinc-400 cursor-pointer select-none">
          <input
            type="checkbox"
            checked={server.enabled}
            onChange={(e) => onToggle(server.name, e.target.checked)}
            data-testid={`mcp-toggle-${server.name}`}
            className="h-3.5 w-3.5 rounded border-zinc-300 dark:border-zinc-700 text-zinc-900 dark:text-zinc-100 focus:ring-2 focus:ring-zinc-300 dark:focus:ring-zinc-700 cursor-pointer"
          />
          {t('settings.mcp.enabled')}
        </label>
        <div className="flex-1" />
        <button
          type="button"
          onClick={() => onReconnect(server.name)}
          data-testid={`mcp-reconnect-${server.name}`}
          className="h-8 px-2.5 inline-flex items-center gap-1 text-xs text-zinc-600 dark:text-zinc-400 hover:text-zinc-900 dark:hover:text-zinc-100 hover:bg-zinc-100 dark:hover:bg-zinc-800 rounded-md transition cursor-pointer focus:outline-none"
        >
          <RefreshCw size={12} /> {t('settings.mcp.reconnect')}
        </button>
        <button
          type="button"
          onClick={() => onRemove(server.name)}
          data-testid={`mcp-remove-${server.name}`}
          className="h-8 px-2.5 inline-flex items-center gap-1 text-xs text-red-600 dark:text-red-400 hover:bg-red-50 dark:hover:bg-red-950/30 rounded-md transition cursor-pointer focus:outline-none"
        >
          <Trash2 size={12} /> {t('settings.mcp.remove')}
        </button>
      </div>
    </div>
  );
}

const inputCls =
  'w-full h-9 px-2.5 text-sm rounded-md border border-zinc-200 dark:border-zinc-800 bg-white dark:bg-zinc-950 text-zinc-900 dark:text-zinc-100 focus:outline-none focus:ring-2 focus:ring-zinc-300 dark:focus:ring-zinc-700 focus:border-transparent transition';

interface AddProps {
  onAdd: (name: string, transport: McpTransport, config: McpConfig) => Promise<void>;
  onCancel: () => void;
}

function AddServerForm({ onAdd, onCancel }: AddProps) {
  const t = useT();
  const [name, setName] = useState('');
  const [transport, setTransport] = useState<McpTransport>('stdio');
  const [command, setCommand] = useState('npx');
  const [args, setArgs] = useState('-y @modelcontextprotocol/server-filesystem /tmp');
  const [url, setUrl] = useState('http://localhost:8080/sse');
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const handleSubmit = async () => {
    setError(null);
    if (!name.trim()) {
      setError(t('settings.mcp.addForm.nameRequired'));
      return;
    }
    let config: McpConfig;
    if (transport === 'stdio') {
      config = {
        type: 'stdio',
        command: command.trim(),
        args: args
          .trim()
          .split(/\s+/)
          .filter(Boolean),
        env: {},
        cwd: null,
      };
    } else {
      const sseUrl = url.trim();
      if (!sseUrl.startsWith('http://') && !sseUrl.startsWith('https://')) {
        setError(t('settings.mcp.addForm.sseUrlBadProtocol'));
        return;
      }
      // Use the URL exactly as provided — don't auto-append /sse.
      // Different MCP servers use different endpoints (/sse,
      // /messages, /mcp, or arbitrary). If connection fails,
      // the user can reconfigure.
      config = { type: 'sse', url: sseUrl, headers: {} };
    }
    setBusy(true);
    try {
      await onAdd(name.trim(), transport, config);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
      setBusy(false);
      return;
    }
    setBusy(false);
  };

  return (
    <div
      className="p-3 rounded-md border border-zinc-200 dark:border-zinc-800 bg-white dark:bg-zinc-900 space-y-2"
      data-testid="mcp-add-form"
    >
      <div>
        <label className="text-xs font-medium text-zinc-700 dark:text-zinc-300 block mb-1">
          {t('settings.mcp.addForm.name')}
        </label>
        <input
          type="text"
          value={name}
          onChange={(e) => setName(e.target.value)}
          placeholder={t('settings.mcp.addForm.namePlaceholder')}
          data-testid="mcp-add-name"
          className={inputCls}
        />
      </div>
      <div>
        <label className="text-xs font-medium text-zinc-700 dark:text-zinc-300 block mb-1">
          {t('settings.mcp.addForm.transport')}
        </label>
        <select
          value={transport}
          onChange={(e) => setTransport(e.target.value as McpTransport)}
          data-testid="mcp-add-transport"
          className={inputCls}
        >
          <option value="stdio">{t('settings.mcp.addForm.transportStdio')}</option>
          <option value="sse">{t('settings.mcp.addForm.transportSse')}</option>
        </select>
      </div>
      {transport === 'stdio' ? (
        <>
          <div>
            <label className="text-xs font-medium text-zinc-700 dark:text-zinc-300 block mb-1">
              {t('settings.mcp.addForm.command')}
            </label>
            <input
              type="text"
              value={command}
              onChange={(e) => setCommand(e.target.value)}
              placeholder={t('settings.mcp.addForm.commandPlaceholder')}
              data-testid="mcp-add-command"
              className={cn(inputCls, 'font-mono')}
            />
          </div>
          <div>
            <label className="text-xs font-medium text-zinc-700 dark:text-zinc-300 block mb-1">
              {t('settings.mcp.addForm.args')}
            </label>
            <input
              type="text"
              value={args}
              onChange={(e) => setArgs(e.target.value)}
              placeholder={t('settings.mcp.addForm.argsPlaceholder')}
              data-testid="mcp-add-args"
              className={cn(inputCls, 'font-mono')}
            />
          </div>
        </>
      ) : (
        <div>
          <label className="text-xs font-medium text-zinc-700 dark:text-zinc-300 block mb-1">
            {t('settings.mcp.addForm.sseUrl')}
          </label>
          <input
            type="text"
            value={url}
            onChange={(e) => setUrl(e.target.value)}
            placeholder={t('settings.mcp.addForm.sseUrlPlaceholder')}
            data-testid="mcp-add-url"
            className={cn(inputCls, 'font-mono')}
          />
        </div>
      )}
      {error && (
        <p className="text-xs text-red-600 dark:text-red-400" data-testid="mcp-add-error">
          {error}
        </p>
      )}
      <div className="flex gap-2 pt-1">
        <button
          type="button"
          onClick={handleSubmit}
          disabled={busy}
          data-testid="mcp-add-submit"
          className="h-9 px-4 inline-flex items-center text-sm rounded-md bg-zinc-900 dark:bg-zinc-100 text-zinc-50 dark:text-zinc-900 hover:bg-zinc-800 dark:hover:bg-zinc-200 active:scale-[0.98] transition cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed focus:outline-none"
        >
          {busy ? t('settings.mcp.addForm.adding') : t('settings.mcp.addForm.add')}
        </button>
        <button
          type="button"
          onClick={onCancel}
          disabled={busy}
          data-testid="mcp-add-cancel"
          className="h-9 px-3 inline-flex items-center text-sm text-zinc-600 dark:text-zinc-400 hover:text-zinc-900 dark:hover:text-zinc-100 hover:bg-zinc-100 dark:hover:bg-zinc-800 rounded-md transition cursor-pointer focus:outline-none"
        >
          {t('settings.mcp.addForm.cancel')}
        </button>
      </div>
    </div>
  );
}

export function McpServers() {
  const t = useT();
  const { servers, loaded, load, add, remove, reconnect, toggle } = useMcpStore();
  const [showAdd, setShowAdd] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    void load();
  }, [load]);

  if (!loaded) {
    return (
      <div
        className="text-sm text-zinc-500 dark:text-zinc-400"
        data-testid="mcp-loading"
      >
        {t('common.loading')}
      </div>
    );
  }

  return (
    <div className="space-y-3" data-testid="mcp-servers">
      <div
        className="p-3 rounded-md bg-blue-50 dark:bg-blue-950/30 border border-blue-200 dark:border-blue-900 text-xs text-blue-700 dark:text-blue-300"
        data-testid="mcp-intro"
      >
        {t('settings.mcp.intro')}
      </div>

      <div className="space-y-2">
        {servers.length === 0 && (
          <div
            className="p-8 text-center text-sm text-zinc-500 dark:text-zinc-400"
            data-testid="mcp-empty"
            dangerouslySetInnerHTML={{
              __html: t('settings.mcp.empty').replace(
                /\+ Add server/g,
                `<strong>+ ${t('settings.mcp.addServer')}</strong>`,
              ),
            }}
          />
        )}
        {servers.map((s) => (
          <McpServerRow
            key={s.id}
            server={s}
            onRemove={remove}
            onReconnect={reconnect}
            onToggle={toggle}
          />
        ))}
      </div>

      <div className="pt-2 border-t border-zinc-200 dark:border-zinc-800">
        {!showAdd ? (
          <button
            type="button"
            onClick={() => setShowAdd(true)}
            data-testid="mcp-add"
            className="h-9 px-3 inline-flex items-center gap-1.5 text-sm rounded-md border border-dashed border-zinc-300 dark:border-zinc-700 text-zinc-700 dark:text-zinc-300 hover:bg-zinc-100 dark:hover:bg-zinc-800 transition cursor-pointer focus:outline-none"
          >
            <Plus size={14} /> {t('settings.mcp.addServer')}
          </button>
        ) : (
          <div className="space-y-3">
            <div className="p-3 rounded-md border border-zinc-200 dark:border-zinc-800 bg-white dark:bg-zinc-900 space-y-2">
              <div className="flex items-center gap-1.5 text-xs font-medium text-zinc-700 dark:text-zinc-300">
                <Sparkles size={12} className="text-amber-500" />
                <span>{t('settings.mcp.presets.title')}</span>
              </div>
              <div className="grid grid-cols-2 gap-1.5">
                {MCP_PRESETS.map((preset) => {
                  const taken = servers.some((s) => s.name === preset.id);
                  return (
                    <button
                      key={preset.id}
                      type="button"
                      onClick={async () => {
                        setBusy(true);
                        setError(null);
                        try {
                          await add(preset.id, preset.transport, preset.config);
                          setShowAdd(false);
                        } catch (e) {
                          setError(e instanceof Error ? e.message : String(e));
                        } finally {
                          setBusy(false);
                        }
                      }}
                      disabled={busy || taken}
                      data-testid={`mcp-preset-${preset.id}`}
                      className="flex items-start gap-2 p-2 rounded-md border border-zinc-200 dark:border-zinc-800 hover:bg-zinc-50 dark:hover:bg-zinc-800 transition cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed text-left focus:outline-none focus:ring-2 focus:ring-zinc-300 dark:focus:ring-zinc-700"
                    >
                      <div className="flex-1 min-w-0">
                        <div className="flex items-center gap-1.5 text-sm font-medium text-zinc-900 dark:text-zinc-100">
                          {preset.popular && (
                            <Star size={10} className="fill-amber-400 text-amber-400" />
                          )}
                          <span className="truncate">{t(preset.nameKey, preset.id)}</span>
                        </div>
                        <div className="text-[10px] text-zinc-500 dark:text-zinc-400 line-clamp-2">
                          {t(preset.descKey)}
                        </div>
                      </div>
                    </button>
                  );
                })}
              </div>
              {error && (
                <p
                  className="text-xs text-red-600 dark:text-red-400"
                  data-testid="mcp-preset-error"
                >
                  {error}
                </p>
              )}
            </div>
            <div className="text-xs text-zinc-500 dark:text-zinc-400 text-center">
              {t('settings.mcp.presets.orManual')}
            </div>
            <AddServerForm
              onAdd={async (name, transport, config) => {
                await add(name, transport, config);
                setShowAdd(false);
              }}
              onCancel={() => setShowAdd(false)}
            />
          </div>
        )}
      </div>
    </div>
  );
}
