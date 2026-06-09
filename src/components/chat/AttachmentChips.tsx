import { File, Image as ImageIcon, X } from 'lucide-react';

import { useAttachmentsStore } from '@/features/chat/attachments-store';

function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(0)} KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

export function AttachmentChips() {
  const { files, remove } = useAttachmentsStore();
  if (files.length === 0) return null;
  return (
    <div className="flex flex-wrap gap-1.5 mb-2" data-testid="attachment-chips">
      {files.map((f) => (
        <div
          key={f.id}
          className="inline-flex items-center gap-1.5 px-2 py-1 rounded-md bg-zinc-100 dark:bg-zinc-800 border border-zinc-200 dark:border-zinc-700 text-xs"
          data-testid={`attachment-chip-${f.id}`}
        >
          {f.isImage ? <ImageIcon size={12} /> : <File size={12} />}
          <span
            className="font-medium text-zinc-700 dark:text-zinc-300 truncate max-w-[200px]"
            title={f.path}
          >
            {f.name}
          </span>
          <span className="text-zinc-500 dark:text-zinc-400 font-mono">
            {formatSize(f.size)}
          </span>
          <button
            type="button"
            onClick={() => remove(f.id)}
            className="p-0.5 rounded text-zinc-500 dark:text-zinc-400 hover:bg-zinc-200 dark:hover:bg-zinc-700 hover:text-zinc-900 dark:hover:text-zinc-100 transition cursor-pointer"
            aria-label={`Remove ${f.name}`}
            data-testid={`attachment-remove-${f.id}`}
          >
            <X size={12} />
          </button>
        </div>
      ))}
    </div>
  );
}
