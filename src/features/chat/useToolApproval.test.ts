import { act, renderHook } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';

const listenMock = vi.fn();
const invokeMock = vi.fn();

vi.mock('@tauri-apps/api/core', () => ({
  invoke: (...args: unknown[]) => invokeMock(...args),
}));

vi.mock('@tauri-apps/api/event', () => ({
  listen: (...args: unknown[]) => listenMock(...args),
}));

type Handler = (e: { payload: unknown }) => void;

beforeEach(() => {
  listenMock.mockReset();
  invokeMock.mockReset();
  // Default: no-op unlisten.
  listenMock.mockResolvedValue(() => undefined);
  invokeMock.mockResolvedValue(undefined);
});

afterEach(() => {
  vi.useRealTimers();
});

describe('useToolApproval', () => {
  test('exposes the canonical id and display_name from the approval event', async () => {
    let handler: Handler | undefined;
    listenMock.mockImplementation(async (_event: string, h: Handler) => {
      handler = h;
      return () => undefined;
    });

    const { useToolApproval } = await import('./useToolApproval');
    const { result } = renderHook(() => useToolApproval());

    // Wait for the listen() effect to register the handler.
    await act(async () => {
      await Promise.resolve();
    });
    expect(handler).toBeDefined();

    act(() => {
      handler!({
        payload: {
          session_id: 's1',
          request_id: 'r1',
          tool_call_id: 'tc-1',
          tool_id: 'list_directory',
          display_name: 'List directory',
          args: { path: '/tmp' },
        },
      });
    });

    expect(result.current.pending).toEqual({
      id: 'tc-1',
      name: 'list_directory',
      display_name: 'List directory',
      args: { path: '/tmp' },
    });
  });

  test('falls back to tool_id when display_name is missing', async () => {
    let handler: Handler | undefined;
    listenMock.mockImplementation(async (_event: string, h: Handler) => {
      handler = h;
      return () => undefined;
    });

    const { useToolApproval } = await import('./useToolApproval');
    const { result } = renderHook(() => useToolApproval());

    await act(async () => {
      await Promise.resolve();
    });

    act(() => {
      handler!({
        payload: {
          session_id: 's1',
          request_id: 'r2',
          tool_call_id: 'tc-2',
          tool_id: 'read_file',
          args: {},
        },
      });
    });

    expect(result.current.pending?.name).toBe('read_file');
    expect(result.current.pending?.display_name).toBe('read_file');
  });

  test('decide forwards the canonical id (not the model-hallucinated name) to the back-end', async () => {
    let handler: Handler | undefined;
    listenMock.mockImplementation(async (_event: string, h: Handler) => {
      handler = h;
      return () => undefined;
    });

    const { useToolApproval } = await import('./useToolApproval');
    const { result } = renderHook(() => useToolApproval());

    await act(async () => {
      await Promise.resolve();
    });

    act(() => {
      handler!({
        payload: {
          session_id: 's1',
          request_id: 'r3',
          tool_call_id: 'tc-3',
          tool_id: 'list_directory',
          display_name: 'List directory',
          args: { path: '/' },
        },
      });
    });

    await act(async () => {
      await result.current.decide('tc-3', 'always', true);
    });

    expect(invokeMock).toHaveBeenCalledWith('tool_approval_respond', {
      requestId: 'r3',
      decision: 'always',
      toolId: 'list_directory',
    });
    // After decide, the pending state must be cleared so a stale
    // tool call doesn't leak into the next iteration.
    expect(result.current.pending).toBeNull();
  });

  test('listeners resolved AFTER unmount are immediately unlistened', async () => {
    // Race-safe pattern: if the component unmounts while
    // `await listen(...)` is still in flight, the listener
    // unlisten fn MUST be invoked once `listen()` resolves,
    // so the closure can't keep firing setState on an
    // unmounted component.
    let resolveListen: ((u: () => void) => void) | undefined;
    let capturedHandler: Handler | undefined;
    listenMock.mockImplementation((event: string, h: Handler) => {
      if (event === 'chat://tool_approval_request') {
        capturedHandler = h;
        return new Promise<() => void>((resolve) => {
          resolveListen = resolve;
        });
      }
      return Promise.resolve(() => undefined);
    });

    const { useToolApproval } = await import('./useToolApproval');
    const { unmount } = renderHook(() => useToolApproval());

    // The effect's `await listen(...)` is still pending.
    await act(async () => {
      await Promise.resolve();
    });

    // Unmount first — `cancelled` flips to true.
    unmount();

    // Now resolve the slow `listen()` with an unlisten fn.
    // The race-safe setup must call it.
    let unlistenCalled = false;
    await act(async () => {
      resolveListen!(() => {
        unlistenCalled = true;
      });
      await Promise.resolve();
      await Promise.resolve();
    });

    expect(unlistenCalled, 'unlisten fn must be called for listeners resolved after unmount').toBe(
      true,
    );

    // And the captured handler must not cause a setState call.
    // (We can't easily assert "no setState happened" in jsdom,
    // but we CAN assert it doesn't throw.)
    expect(() => {
      act(() => {
        capturedHandler?.({
          payload: {
            session_id: 's1',
            request_id: 'r-late',
            tool_call_id: 'tc-late',
            tool_id: 'read_file',
            args: {},
          },
        });
      });
    }).not.toThrow();
  });
});
