import { invoke } from '@tauri-apps/api/core';
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
}));

import { usePermissionsStore } from './permissions-store';

describe('usePermissionsStore', () => {
  beforeEach(() => {
    usePermissionsStore.setState({ permissions: [], loaded: false });
    vi.mocked(invoke).mockReset();
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  test('load fetches permissions and marks loaded', async () => {
    vi.mocked(invoke).mockResolvedValueOnce([
      { tool_id: 'read_file', scope: 'always', constraints: null },
      { tool_id: 'search_files', scope: 'deny', constraints: { max_depth: 3 } },
    ]);

    await usePermissionsStore.getState().load();

    const s = usePermissionsStore.getState();
    expect(s.loaded).toBe(true);
    expect(s.permissions).toHaveLength(2);
    expect(s.permissions[0]?.tool_id).toBe('read_file');
    expect(s.permissions[0]?.scope).toBe('always');
    expect(s.permissions[1]?.constraints).toEqual({ max_depth: 3 });
    expect(invoke).toHaveBeenCalledWith('list_tool_permissions');
  });

  test('load sets loaded=true even when invoke rejects', async () => {
    const errorSpy = vi.spyOn(console, 'error').mockImplementation(() => {});
    vi.mocked(invoke).mockRejectedValueOnce(new Error('boom'));

    await usePermissionsStore.getState().load();

    const s = usePermissionsStore.getState();
    expect(s.loaded).toBe(true);
    expect(s.permissions).toEqual([]);
    expect(errorSpy).toHaveBeenCalled();
  });

  test('load drops rows with invalid scope', async () => {
    vi.mocked(invoke).mockResolvedValueOnce([
      { tool_id: 'good', scope: 'ask', constraints: null },
      { tool_id: 'bad', scope: 'maybe', constraints: null },
    ]);

    await usePermissionsStore.getState().load();

    expect(usePermissionsStore.getState().permissions).toHaveLength(1);
    expect(usePermissionsStore.getState().permissions[0]?.tool_id).toBe('good');
  });

  test('set invokes set_tool_permission and reloads', async () => {
    vi.mocked(invoke)
      .mockResolvedValueOnce(undefined)
      .mockResolvedValueOnce([{ tool_id: 'read_file', scope: 'always', constraints: null }]);

    await usePermissionsStore.getState().set('read_file', 'always');

    expect(invoke).toHaveBeenCalledWith('set_tool_permission', {
      toolId: 'read_file',
      scope: 'always',
      constraints: null,
    });
    expect(usePermissionsStore.getState().permissions).toHaveLength(1);
  });

  test('remove invokes delete_tool_permission and reloads', async () => {
    usePermissionsStore.setState({
      permissions: [{ tool_id: 'datetime', scope: 'deny', constraints: null }],
      loaded: true,
    });
    vi.mocked(invoke)
      .mockResolvedValueOnce(undefined)
      .mockResolvedValueOnce([]);

    await usePermissionsStore.getState().remove('datetime');

    expect(invoke).toHaveBeenCalledWith('delete_tool_permission', { toolId: 'datetime' });
    expect(usePermissionsStore.getState().permissions).toEqual([]);
  });

  test('resetAll invokes reset_tool_permissions and reloads', async () => {
    usePermissionsStore.setState({
      permissions: [{ tool_id: 'read_file', scope: 'always', constraints: null }],
      loaded: true,
    });
    vi.mocked(invoke)
      .mockResolvedValueOnce(undefined)
      .mockResolvedValueOnce([]);

    await usePermissionsStore.getState().resetAll();

    expect(invoke).toHaveBeenCalledWith('reset_tool_permissions');
    expect(usePermissionsStore.getState().permissions).toEqual([]);
  });
});
