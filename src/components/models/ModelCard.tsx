import { Brain, Check, Play, Trash2 } from 'lucide-react';
import { useState } from 'react';

import type { LocalModel } from '@/features/models/api';

import { InlineConfirm } from '@/components/ui/InlineConfirm';
import { useDeleteModel } from '@/features/models/queries';
import { useT } from '@/i18n';
import { cn } from '@/lib/cn';

interface Props {
  model: LocalModel;
  onLoad?: (id: string) => void;
  active?: boolean;
}

function formatSize(bytes: number): string {
  const gb = bytes / 1024 ** 3;
  if (gb >= 1) return `${gb.toFixed(2)} GB`;
  const mb = bytes / 1024 ** 2;
  return `${mb.toFixed(0)} MB`;
}

function parseCaps(json: string): {
  vision?: boolean;
  tools?: boolean;
  jsonMode?: boolean;
  parallelToolCalls?: boolean;
} {
  try {
    const parsed = JSON.parse(json);
    if (parsed && typeof parsed === 'object') return parsed as Record<string, boolean>;
  } catch {
    return {};
  }
  return {};
}

export function ModelCard({ model, onLoad, active }: Props) {
  const t = useT();
  const del = useDeleteModel();
  const caps = parseCaps(model.capabilities_json);
  const [deleteError, setDeleteError] = useState<string | null>(null);

  const doDelete = async () => {
    try {
      await del.mutateAsync(model.id);
    } catch (e) {
      setDeleteError(e instanceof Error ? e.message : String(e));
      window.setTimeout(() => setDeleteError(null), 8000);
    }
  };

  const handleLoad = () => {
    if (active) return;
    onLoad?.(model.id);
  };

  return (
    <div
      className={cn(
        'p-4 rounded-lg border bg-white dark:bg-zinc-900 flex items-start gap-3 transition',
        active
          ? 'border-zinc-900 dark:border-zinc-100'
          : 'border-zinc-200 dark:border-zinc-800 hover:border-zinc-300 dark:hover:border-zinc-700',
      )}
      data-model-id={model.id}
    >
      <div className="w-10 h-10 rounded-md bg-zinc-100 dark:bg-zinc-800 flex items-center justify-center shrink-0">
        <Brain size={20} className="text-zinc-500 dark:text-zinc-400" />
      </div>
      <div className="flex-1 min-w-0">
        <h3 className="font-medium truncate text-sm text-zinc-900 dark:text-zinc-100">
          {model.display_name}
        </h3>
        <div className="text-xs text-zinc-500 dark:text-zinc-400 flex flex-wrap gap-1.5 mt-1">
          <span>{formatSize(model.size_bytes)}</span>
          {model.family && <span>· {model.family}</span>}
          {model.quantization && <span>· {model.quantization}</span>}
          <span>· {model.context_length} ctx</span>
          {caps.vision && <span>· vision</span>}
          {caps.tools && <span>· tools</span>}
        </div>
        {model.hf_repo && (
          <div className="text-xs text-zinc-500 dark:text-zinc-400 mt-1 truncate">
            {model.hf_repo}/{model.hf_file ?? ''}
          </div>
        )}
        {deleteError && (
          <div className="text-xs mt-2 flex items-center gap-1 text-red-600 dark:text-red-400">
            <Trash2 size={12} />
            <span>
              {t('models.deleteFailed', { error: deleteError }, 'Delete failed: {{error}}')}
            </span>
          </div>
        )}
      </div>
      <div className="flex flex-col gap-1.5 shrink-0">
        {onLoad && (
          <button
            type="button"
            onClick={handleLoad}
            className="h-8 px-3 inline-flex items-center gap-1 rounded-md bg-zinc-900 dark:bg-zinc-100 text-zinc-50 dark:text-zinc-900 text-xs font-medium hover:bg-zinc-800 dark:hover:bg-zinc-200 transition cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed focus:outline-none focus:ring-2 focus:ring-zinc-300 dark:focus:ring-zinc-700"
            disabled={active}
            aria-label={active ? t('models.loaded', 'Model loaded') : t('common.load', 'Load')}
          >
            {active ? <Check size={12} /> : <Play size={12} fill="currentColor" />}
            <span>{active ? t('models.loaded', 'Loaded') : t('common.load', 'Load')}</span>
          </button>
        )}
        <InlineConfirm
          triggerIcon={Trash2}
          triggerLabel={t('common.delete', 'Delete')}
          confirmLabel={t('models.confirmDelete', 'Confirm delete?')}
          variant="danger"
          onConfirm={() => void doDelete()}
          isPending={del.isPending}
        />
      </div>
    </div>
  );
}
