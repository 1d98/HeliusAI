import { invoke } from '@tauri-apps/api/core';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
}));

import { ToolsPermissions } from './ToolsPermissions';

import { usePermissionsStore } from '@/features/tools/permissions-store';

describe('ToolsPermissions', () => {
  beforeEach(() => {
    usePermissionsStore.setState({ permissions: [], loaded: false });
    vi.mocked(invoke).mockReset();
  });

  afterEach(() => {
    cleanup();
    vi.restoreAllMocks();
  });

  test('shows loading state, then renders 14 tool rows with default scope Ask', async () => {
    vi.mocked(invoke).mockResolvedValueOnce([]);

    render(<ToolsPermissions />);
    expect(screen.getByTestId('tools-loading')).toBeInTheDocument();

    await waitFor(() => {
      expect(screen.getByTestId('tools-permissions')).toBeInTheDocument();
    });

    for (const id of [
      'read_file',
      'write_file',
      'list_directory',
      'create_directory',
      'delete_file',
      'move_file',
      'copy_file',
      'search_files',
      'find_files',
      'file_info',
      'shell',
      'http_fetch',
      'web_search',
      'datetime',
    ]) {
      expect(screen.getByTestId(`tools-row-${id}`)).toBeInTheDocument();
    }

    // "Ask" must be the default-active scope for read_file when no
    // permission has been persisted yet.
    const askBtn = screen.getByTestId('tools-scope-read_file-ask');
    expect(askBtn.getAttribute('aria-checked')).toBe('true');
  });

  test('clicking a scope updates the active radio but does NOT persist until Save', async () => {
    vi.mocked(invoke).mockResolvedValueOnce([]);

    render(<ToolsPermissions />);
    await waitFor(() => screen.getByTestId('tools-permissions'));

    const alwaysBtn = screen.getByTestId('tools-scope-read_file-always');
    expect(alwaysBtn.getAttribute('aria-checked')).toBe('false');

    fireEvent.click(alwaysBtn);
    expect(alwaysBtn.getAttribute('aria-checked')).toBe('true');

    // Save button is now enabled; click it and assert persistence.
    const saveBtn = screen.getByTestId('tools-save');
    expect(saveBtn).not.toBeDisabled();
    vi.mocked(invoke)
      .mockResolvedValueOnce(undefined) // set_tool_permission
      .mockResolvedValueOnce([{ tool_id: 'read_file', scope: 'always', constraints: null }]); // list reload
    fireEvent.click(saveBtn);

    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith('set_tool_permission', {
        toolId: 'read_file',
        scope: 'always',
        constraints: null,
      });
    });
    await waitFor(() => {
      expect(screen.getByTestId('tools-saved-feedback')).toBeInTheDocument();
    });
  });

  test('reflects persisted scope from the store', async () => {
    usePermissionsStore.setState({
      permissions: [{ tool_id: 'search_files', scope: 'deny', constraints: null }],
      loaded: true,
    });
    vi.mocked(invoke).mockResolvedValueOnce([
      { tool_id: 'search_files', scope: 'deny', constraints: null },
    ]);

    render(<ToolsPermissions />);

    await waitFor(() => {
      const deny = screen.getByTestId('tools-scope-search_files-deny');
      expect(deny.getAttribute('aria-checked')).toBe('true');
    });
  });

  test('Reset all invokes reset_tool_permissions and clears pending changes', async () => {
    vi.mocked(invoke).mockResolvedValueOnce([]);

    render(<ToolsPermissions />);
    await waitFor(() => screen.getByTestId('tools-permissions'));

    // Make a pending change first.
    fireEvent.click(screen.getByTestId('tools-scope-read_file-deny'));
    expect(screen.getByTestId('tools-save')).not.toBeDisabled();

    vi.mocked(invoke)
      .mockResolvedValueOnce(undefined) // reset_tool_permissions
      .mockResolvedValueOnce([]); // list reload after reset

    const resetBtn = screen.getByRole('button', { name: /Reset all to defaults/i });
    fireEvent.click(resetBtn);

    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith('reset_tool_permissions');
    });
    // Pending changes cleared → Save button disabled.
    await waitFor(() => {
      expect(screen.getByTestId('tools-save')).toBeDisabled();
    });
  });
});
