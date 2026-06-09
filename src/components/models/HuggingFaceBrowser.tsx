import { ChevronDown, ChevronUp, Heart } from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';

import { DownloadFileButton } from '@/features/models/DownloadFileButton';
import { extractQuant } from '@/features/models/quant';
import { useHfFiles, useHfSearch, useStartDownload } from '@/features/models/queries';
import { useProvidersStore } from '@/features/providers/store';
import { tauri } from '@/lib/tauri';

function formatSize(bytes: number | null | undefined): string {
  if (!bytes) return '?';
  const gb = bytes / 1e9;
  if (gb >= 1) return `${gb.toFixed(2)} GB`;
  return `${(bytes / 1e6).toFixed(0)} MB`;
}

export function HuggingFaceBrowser() {
  const [queryInput, setQueryInput] = useState('');
  const [query, setQuery] = useState('');
  const [expandedRepo, setExpandedRepo] = useState<string | null>(null);
  const [modelsDir, setModelsDir] = useState<string | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);

  const { data: search, isLoading, error } = useHfSearch(query);
  const { data: files, isLoading: filesLoading } = useHfFiles(expandedRepo);
  const start = useStartDownload();
  const { activeProviderId } = useProvidersStore();

  useEffect(() => {
    tauri
      .getAppInfo()
      .then((info) => setModelsDir(info.models_dir))
      .catch((e: unknown) => setLoadError(e instanceof Error ? e.message : String(e)));
  }, []);

  useEffect(() => {
    const t = window.setTimeout(() => setQuery(queryInput.trim()), 300);
    return () => window.clearTimeout(t);
  }, [queryInput]);

  const ggufFiles = useMemo(
    () => (files ?? []).filter((f) => f.rfilename.endsWith('.gguf')),
    [files],
  );

  const handleDownload = (repo: string, file: string) => {
    if (!modelsDir) {
      setLoadError('Models directory not loaded yet');
      return;
    }
    const id = `${repo}/${file}`;
    const sep = modelsDir.endsWith('/') ? '' : '/';
    const destPath = `${modelsDir}${sep}${file}`;
    start.mutate({
      id,
      hfRepo: repo,
      hfFile: file,
      destPath,
    });
  };

  const providerIdForDownloads = activeProviderId ?? 'llamacpp-local';

  return (
    <div className="p-4">
      <input
        type="text"
        value={queryInput}
        onChange={(e) => setQueryInput(e.target.value)}
        placeholder="Search Hugging Face (e.g. Qwen2.5, Llama-3.1, gemma-3)"
        className="w-full px-3.5 h-9 rounded-md border border-zinc-200 dark:border-zinc-800 bg-white dark:bg-zinc-900 text-sm text-zinc-900 dark:text-zinc-100 placeholder:text-zinc-400 dark:placeholder:text-zinc-500 outline-none focus:ring-2 focus:ring-zinc-300 dark:focus:ring-zinc-700 focus:border-transparent transition"
        aria-label="Search Hugging Face"
      />

      {loadError && (
        <div className="mt-3 text-sm flex items-center gap-1.5 text-red-600 dark:text-red-400">
          <span>{loadError}</span>
        </div>
      )}

      {query.length === 0 && !isLoading && (
        <div className="mt-6 text-sm text-zinc-500 dark:text-zinc-400">
          Type a model name above to search Hugging Face.
        </div>
      )}

      {isLoading && <div className="mt-3 text-zinc-500 dark:text-zinc-400 text-sm">Searching…</div>}

      {error && <div className="mt-3 text-sm text-red-600 dark:text-red-400">Search failed.</div>}

      <div className="grid gap-2 mt-4">
        {search?.models.map((m) => {
          const isOpen = expandedRepo === m.id;
          return (
            <div
              key={m.id}
              className="p-3 rounded-md border border-zinc-200 dark:border-zinc-800 bg-white dark:bg-zinc-900"
            >
              <div className="flex items-start justify-between gap-2">
                <div className="min-w-0">
                  <h3 className="font-medium truncate text-zinc-900 dark:text-zinc-100">{m.id}</h3>
                  <div className="text-xs text-zinc-500 dark:text-zinc-400 mt-1 flex flex-wrap gap-2 items-center">
                    <span className="inline-flex items-center gap-1">
                      <span aria-hidden>↓</span>
                      <span>{m.downloads.toLocaleString()}</span>
                    </span>
                    <span className="inline-flex items-center gap-1">
                      <Heart size={11} aria-hidden />
                      <span>{m.likes}</span>
                    </span>
                    {m.tags.slice(0, 3).map((t) => (
                      <span key={t}>· {t}</span>
                    ))}
                  </div>
                </div>
                <button
                  type="button"
                  onClick={() => setExpandedRepo(isOpen ? null : m.id)}
                  className="flex items-center gap-1 text-sm h-8 px-2.5 rounded-md border border-zinc-200 dark:border-zinc-800 bg-white dark:bg-zinc-900 text-zinc-700 dark:text-zinc-300 shrink-0 hover:bg-zinc-100 dark:hover:bg-zinc-800 cursor-pointer transition focus:outline-none"
                >
                  <span>{isOpen ? 'Hide files' : 'Show files'}</span>
                  {isOpen ? <ChevronUp size={12} /> : <ChevronDown size={12} />}
                </button>
              </div>

              {isOpen && (
                <div className="mt-3 pt-3 border-t border-zinc-200 dark:border-zinc-800">
                  <h4 className="text-xs font-medium mb-2 text-zinc-700 dark:text-zinc-300">
                    GGUF files:
                  </h4>
                  {filesLoading && (
                    <div className="text-xs text-zinc-500 dark:text-zinc-400">Loading files…</div>
                  )}
                  {!filesLoading && ggufFiles.length === 0 && (
                    <div className="text-xs text-zinc-500 dark:text-zinc-400">
                      No .gguf files in this repo.
                    </div>
                  )}
                  <div className="grid gap-1">
                    {ggufFiles.map((f) => {
                      const quant = extractQuant(f.rfilename);
                      return (
                        <div
                          key={f.rfilename}
                          className="flex items-center justify-between gap-2 text-sm"
                        >
                          <code
                            className="truncate flex-1 text-zinc-700 dark:text-zinc-300"
                            title={f.rfilename}
                          >
                            {f.rfilename}
                          </code>
                          <div className="flex items-center gap-2 shrink-0">
                            {quant && (
                              <span className="text-xs px-1.5 py-0.5 rounded bg-zinc-100 dark:bg-zinc-800 text-zinc-700 dark:text-zinc-300">
                                {quant}
                              </span>
                            )}
                            <span className="text-xs text-zinc-500 dark:text-zinc-400">
                              {formatSize(f.size ?? f.lfs?.size ?? null)}
                            </span>
                            <DownloadFileButton
                              repo={m.id}
                              file={f.rfilename}
                              onClick={() => handleDownload(m.id, f.rfilename)}
                              isPending={
                                start.isPending && start.variables?.id === `${m.id}/${f.rfilename}`
                              }
                            />
                          </div>
                        </div>
                      );
                    })}
                  </div>
                </div>
              )}
            </div>
          );
        })}
      </div>

      <div
        className="mt-6 text-xs text-zinc-500 dark:text-zinc-400"
        data-active-provider={providerIdForDownloads}
      >
        Downloads will be associated with provider{' '}
        <code className="px-1 py-0.5 rounded bg-zinc-100 dark:bg-zinc-800 text-zinc-700 dark:text-zinc-300">
          {providerIdForDownloads}
        </code>
        .
      </div>
    </div>
  );
}
