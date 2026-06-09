import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';

import { useToastStore } from './toast-store';

describe('toast store', () => {
  beforeEach(() => {
    useToastStore.setState({ toasts: [] });
    vi.useFakeTimers();
  });

  afterEach(() => {
    vi.useRealTimers();
    vi.restoreAllMocks();
  });

  test('push adds a toast with unique id', () => {
    const a = useToastStore.getState().push({ variant: 'success', title: 'A' });
    const b = useToastStore.getState().push({ variant: 'info', title: 'B' });
    expect(a).not.toBe(b);
    expect(useToastStore.getState().toasts).toHaveLength(2);
    expect(useToastStore.getState().toasts[0]?.title).toBe('A');
    expect(useToastStore.getState().toasts[1]?.title).toBe('B');
  });

  test('push defaults duration_ms to 5000', () => {
    useToastStore.getState().push({ variant: 'info', title: 'x' });
    expect(useToastStore.getState().toasts[0]?.duration_ms).toBe(5000);
  });

  test('dismiss removes a single toast by id', () => {
    const id = useToastStore.getState().push({ variant: 'info', title: 'A' });
    useToastStore.getState().push({ variant: 'info', title: 'B' });
    useToastStore.getState().dismiss(id);
    const ids = useToastStore.getState().toasts.map((t) => t.id);
    expect(ids).not.toContain(id);
    expect(useToastStore.getState().toasts).toHaveLength(1);
  });

  test('clear empties the list', () => {
    useToastStore.getState().push({ variant: 'info', title: 'A' });
    useToastStore.getState().push({ variant: 'info', title: 'B' });
    useToastStore.getState().clear();
    expect(useToastStore.getState().toasts).toEqual([]);
  });

  test('auto-dismiss after duration_ms', () => {
    useToastStore.getState().push({ variant: 'info', title: 'A', duration_ms: 1000 });
    expect(useToastStore.getState().toasts).toHaveLength(1);
    vi.advanceTimersByTime(1001);
    expect(useToastStore.getState().toasts).toEqual([]);
  });

  test('duration_ms=0 disables auto-dismiss', () => {
    useToastStore.getState().push({ variant: 'info', title: 'A', duration_ms: 0 });
    vi.advanceTimersByTime(60_000);
    expect(useToastStore.getState().toasts).toHaveLength(1);
  });
});
