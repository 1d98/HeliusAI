import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';

import { AppHeader } from './AppHeader';
import { useSidebarVisibility } from './sidebar-visible-store';

import type { LocalModel } from '@/features/models/api';
import type { ReactNode } from 'react';

import { useModelsStore } from '@/features/models/store';
import { useProvidersStore } from '@/features/providers/store';
import { useSettingsStore } from '@/features/system/settings-store';

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
}));

vi.mock('@tauri-apps/api/event', () => ({
  listen: vi.fn(),
}));

type Listener = (e: { payload: unknown }) => void;
let sidecarListener: Listener | undefined;
let sidecarListenerPromise: Promise<() => void> | undefined;
let resolveSidecarListener: ((u: () => void) => void) | undefined;

function makeWrapper() {
  const qc = new QueryClient({
    defaultOptions: { queries: { retry: 0, refetchOnWindowFocus: false } },
  });
  return function Wrapper({ children }: { children: ReactNode }) {
    return <QueryClientProvider client={qc}>{children}</QueryClientProvider>;
  };
}

const FAKE_PROVIDERS = [
  {
    id: 'llamacpp-local',
    kind: 'llamacpp',
    name: 'Local',
    models: [],
    capabilities: { tools: true, vision: false, json_mode: true, parallel_tool_calls: true },
  },
  {
    id: 'ollama-local',
    kind: 'ollama',
    name: 'Ollama',
    models: [],
    capabilities: { tools: true, vision: false, json_mode: true, parallel_tool_calls: true },
  },
];

const FAKE_LOCAL_MODELS: LocalModel[] = [
  {
    id: 'm1',
    provider_id: 'llamacpp-local',
    display_name: 'Model 1',
    family: null,
    hf_repo: null,
    hf_file: null,
    path: '/models/m1.gguf',
    size_bytes: 100,
    quantization: null,
    context_length: 4096,
    chat_template: null,
    capabilities_json: '{}',
  },
  {
    id: 'm2',
    provider_id: 'llamacpp-local',
    display_name: 'Model 2',
    family: null,
    hf_repo: null,
    hf_file: null,
    path: '/models/m2.gguf',
    size_bytes: 100,
    quantization: null,
    context_length: 8192,
    chat_template: null,
    capabilities_json: '{}',
  },
];

async function openOverflow() {
  fireEvent.click(screen.getByTestId('overflow-menu-trigger'));
  await waitFor(() => {
    expect(screen.getByRole('menu')).toBeInTheDocument();
  });
}

