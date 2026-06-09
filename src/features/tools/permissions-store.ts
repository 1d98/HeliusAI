import { invoke } from '@tauri-apps/api/core';
import { create } from 'zustand';

export type PermissionScope = 'always' | 'ask' | 'deny';

export interface ToolPermission {
  tool_id: string;
  scope: PermissionScope;
  constraints: Record<string, unknown> | null;
}

interface State {
  permissions: ToolPermission[];
  loaded: boolean;
  load: () => Promise<void>;
  set: (
    tool_id: string,
    scope: PermissionScope,
    constraints?: Record<string, unknown>,
  ) => Promise<void>;
  remove: (tool_id: string) => Promise<void>;
  resetAll: () => Promise<void>;
}

function isScope(s: unknown): s is PermissionScope {
  return s === 'always' || s === 'ask' || s === 'deny';
}

function normalizeConstraint(c: unknown): Record<string, unknown> | null {
  if (c === null || c === undefined) return null;
  if (typeof c !== 'object') return null;
  if (Array.isArray(c)) return null;
  return c as Record<string, unknown>;
}

function normalizeRow(row: unknown): ToolPermission | null {
  if (typeof row !== 'object' || row === null) return null;
  const r = row as Record<string, unknown>;
  if (typeof r.tool_id !== 'string') return null;
  if (!isScope(r.scope)) return null;
  return {
    tool_id: r.tool_id,
    scope: r.scope,
    constraints: normalizeConstraint(r.constraints),
  };
}

export const usePermissionsStore = create<State>((set, get) => ({
  permissions: [],
  loaded: false,
  load: async () => {
    try {
      const list = await invoke<unknown>('list_tool_permissions');
      const normalized: ToolPermission[] = Array.isArray(list)
        ? list.map(normalizeRow).filter((p): p is ToolPermission => p !== null)
        : [];
      set({ permissions: normalized, loaded: true });
    } catch (e) {
      console.error('[permissions] load failed', e);
      set({ loaded: true });
    }
  },
  set: async (tool_id, scope, constraints) => {
    await invoke('set_tool_permission', {
      toolId: tool_id,
      scope,
      constraints: constraints ?? null,
    });
    await get().load();
  },
  remove: async (tool_id) => {
    await invoke('delete_tool_permission', { toolId: tool_id });
    await get().load();
  },
  resetAll: async () => {
    await invoke('reset_tool_permissions');
    await get().load();
  },
}));
