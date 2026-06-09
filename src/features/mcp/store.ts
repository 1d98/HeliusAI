import { invoke } from '@tauri-apps/api/core';
import { create } from 'zustand';

export type McpTransport = 'stdio' | 'sse' | 'http';
export type McpStatus =
  | { state: 'idle' }
  | { state: 'connecting' }
  | { state: 'connected'; tool_count: number }
  | { state: 'failed'; message: string }
  | { state: 'disabled' };

export interface McpStdioConfig {
  type: 'stdio';
  command: string;
  args: string[];
  env: Record<string, string>;
  cwd: string | null;
}
export interface McpSseConfig {
  type: 'sse';
  url: string;
  headers: Record<string, string>;
}
export type McpConfig = McpStdioConfig | McpSseConfig;

export interface McpServer {
  id: string;
  name: string;
  transport: McpTransport;
  enabled: boolean;
  config: McpConfig;
  status: McpStatus;
  created_at: number;
}

function isMcpStatus(v: unknown): v is McpStatus {
  if (typeof v !== 'object' || v === null) return false;
  const r = v as Record<string, unknown>;
  switch (r.state) {
    case 'idle':
    case 'connecting':
    case 'disabled':
      return true;
    case 'connected':
      return typeof r.tool_count === 'number';
    case 'failed':
      return typeof r.message === 'string';
    default:
      return false;
  }
}

function isMcpConfig(v: unknown): v is McpConfig {
  if (typeof v !== 'object' || v === null) return false;
  const r = v as Record<string, unknown>;
  if (r.type === 'stdio') {
    return typeof r.command === 'string' && Array.isArray(r.args);
  }
  if (r.type === 'sse') {
    return typeof r.url === 'string';
  }
  return false;
}

function normalizeServer(v: unknown): McpServer | null {
  if (typeof v !== 'object' || v === null) return null;
  const r = v as Record<string, unknown>;
  if (typeof r.id !== 'string') return null;
  if (typeof r.name !== 'string') return null;
  if (r.transport !== 'stdio' && r.transport !== 'sse' && r.transport !== 'http') return null;
  if (typeof r.enabled !== 'boolean') return null;
  if (typeof r.created_at !== 'number') return null;
  if (!isMcpConfig(r.config)) return null;
  if (!isMcpStatus(r.status)) return null;
  return {
    id: r.id,
    name: r.name,
    transport: r.transport,
    enabled: r.enabled,
    config: r.config,
    status: r.status,
    created_at: r.created_at,
  };
}

interface State {
  servers: McpServer[];
  loaded: boolean;
  load: () => Promise<void>;
  add: (name: string, transport: McpTransport, config: McpConfig) => Promise<void>;
  remove: (name: string) => Promise<void>;
  reconnect: (name: string) => Promise<void>;
  toggle: (name: string, enabled: boolean) => Promise<void>;
}

export const useMcpStore = create<State>((set, get) => ({
  servers: [],
  loaded: false,
  load: async () => {
    try {
      const list = await invoke<unknown>('list_mcp_servers');
      const normalized: McpServer[] = Array.isArray(list)
        ? list.map(normalizeServer).filter((s): s is McpServer => s !== null)
        : [];
      set({ servers: normalized, loaded: true });
    } catch (e) {
      console.error('[mcp] load failed', e);
      set({ loaded: true });
    }
  },
  add: async (name, transport, config) => {
    await invoke('add_mcp_server', { name, transport, config });
    await get().load();
  },
  remove: async (name) => {
    await invoke('remove_mcp_server', { name });
    await get().load();
  },
  reconnect: async (name) => {
    await invoke('reconnect_mcp_server', { name });
    await get().load();
  },
  toggle: async (name, enabled) => {
    await invoke('toggle_mcp_server', { name, enabled });
    await get().load();
  },
}));
