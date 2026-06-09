import { invoke } from '@tauri-apps/api/core';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
}));

import SettingsRoute from './settings';

import { DEFAULT_SIDECAR_SETTINGS, useSidecarSettings } from '@/features/sidecar/settings-store';

describe('SettingsRoute', () => {
  beforeEach(() => {
    useSidecarSettings.setState({
      settings: { ...DEFAULT_SIDECAR_SETTINGS },
      loaded: false,
    });
    vi.mocked(invoke).mockReset();
  });

  afterEach(() => {
    cleanup();
    vi.restoreAllMocks();
    document.title = '';
  });

  test('renders with default llama.cpp tab', () => {
    render(<SettingsRoute />);
    expect(screen.getByTestId('settings-route')).toBeInTheDocument();
    const llamacppTab = screen.getByTestId('settings-tab-llamacpp');
    expect(llamacppTab.getAttribute('aria-selected')).toBe('true');
  });

  test('sets document.title to "Settings — HeliusAI"', () => {
    render(<SettingsRoute />);
    expect(document.title).toBe('Settings — HeliusAI');
  });

  test('tab switching works', async () => {
    vi.mocked(invoke).mockResolvedValueOnce(null);
    render(<SettingsRoute />);

    const ollamaTab = screen.getByTestId('settings-tab-ollama');
    expect(ollamaTab.getAttribute('aria-selected')).toBe('false');
    fireEvent.click(ollamaTab);
    expect(ollamaTab.getAttribute('aria-selected')).toBe('true');

    const llamacppTab = screen.getByTestId('settings-tab-llamacpp');
    expect(llamacppTab.getAttribute('aria-selected')).toBe('false');

    // Switch back
    fireEvent.click(llamacppTab);
    await waitFor(() => {
      expect(llamacppTab.getAttribute('aria-selected')).toBe('true');
    });
  });

  test('renders both tab labels', () => {
    render(<SettingsRoute />);
    expect(screen.getByTestId('settings-tab-llamacpp')).toHaveTextContent('llama.cpp');
    expect(screen.getByTestId('settings-tab-ollama')).toHaveTextContent('Ollama');
  });

  test('MCP tab is present and switches to McpServers panel', async () => {
    vi.mocked(invoke).mockResolvedValueOnce([]);
    render(<SettingsRoute />);

    const mcpTab = screen.getByTestId('settings-tab-mcp');
    expect(mcpTab).toHaveTextContent('MCP');
    expect(mcpTab.getAttribute('aria-selected')).toBe('false');

    fireEvent.click(mcpTab);
    expect(mcpTab.getAttribute('aria-selected')).toBe('true');

    // The MCP panel loads the server list and renders its header.
    await waitFor(() => {
      expect(screen.getByTestId('mcp-servers')).toBeInTheDocument();
    });
  });
});
