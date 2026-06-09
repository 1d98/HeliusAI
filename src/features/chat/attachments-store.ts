import { create } from 'zustand';

export interface AttachedFile {
  id: string;
  name: string;
  size: number;
  path: string;
  preview?: string;
  isImage: boolean;
}

interface State {
  files: AttachedFile[];
  add: (files: AttachedFile[]) => void;
  remove: (id: string) => void;
  clear: () => void;
}

export const MAX_FILES = 10;
export const MAX_TOTAL_SIZE = 50 * 1024 * 1024;

export const ATTACHMENT_LIMITS = { MAX_FILES, MAX_TOTAL_SIZE } as const;

export const useAttachmentsStore = create<State>((set, get) => ({
  files: [],
  add: (newFiles) => {
    const current = get().files;
    const combined = [...current, ...newFiles];
    if (combined.length > MAX_FILES) {
      console.warn(`[attachments] max ${MAX_FILES} files allowed, truncating`);
    }
    const totalSize = combined.reduce((sum, f) => sum + f.size, 0);
    if (totalSize > MAX_TOTAL_SIZE) {
      console.warn(
        `[attachments] total size ${totalSize} exceeds limit ${MAX_TOTAL_SIZE} bytes`,
      );
    }
    set({ files: combined.slice(0, MAX_FILES) });
  },
  remove: (id) => set({ files: get().files.filter((f) => f.id !== id) }),
  clear: () => set({ files: [] }),
}));
