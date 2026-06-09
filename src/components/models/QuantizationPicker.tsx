import type { HfFileEntry } from '@/features/models/api';

import { extractQuant } from '@/features/models/quant';
import { cn } from '@/lib/cn';

interface Props {
  files: HfFileEntry[];
  selected: string | null;
  onSelect: (filename: string) => void;
}

export function QuantizationPicker({ files, selected, onSelect }: Props) {
  const gguf = files.filter((f) => f.rfilename.endsWith('.gguf'));

  if (gguf.length === 0) {
    return (
      <div className="text-xs text-zinc-500 dark:text-zinc-400 py-1">No .gguf files available.</div>
    );
  }

  return (
    <div className="grid gap-1">
      {gguf.map((f) => {
        const quant = extractQuant(f.rfilename);
        const isSel = f.rfilename === selected;
        return (
          <button
            key={f.rfilename}
            type="button"
            onClick={() => onSelect(f.rfilename)}
            className={cn(
              'text-left text-sm px-2 py-1 rounded-md border transition focus:outline-none',
              isSel
                ? 'border-zinc-900 dark:border-zinc-100 bg-zinc-100 dark:bg-zinc-800 text-zinc-900 dark:text-zinc-100'
                : 'border-zinc-200 dark:border-zinc-800 bg-white dark:bg-zinc-900 text-zinc-700 dark:text-zinc-300 hover:bg-zinc-50 dark:hover:bg-zinc-800',
            )}
          >
            <span className="font-medium">{quant ?? 'file'}</span>
            <span className="text-zinc-500 dark:text-zinc-400 ml-2 truncate">{f.rfilename}</span>
          </button>
        );
      })}
    </div>
  );
}
