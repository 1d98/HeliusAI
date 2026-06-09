import { useQueryClient } from '@tanstack/react-query';
import { RefreshCw } from 'lucide-react';
import { useState, useCallback } from 'react';

import { ModelCard } from '@/components/models/ModelCard';
import { modelsApi } from '@/features/models/api';
import { useLocalModels } from '@/features/models/queries';
import { useModelsStore } from '@/features/models/store';
import { providersApi } from '@/features/providers/api';
import { useProvidersStore } from '@/features/providers/store';
import { useT } from '@/i18n';

export function ModelLibrary() {
  const t = useT();
  const { data: models, isLoading, error } = useLocalModels();
  const { activeModelId, setActiveModelId } = useProvidersStore();
  const { setSelectedLocalModelId } = useModelsStore();
  const qc = useQueryClient();
  const [isDragOver, setIsDragOver] = useState(false);
  const [scanMessage, setScanMessage] = useState<string | null>(null);

  const handleScan = useCallback(
    async (extraPaths: string[] | null = null) => {
      setScanMessage(t('models.scanning', 'Scanning…'));
      try {
        const result = await modelsApi.scanDir(extraPaths);
        const added = result.added.length;
        const failed = result.failed.length;
        const parts: string[] = [];
        if (added > 0) parts.push(t('models.scanAdded', { count: added }, '+{{count}} added'));
        if (failed > 0) parts.push(t('models.scanFailed', { count: failed }, '{{count}} failed'));
        if (parts.length === 0) parts.push(t('models.scanNoNew', 'No new models'));
        setScanMessage(parts.join(' · '));
        setTimeout(() => setScanMessage(null), 5000);
      } catch (e) {
        setScanMessage(
          t(
            'models.scanError',
            { message: e instanceof Error ? e.message : String(e) },
            'Error: {{message}}',
          ),
        );
        setTimeout(() => setScanMessage(null), 8000);
      }
    },
    [t],
  );

  const onDragOver = useCallback((e: React.DragEvent) => {
    e.preventDefault();
    e.stopPropagation();
    setIsDragOver(true);
  }, []);
  const onDragLeave = useCallback(() => setIsDragOver(false), []);
  const onDrop = useCallback(
    (e: React.DragEvent) => {
      e.preventDefault();
      e.stopPropagation();
      setIsDragOver(false);
      const paths: string[] = [];
      for (let i = 0; i < e.dataTransfer.files.length; i += 1) {
        const f = e.dataTransfer.files[i] as File & { path?: string };
        if (f.path) paths.push(f.path);
      }
      if (paths.length > 0) {
        void handleScan(paths);
      } else {
        setScanMessage(t('models.dropHint', 'Drop files or folders onto this area to add them'));
        setTimeout(() => setScanMessage(null), 4000);
      }
    },
    [handleScan, t],
  );

  if (isLoading) {
    return (
      <div className="p-4 text-zinc-500 dark:text-zinc-400 text-sm">
        {t('common.loading', 'Loading…')}
      </div>
    );
  }
  if (error) {
    return (
      <div className="p-4 text-sm text-red-600 dark:text-red-400">
        {t('models.loadFailed', 'Failed to load models')}
      </div>
    );
  }

  return (
    <div
      className="p-4 space-y-3"
      onDragOver={onDragOver}
      onDragLeave={onDragLeave}
      onDrop={onDrop}
      style={{ minHeight: 200 }}
    >
      <div className="flex items-center justify-between gap-2 flex-wrap">
        <div className="flex items-center gap-2">
          <span className="text-sm text-zinc-500 dark:text-zinc-400">
            {t('models.modelCount', { count: models?.length ?? 0 })}
          </span>
          {scanMessage && (
            <span className="text-xs px-2 py-0.5 rounded-md bg-zinc-100 dark:bg-zinc-800 text-zinc-700 dark:text-zinc-300">
              {scanMessage}
            </span>
          )}
        </div>
        <button
          type="button"
          onClick={() => void handleScan()}
          className="flex items-center gap-1.5 text-xs px-3 h-8 rounded-md border border-zinc-200 dark:border-zinc-800 bg-white dark:bg-zinc-900 text-zinc-700 dark:text-zinc-300 cursor-pointer hover:bg-zinc-100 dark:hover:bg-zinc-800 transition focus:outline-none focus:ring-2 focus:ring-zinc-300 dark:focus:ring-zinc-700"
        >
          <RefreshCw size={12} />
          <span>{t('models.scanFolder', 'Rescan folder')}</span>
        </button>
      </div>

      {isDragOver && (
        <div className="p-8 text-center rounded-lg border-2 border-dashed border-zinc-300 dark:border-zinc-700 bg-zinc-50 dark:bg-zinc-900">
          <p className="text-sm font-medium text-zinc-700 dark:text-zinc-300">
            {t('models.dropHere', 'Drop .gguf files or folder here to add')}
          </p>
        </div>
      )}

      {!models || models.length === 0 ? (
        <div className="p-8 text-center text-zinc-500 dark:text-zinc-400">
          <p className="mb-2 text-zinc-700 dark:text-zinc-300">
            {t('models.noModels', 'No models yet')}.
          </p>
          <p className="text-sm">
            {t(
              'models.dropOrBrowse',
              { ext: '.gguf', tab: t('models.browseHF', 'Browse Hugging Face') },
              'Drop {{ext}} files here, or switch to {{tab}} tab to download a model.',
            )}
          </p>
        </div>
      ) : (
        <div className="grid gap-3">
          {models.map((m) => (
            <ModelCard
              key={m.id}
              model={m}
              active={m.id === activeModelId}
              onLoad={(id) => {
                setActiveModelId(id);
                setSelectedLocalModelId(id);
                const model = models?.find((x) => x.id === id);
                if (!model) return;
                providersApi
                  .startSidecar(model.path, 4096, -1)
                  .then(() => {
                    void qc.invalidateQueries({ queryKey: ['sidecar-status'] });
                    void qc.invalidateQueries({ queryKey: ['provider-models', 'llamacpp-local'] });
                  })
                  .catch((e: unknown) => {
                    console.error('startSidecar failed', e);
                  });
              }}
            />
          ))}
        </div>
      )}
    </div>
  );
}
