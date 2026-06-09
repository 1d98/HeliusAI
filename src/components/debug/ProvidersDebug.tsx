import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useEffect, useState } from 'react';

import { providersApi } from '@/features/providers/api';
import { useProvidersStore } from '@/features/providers/store';

const STATUS_COLORS: Record<string, string> = {
  error: 'var(--color-status-error)',
  ready: 'var(--color-status-ready)',
  starting: 'var(--color-status-starting)',
  idle: 'var(--color-status-idle)',
};

export function ProvidersDebug() {
  const qc = useQueryClient();
  const {
    providers,
    setProviders,
    sidecar,
    setSidecar,
    sidecarError,
    setSidecarError,
    isStarting,
    setIsStarting,
  } = useProvidersStore();
  const [modelPath, setModelPath] = useState('');

  const providersQuery = useQuery({
    queryKey: ['providers'],
    queryFn: () => providersApi.list(),
  });
  useEffect(() => {
    if (providersQuery.data) setProviders(providersQuery.data);
  }, [providersQuery.data, setProviders]);

  const statusQuery = useQuery({
    queryKey: ['sidecar-status'],
    queryFn: () => providersApi.sidecarStatus(),
    refetchInterval: (q) => (q.state.data?.state === 'starting' ? 1000 : false),
  });
  useEffect(() => {
    if (statusQuery.data !== undefined) setSidecar(statusQuery.data);
  }, [statusQuery.data, setSidecar]);

  const startMut = useMutation({
    mutationFn: () => providersApi.startSidecar(modelPath, 4096, -1),
    onMutate: () => {
      setIsStarting(true);
      setSidecarError(null);
    },
    onSuccess: (info) => {
      setSidecar(info);
      setIsStarting(false);
      qc.invalidateQueries({ queryKey: ['sidecar-status'] });
    },
    onError: (e: Error) => {
      setSidecarError(e.message || String(e));
      setIsStarting(false);
    },
  });

  const stopMut = useMutation({
    mutationFn: () => providersApi.stopSidecar(),
    onSuccess: () => {
      setSidecar(null);
      qc.invalidateQueries({ queryKey: ['sidecar-status'] });
    },
  });

  const llamacpp = providers.find((p) => p.kind === 'llamacpp');
  const ollama = providers.find((p) => p.kind === 'ollama');
  const modelsQuery = useQuery({
    queryKey: ['provider-models', llamacpp?.id, sidecar?.state],
    queryFn: () => providersApi.listModels(llamacpp!.id),
    enabled: !!llamacpp && sidecar?.state === 'ready',
  });

  const statusKey = sidecarError
    ? 'error'
    : sidecar?.state === 'ready'
      ? 'ready'
      : isStarting || sidecar?.state === 'starting'
        ? 'starting'
        : 'idle';
  const statusColor = STATUS_COLORS[statusKey] ?? STATUS_COLORS.idle;
  const statusText = sidecarError
    ? `error: ${sidecarError}`
    : sidecar?.state ?? 'idle';

  const cardStyle: React.CSSProperties = {
    borderColor: 'var(--color-helius-muted)',
  };
  const inputStyle: React.CSSProperties = {
    borderColor: 'var(--color-helius-muted)',
    background: 'transparent',
    color: 'var(--color-helius-fg)',
  };
  const codeBlockStyle: React.CSSProperties = {
    background: 'var(--color-helius-muted)',
    color: 'var(--color-helius-fg)',
  };

  return (
    <div
      className="p-6 max-w-4xl mx-auto"
      style={{ color: 'var(--color-helius-fg)' }}
    >
      <header className="mb-6 flex items-center justify-between">
        <h1 className="text-2xl font-semibold">Providers (debug)</h1>
        <div
          className="text-sm px-3 py-1 rounded border"
          style={cardStyle}
          aria-label="future model switcher placeholder"
        >
          Model: <span className="opacity-60">—</span>
        </div>
      </header>

      <section
        className="mb-6 p-4 rounded border"
        style={cardStyle}
      >
        <h2 className="text-lg font-medium mb-2">Local llama.cpp</h2>
        <div className="flex items-center gap-3 mb-3">
          <span
            className="inline-block w-3 h-3 rounded-full"
            style={{ background: statusColor }}
            aria-label={statusText}
          />
          <span className="text-sm">
            {statusText}
            {sidecar
              ? ` (port ${sidecar.port}, pid ${sidecar.pid})`
              : ''}
          </span>
        </div>
        <div className="flex gap-2 mb-3">
          <input
            type="text"
            value={modelPath}
            onChange={(e) => setModelPath(e.target.value)}
            placeholder="/path/to/model.gguf"
            className="flex-1 px-3 py-2 rounded border"
            style={inputStyle}
            disabled={isStarting || sidecar?.state === 'ready'}
          />
          {sidecar?.state === 'ready' ? (
            <button
              type="button"
              onClick={() => stopMut.mutate()}
              className="h-9 px-3 rounded-md bg-red-600 dark:bg-red-500 text-white text-sm hover:bg-red-700 dark:hover:bg-red-600 transition disabled:opacity-50 cursor-pointer focus:outline-none"
              disabled={stopMut.isPending}
            >
              Stop
            </button>
          ) : (
            <button
              type="button"
              onClick={() => startMut.mutate()}
              className="h-9 px-3 rounded-md bg-zinc-900 dark:bg-zinc-100 text-zinc-50 dark:text-zinc-900 text-sm hover:bg-zinc-800 dark:hover:bg-zinc-200 transition disabled:opacity-50 disabled:cursor-not-allowed cursor-pointer focus:outline-none"
              disabled={isStarting || !modelPath}
            >
              {isStarting ? 'Starting…' : 'Start'}
            </button>
          )}
        </div>

        {modelsQuery.data && (
          <div className="mt-3">
            <h3 className="text-sm font-medium mb-1">
              Loaded models (GET /v1/models):
            </h3>
            <pre
              className="p-3 rounded text-xs overflow-auto"
              style={codeBlockStyle}
            >
              {JSON.stringify(modelsQuery.data, null, 2)}
            </pre>
          </div>
        )}
      </section>

      <section className="p-4 rounded border" style={cardStyle}>
        <h2 className="text-lg font-medium mb-2">Ollama</h2>
        <p className="text-sm opacity-70">
          Running on default http://localhost:11434
        </p>
        {ollama && (
          <p className="text-xs mt-1">
            Provider info: {JSON.stringify(ollama.capabilities)}
          </p>
        )}
      </section>
    </div>
  );
}
