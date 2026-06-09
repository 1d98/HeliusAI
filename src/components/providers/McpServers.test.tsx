import { invoke } from '@tauri-apps/api/core';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
}));

import { McpServers } from './McpServers';

import { useMcpStore } from '@/features/mcp/store';

function serverFixture(over: Partial<{ name: string; status: unknown }> = {}) {
  return {
    id: 'srv-1',
    name: over.name ?? 'github',
    transport: 'stdio' as const,
    enabled: true,
    config: {
      type: 'stdio' as const,
      command: 'npx',
      args: ['-y', '@mcp/server'],
      env: {},
      cwd: null,
    },
    status: over.status ?? { state: 'connected' as const, tool_count: 3 },
    created_at: 0,
  };
}

describe('McpServers', () => {
  beforeEach(() => {
    useMcpStore.setState({ servers: [], loaded: false });
    vi.mocked(invoke).mockReset();
  });

  afterEach(() => {
    cleanup();
    vi.restoreAllMocks();
  });

  test('shows loading state, then renders empty message when no servers', async () => {
    vi.mocked(invoke).mockResolvedValueOnce([]);

    render(<McpServers />);
    expect(screen.getByTestId('mcp-loading')).toBeInTheDocument();

    await waitFor(() => {
      expect(screen.getByTestId('mcp-servers')).toBeInTheDocument();
    });
    expect(screen.getByTestId('mcp-empty')).toBeInTheDocument();
  });

  test('renders a row per server with status, name, transport', async () => {
    vi.mocked(invoke).mockResolvedValueOnce([serverFixture()]);

    render(<McpServers />);
    await waitFor(() => screen.getByTestId('mcp-row-github'));

    expect(screen.getByTestId('mcp-row-github')).toBeInTheDocument();
    expect(screen.getByTestId('mcp-status-connected')).toBeInTheDocument();
    expect(screen.getByTestId('mcp-row-github')).toHaveTextContent('github');
  });

  test('Add server form submits a new server and closes', async () => {
    vi.mocked(invoke)
      .mockResolvedValueOnce([]) // initial load
      .mockResolvedValueOnce(serverFixture()) // add_mcp_server response (re-load)
      .mockResolvedValueOnce([serverFixture()]); // post-add reload

    render(<McpServers />);
    await waitFor(() => screen.getByTestId('mcp-servers'));

    fireEvent.click(screen.getByTestId('mcp-add'));
    expect(screen.getByTestId('mcp-add-form')).toBeInTheDocument();

    fireEvent.change(screen.getByTestId('mcp-add-name'), {
      target: { value: 'github' },
    });
    fireEvent.change(screen.getByTestId('mcp-add-command'), {
      target: { value: 'npx' },
    });
    fireEvent.change(screen.getByTestId('mcp-add-args'), {
      target: { value: '-y @mcp/server' },
    });
    fireEvent.click(screen.getByTestId('mcp-add-submit'));

    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith(
        'add_mcp_server',
        expect.objectContaining({
          name: 'github',
          transport: 'stdio',
          config: expect.objectContaining({
            type: 'stdio',
            command: 'npx',
            args: ['-y', '@mcp/server'],
          }),
        }),
      );
    });
  });

  test('Remove button invokes remove_mcp_server', async () => {
    vi.mocked(invoke)
      .mockResolvedValueOnce([serverFixture()]) // load
      .mockResolvedValueOnce(undefined) // remove
      .mockResolvedValueOnce([]); // reload

    render(<McpServers />);
    await waitFor(() => screen.getByTestId('mcp-row-github'));

    fireEvent.click(screen.getByTestId('mcp-remove-github'));
    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith('remove_mcp_server', { name: 'github' });
    });
  });

  test('Reconnect button invokes reconnect_mcp_server', async () => {
    vi.mocked(invoke)
      .mockResolvedValueOnce([serverFixture()])
      .mockResolvedValueOnce(undefined)
      .mockResolvedValueOnce([serverFixture()]);

    render(<McpServers />);
    await waitFor(() => screen.getByTestId('mcp-row-github'));

    fireEvent.click(screen.getByTestId('mcp-reconnect-github'));
    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith('reconnect_mcp_server', { name: 'github' });
    });
  });

  test('Toggle checkbox invokes toggle_mcp_server with enabled flag', async () => {
    vi.mocked(invoke)
      .mockResolvedValueOnce([serverFixture()])
      .mockResolvedValueOnce(undefined)
      .mockResolvedValueOnce([serverFixture()]);

    render(<McpServers />);
    await waitFor(() => screen.getByTestId('mcp-row-github'));

    const checkbox = screen.getByTestId('mcp-toggle-github') as HTMLInputElement;
    expect(checkbox.checked).toBe(true);
    fireEvent.click(checkbox);

    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith('toggle_mcp_server', {
        name: 'github',
        enabled: false,
      });
    });
  });

  test('renders preset buttons when add form is open', async () => {
    vi.mocked(invoke).mockResolvedValueOnce([]);

    render(<McpServers />);
    await waitFor(() => screen.getByTestId('mcp-servers'));

    fireEvent.click(screen.getByTestId('mcp-add'));

    expect(screen.getByTestId('mcp-preset-filesystem')).toBeInTheDocument();
    expect(screen.getByTestId('mcp-preset-github')).toBeInTheDocument();
    expect(screen.getByTestId('mcp-preset-brave-search')).toBeInTheDocument();
    expect(screen.getByTestId('mcp-preset-typeui-sh-docs')).toBeInTheDocument();
  });

  test('clicking preset calls add with preset config', async () => {
    vi.mocked(invoke)
      .mockResolvedValueOnce([]) // initial load
      .mockResolvedValueOnce(serverFixture({ name: 'filesystem' })) // add response
      .mockResolvedValueOnce([serverFixture({ name: 'filesystem' })]); // reload

    render(<McpServers />);
    await waitFor(() => screen.getByTestId('mcp-servers'));

    fireEvent.click(screen.getByTestId('mcp-add'));
    fireEvent.click(screen.getByTestId('mcp-preset-filesystem'));

    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith(
        'add_mcp_server',
        expect.objectContaining({
          name: 'filesystem',
          transport: 'stdio',
          config: expect.objectContaining({ type: 'stdio', command: 'npx' }),
        }),
      );
    });
  });

  test('preset is disabled when a server with same name exists', async () => {
    vi.mocked(invoke).mockResolvedValueOnce([serverFixture({ name: 'github' })]);

    render(<McpServers />);
    await waitFor(() => screen.getByTestId('mcp-row-github'));

    fireEvent.click(screen.getByTestId('mcp-add'));

    const presetBtn = screen.getByTestId('mcp-preset-github') as HTMLButtonElement;
    expect(presetBtn.disabled).toBe(true);
  });

  test('SSE URL is used as-is (no auto-append)', async () => {
    vi.mocked(invoke)
      .mockResolvedValueOnce([]) // initial load
      .mockResolvedValueOnce(undefined) // add
      .mockResolvedValueOnce([]); // reload

    render(<McpServers />);
    await waitFor(() => screen.getByTestId('mcp-servers'));

    fireEvent.click(screen.getByTestId('mcp-add'));
    fireEvent.change(screen.getByTestId('mcp-add-name'), {
      target: { value: 'my-sse' },
    });
    fireEvent.change(screen.getByTestId('mcp-add-transport'), {
      target: { value: 'sse' },
    });
    fireEvent.change(screen.getByTestId('mcp-add-url'), {
      target: { value: 'https://example.com/any-path' },
    });
    fireEvent.click(screen.getByTestId('mcp-add-submit'));

    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith(
        'add_mcp_server',
        expect.objectContaining({
          name: 'my-sse',
          transport: 'sse',
          config: expect.objectContaining({
            type: 'sse',
            url: 'https://example.com/any-path',
          }),
        }),
      );
    });
  });

  test('SSE URL with custom endpoint is preserved as-is', async () => {
    vi.mocked(invoke)
      .mockResolvedValueOnce([])
      .mockResolvedValueOnce(undefined)
      .mockResolvedValueOnce([]);

    render(<McpServers />);
    await waitFor(() => screen.getByTestId('mcp-servers'));

    fireEvent.click(screen.getByTestId('mcp-add'));
    fireEvent.change(screen.getByTestId('mcp-add-name'), {
      target: { value: 'explicit-sse' },
    });
    fireEvent.change(screen.getByTestId('mcp-add-transport'), {
      target: { value: 'sse' },
    });
    fireEvent.change(screen.getByTestId('mcp-add-url'), {
      target: { value: 'https://example.com/sse' },
    });
    fireEvent.click(screen.getByTestId('mcp-add-submit'));

    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith(
        'add_mcp_server',
        expect.objectContaining({
          config: expect.objectContaining({
            type: 'sse',
            url: 'https://example.com/sse',
          }),
        }),
      );
    });
  });

  test('SSE URL without http(s) prefix shows error', async () => {
    vi.mocked(invoke).mockResolvedValueOnce([]);

    render(<McpServers />);
    await waitFor(() => screen.getByTestId('mcp-servers'));

    fireEvent.click(screen.getByTestId('mcp-add'));
    fireEvent.change(screen.getByTestId('mcp-add-name'), {
      target: { value: 'bad-url' },
    });
    fireEvent.change(screen.getByTestId('mcp-add-transport'), {
      target: { value: 'sse' },
    });
    fireEvent.change(screen.getByTestId('mcp-add-url'), {
      target: { value: 'ftp://example.com/sse' },
    });
    fireEvent.click(screen.getByTestId('mcp-add-submit'));

    expect(await screen.findByTestId('mcp-add-error')).toHaveTextContent(
      'SSE URL must start with http:// or https://',
    );
    expect(invoke).not.toHaveBeenCalledWith('add_mcp_server', expect.anything());
  });
});
