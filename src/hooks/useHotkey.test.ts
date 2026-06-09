import { cleanup, fireEvent, renderHook } from '@testing-library/react';
import { afterEach, describe, expect, test, vi } from 'vitest';

import { useHotkey } from './useHotkey';

describe('useHotkey', () => {
  afterEach(() => {
    cleanup();
    vi.restoreAllMocks();
  });

  test('fires handler when key and required modifiers match', () => {
    const handler = vi.fn();
    renderHook(() =>
      useHotkey({ key: 't', meta: true, shift: true, handler }),
    );
    fireEvent.keyDown(document, {
      key: 't',
      metaKey: true,
      shiftKey: true,
    });
    expect(handler).toHaveBeenCalledTimes(1);
  });

  test('does not fire if required shift is missing', () => {
    const handler = vi.fn();
    renderHook(() =>
      useHotkey({ key: 't', meta: true, shift: true, handler }),
    );
    fireEvent.keyDown(document, {
      key: 't',
      metaKey: true,
      shiftKey: false,
    });
    expect(handler).not.toHaveBeenCalled();
  });

  test('does not fire if required meta is missing', () => {
    const handler = vi.fn();
    renderHook(() => useHotkey({ key: 't', meta: true, handler }));
    fireEvent.keyDown(document, { key: 't', metaKey: false });
    expect(handler).not.toHaveBeenCalled();
  });

  test('does not fire when focus is in a typing target', () => {
    const handler = vi.fn();
    renderHook(() => useHotkey({ key: 'n', meta: true, handler }));
    const input = document.createElement('input');
    document.body.appendChild(input);
    input.focus();
    fireEvent.keyDown(input, { key: 'n', metaKey: true });
    expect(handler).not.toHaveBeenCalled();
    document.body.removeChild(input);
  });

  test('case-insensitive key match', () => {
    const handler = vi.fn();
    renderHook(() => useHotkey({ key: 'T', meta: true, handler }));
    fireEvent.keyDown(document, { key: 't', metaKey: true });
    expect(handler).toHaveBeenCalledTimes(1);
  });

  test('preventDefault defaults to true', () => {
    const handler = vi.fn();
    renderHook(() => useHotkey({ key: 'n', meta: true, handler }));
    const event = new KeyboardEvent('keydown', {
      key: 'n',
      metaKey: true,
      cancelable: true,
    });
    const prevented = !document.dispatchEvent(event);
    expect(prevented).toBe(true);
    expect(handler).toHaveBeenCalledTimes(1);
  });

  test('preventDefault can be disabled', () => {
    const handler = vi.fn();
    renderHook(() =>
      useHotkey({ key: 'n', meta: true, handler, preventDefault: false }),
    );
    const event = new KeyboardEvent('keydown', {
      key: 'n',
      metaKey: true,
      cancelable: true,
    });
    const prevented = !document.dispatchEvent(event);
    expect(prevented).toBe(false);
    expect(handler).toHaveBeenCalledTimes(1);
  });

  test('detaches listener on unmount', () => {
    const handler = vi.fn();
    const { unmount } = renderHook(() =>
      useHotkey({ key: 'n', meta: true, handler }),
    );
    unmount();
    fireEvent.keyDown(document, { key: 'n', metaKey: true });
    expect(handler).not.toHaveBeenCalled();
  });
});