describe('AppHeader (chat-driven auto-start)', () => {
  beforeEach(() => {
    useProvidersStore.setState({
      providers: FAKE_PROVIDERS,
      sidecar: null,
      sidecarError: null,
      isStarting: false,
      activeProviderId: 'llamacpp-local',
      activeModelId: null,
    });
    useModelsStore.setState({
      selectedLocalModelId: null,
      selectedRemoteModelId: null,
      activeRemoteModelId: null,
    });
    vi.mocked(invoke).mockReset();
    vi.mocked(invoke).mockImplementation(async (cmd: string) => {
      switch (cmd) {
        case 'list_providers':
          return FAKE_PROVIDERS;
        case 'list_local_models':
          return FAKE_LOCAL_MODELS;
        case 'list_provider_models':
          return [];
        case 'sidecar_status':
          return null;
        default:
          return null;
      }
    });
    sidecarListener = undefined;
    sidecarListenerPromise = new Promise<() => void>((resolve) => {
      resolveSidecarListener = resolve;
    });
    vi.mocked(listen).mockImplementation(((_event: string, handler: Listener) => {
      sidecarListener = handler;
      return sidecarListenerPromise!;
    }) as unknown as typeof listen);
  });

  afterEach(() => {
    cleanup();
    vi.restoreAllMocks();
  });

  test('does NOT call startSidecar on mount (auto-start lives in chat_stream)', async () => {
    render(<AppHeader />, { wrapper: makeWrapper() });

    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith('list_providers');
    });

    expect(invoke).not.toHaveBeenCalledWith(
      'start_sidecar',
      expect.objectContaining({ modelPath: expect.anything() }),
    );
  });

  test('handleModelChange for llamacpp does NOT call startSidecar', async () => {
    render(<AppHeader />, { wrapper: makeWrapper() });

    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith('list_local_models');
    });
    const picker = await screen.findByTestId('model-picker-trigger');
    await waitFor(() => {
      expect(picker).not.toBeDisabled();
    });

    fireEvent.click(picker);
    const m2 = await screen.findByTestId('model-option-m2');
    fireEvent.click(m2);

    await waitFor(() => {
      expect(useModelsStore.getState().selectedLocalModelId).toBe('m2');
    });
    expect(invoke).not.toHaveBeenCalledWith(
      'start_sidecar',
      expect.objectContaining({ modelPath: expect.anything() }),
    );
    expect(invoke).not.toHaveBeenCalledWith('stop_sidecar');
  });

  test('logo home button is present and labelled', async () => {
    render(<AppHeader />, { wrapper: makeWrapper() });
    const home = screen.getByTestId('header-home');
    expect(home).toBeInTheDocument();
    expect(home).toHaveAttribute('aria-label', 'HeliusAI home');
  });

  test('logo click focuses textarea when already on /', async () => {
    window.history.pushState({}, '', '/');
    render(<AppHeader />, { wrapper: makeWrapper() });
    const ta = document.createElement('textarea');
    document.body.appendChild(ta);
    const home = screen.getByTestId('header-home');
    fireEvent.click(home);
    expect(document.activeElement).toBe(ta);
    document.body.removeChild(ta);
  });

  test('overflow menu exposes a theme switcher that updates the store', async () => {
    const setTheme = vi.fn();
    useSettingsStore.setState({
      theme: 'system',
      effectiveTheme: 'light',
      setTheme,
    });
    render(<AppHeader />, { wrapper: makeWrapper() });
    await openOverflow();
    const dark = screen.getByTestId('overflow-theme-dark');
    fireEvent.click(dark);
    expect(setTheme).toHaveBeenCalledWith('dark');
  });

  test('overflow menu: Models navigates to /models from /', async () => {
    window.history.pushState({}, '', '/');
    window.dispatchEvent(new PopStateEvent('popstate'));
    render(<AppHeader />, { wrapper: makeWrapper() });
    await openOverflow();
    fireEvent.click(screen.getByTestId('nav-models'));
    expect(window.location.pathname).toBe('/models');
  });

  test('overflow menu: Models navigates back to / from /models', async () => {
    window.history.pushState({}, '', '/models');
    window.dispatchEvent(new PopStateEvent('popstate'));
    render(<AppHeader />, { wrapper: makeWrapper() });
    await openOverflow();
    fireEvent.click(screen.getByTestId('nav-models'));
    expect(window.location.pathname).toBe('/');
  });

  test('overflow menu: Settings navigates back to / from /settings', async () => {
    window.history.pushState({}, '', '/settings');
    window.dispatchEvent(new PopStateEvent('popstate'));
    render(<AppHeader />, { wrapper: makeWrapper() });
    await openOverflow();
    fireEvent.click(screen.getByTestId('nav-settings'));
    expect(window.location.pathname).toBe('/');
  });

  test('Cmd+/ hotkey toggles sidebar visibility state', async () => {
    useSidebarVisibility.setState({ sidebarVisible: true });
    render(<AppHeader />, { wrapper: makeWrapper() });
    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith('list_providers');
    });
    expect(useSidebarVisibility.getState().sidebarVisible).toBe(true);
    expect(screen.getByTestId('toggle-sidebar')).toHaveAttribute('aria-label', 'Hide sidebar');

    fireEvent.keyDown(document, { key: '/', metaKey: true });
    expect(useSidebarVisibility.getState().sidebarVisible).toBe(false);
    await waitFor(() => {
      expect(screen.getByTestId('toggle-sidebar')).toHaveAttribute('aria-label', 'Show sidebar');
    });

    fireEvent.keyDown(document, { key: '/', metaKey: true });
    expect(useSidebarVisibility.getState().sidebarVisible).toBe(true);
    await waitFor(() => {
      expect(screen.getByTestId('toggle-sidebar')).toHaveAttribute('aria-label', 'Hide sidebar');
    });
  });

  test('toggle-sidebar button is visible with correct aria-label', async () => {
    useSidebarVisibility.setState({ sidebarVisible: true });
    render(<AppHeader />, { wrapper: makeWrapper() });
    const btn = screen.getByTestId('toggle-sidebar');
    expect(btn).toBeInTheDocument();
    expect(btn).toHaveAttribute('aria-label', 'Hide sidebar');
    fireEvent.click(btn);
    expect(useSidebarVisibility.getState().sidebarVisible).toBe(false);
    await waitFor(() => {
      expect(btn).toHaveAttribute('aria-label', 'Show sidebar');
    });
    fireEvent.click(btn);
    expect(useSidebarVisibility.getState().sidebarVisible).toBe(true);
    await waitFor(() => {
      expect(btn).toHaveAttribute('aria-label', 'Hide sidebar');
    });
  });

  test('status indicator renders Idle by default and reflects sidecar events', async () => {
    render(<AppHeader />, { wrapper: makeWrapper() });
    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith('list_providers');
    });

    const status = screen.getByTestId('sidecar-status');
    expect(status).toHaveAttribute('data-status', 'idle');
    expect(status).toHaveTextContent('Idle');

    await waitFor(() => {
      expect(sidecarListener).toBeDefined();
    });
    resolveSidecarListener?.(() => undefined);

    sidecarListener!({ payload: fakeSidecar('ready', 9999) });
    await waitFor(() => {
      expect(screen.getByTestId('sidecar-status')).toHaveAttribute('data-status', 'ready');
    });
    expect(screen.getByTestId('sidecar-status')).toHaveTextContent('Ready');

    sidecarListener!({ payload: fakeSidecar('starting', 9999) });
    await waitFor(() => {
      expect(screen.getByTestId('sidecar-status')).toHaveAttribute('data-status', 'starting');
    });
    expect(screen.getByTestId('sidecar-status')).toHaveTextContent('Loading');

    sidecarListener!({ payload: fakeSidecar('failed', 0) });
    await waitFor(() => {
      expect(screen.getByTestId('sidecar-status')).toHaveAttribute('data-status', 'error');
    });
    expect(screen.getByTestId('sidecar-status')).toHaveTextContent('Error');
  });

  test('switching to a non-llamacpp provider clears stale sidecar state', async () => {
    useProvidersStore.setState({ sidecar: fakeSidecar('ready', 1) });
    render(<AppHeader />, { wrapper: makeWrapper() });
    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith('list_providers');
    });

    act(() => {
      useProvidersStore.getState().setActiveProviderId('ollama-local');
    });
    expect(useProvidersStore.getState().sidecar).toBeNull();
    expect(useProvidersStore.getState().isStarting).toBe(false);
    expect(screen.queryByTestId('sidecar-status')).toBeNull();
  });
});

function fakeSidecar(state: 'starting' | 'ready' | 'failed' | 'stopped', port: number) {
  return {
    state,
    port,
    model_id: 'm',
    model_path: '/m',
    base_url: 'http://localhost',
    pid: 1,
  };
}
