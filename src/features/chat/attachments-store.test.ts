import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';

import {
  ATTACHMENT_LIMITS,
  MAX_FILES,
  MAX_TOTAL_SIZE,
  useAttachmentsStore,
  type AttachedFile,
} from './attachments-store';

function mk(partial: Partial<AttachedFile> = {}): AttachedFile {
  return {
    id: `f-${Math.random().toString(36).slice(2, 8)}`,
    name: 'a.txt',
    size: 100,
    path: '/tmp/a.txt',
    isImage: false,
    ...partial,
  };
}

describe('useAttachmentsStore', () => {
  beforeEach(() => {
    useAttachmentsStore.setState({ files: [] });
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  test('add appends files to the list', () => {
    const f1 = mk({ id: 'a' });
    const f2 = mk({ id: 'b' });
    useAttachmentsStore.getState().add([f1, f2]);
    expect(useAttachmentsStore.getState().files).toEqual([f1, f2]);
  });

  test('remove drops the matching file by id', () => {
    const f1 = mk({ id: 'a' });
    const f2 = mk({ id: 'b' });
    useAttachmentsStore.setState({ files: [f1, f2] });
    useAttachmentsStore.getState().remove('a');
    expect(useAttachmentsStore.getState().files).toEqual([f2]);
  });

  test('remove on an unknown id is a no-op', () => {
    const f1 = mk({ id: 'a' });
    useAttachmentsStore.setState({ files: [f1] });
    useAttachmentsStore.getState().remove('zzz');
    expect(useAttachmentsStore.getState().files).toEqual([f1]);
  });

  test('clear empties the list', () => {
    useAttachmentsStore.setState({ files: [mk({ id: 'a' }), mk({ id: 'b' })] });
    useAttachmentsStore.getState().clear();
    expect(useAttachmentsStore.getState().files).toEqual([]);
  });

  test('truncates to MAX_FILES and warns when exceeded', () => {
    const warnSpy = vi.spyOn(console, 'warn').mockImplementation(() => {});
    const many: AttachedFile[] = [];
    for (let i = 0; i < MAX_FILES + 5; i += 1) {
      many.push(mk({ id: `f${i}` }));
    }
    useAttachmentsStore.getState().add(many);
    expect(useAttachmentsStore.getState().files).toHaveLength(MAX_FILES);
    expect(warnSpy).toHaveBeenCalled();
  });

  test('logs a warning when total size exceeds MAX_TOTAL_SIZE (still keeps state)', () => {
    const warnSpy = vi.spyOn(console, 'warn').mockImplementation(() => {});
    const big = mk({ id: 'big', size: MAX_TOTAL_SIZE + 1 });
    useAttachmentsStore.getState().add([big]);
    // State is set even if size is over the limit; the store does not
    // silently drop files — the limit is informational and enforced
    // by the UI / caller.
    expect(useAttachmentsStore.getState().files[0]?.size).toBe(MAX_TOTAL_SIZE + 1);
    expect(warnSpy).toHaveBeenCalled();
  });

  test('ATTACHMENT_LIMITS is exposed with the same values as the constants', () => {
    expect(ATTACHMENT_LIMITS.MAX_FILES).toBe(MAX_FILES);
    expect(ATTACHMENT_LIMITS.MAX_TOTAL_SIZE).toBe(MAX_TOTAL_SIZE);
  });
});
