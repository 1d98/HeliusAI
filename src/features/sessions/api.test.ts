import { invoke } from '@tauri-apps/api/core';
import { afterEach, describe, expect, test, vi } from 'vitest';

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
}));

import { sessionsApi } from './api';

describe('sessionsApi.export', () => {
  afterEach(() => {
    vi.mocked(invoke).mockReset();
  });

  test('sends export_session with snake_case payload and format', async () => {
    vi.mocked(invoke).mockResolvedValueOnce({ path: '/tmp/chat.md', bytes_written: 42 });

    const result = await sessionsApi.export('sess-1', 'markdown');

    expect(invoke).toHaveBeenCalledWith('export_session', {
      request: {
        session_id: 'sess-1',
        format: 'markdown',
        suggested_filename: null,
      },
    });
    expect(result).toEqual({ path: '/tmp/chat.md', bytes_written: 42 });
  });

  test('passes suggested_filename when provided', async () => {
    vi.mocked(invoke).mockResolvedValueOnce({ path: '/tmp/x.json', bytes_written: 7 });

    await sessionsApi.export('sess-1', 'json', 'my-export');

    expect(invoke).toHaveBeenCalledWith('export_session', {
      request: {
        session_id: 'sess-1',
        format: 'json',
        suggested_filename: 'my-export',
      },
    });
  });

  test('returns null when user cancels the save dialog', async () => {
    vi.mocked(invoke).mockResolvedValueOnce(null);

    const result = await sessionsApi.export('sess-1', 'markdown');

    expect(result).toBeNull();
  });

  test('propagates errors from invoke', async () => {
    vi.mocked(invoke).mockRejectedValueOnce(new Error('permission denied'));

    await expect(sessionsApi.export('sess-1', 'json')).rejects.toThrow('permission denied');
  });
});
