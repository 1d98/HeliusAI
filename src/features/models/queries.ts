import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useEffect, useState } from 'react';

import {
  downloadApi,
  hfApi,
  modelsApi,
  onDownloadProgress,
  type DownloadStatus,
  type LocalModel,
} from './api';
import { useDownloadProgressStore } from './download-progress-store';

export function useLocalModels() {
  const qc = useQueryClient();
  useEffect(() => {
    const handler = () => qc.invalidateQueries({ queryKey: ['local-models'] });
    window.addEventListener('heliusai:local-models-changed', handler);
    return () => window.removeEventListener('heliusai:local-models-changed', handler);
  }, [qc]);
  return useQuery({
    queryKey: ['local-models'],
    queryFn: () => modelsApi.list(),
  });
}

export function useDeleteModel() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (id: string) => {
      if (import.meta.env.DEV) console.info('[Delete] deleting model:', id);
      return modelsApi.delete(id);
    },
    onSuccess: () => {
      if (import.meta.env.DEV) console.info('[Delete] success, invalidating local-models');
      qc.invalidateQueries({ queryKey: ['local-models'] });
      qc.refetchQueries({ queryKey: ['local-models'] });
    },
    onError: (e: unknown) => {
      console.error('[Delete] failed:', e);
    },
  });
}

export function useRegisterModel() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (params: {
      providerId: string;
      hfRepo: string | null;
      hfFile: string | null;
      filePath: string;
    }) =>
      modelsApi.register(
        params.providerId,
        params.hfRepo,
        params.hfFile,
        params.filePath,
      ),
    onSuccess: () => qc.invalidateQueries({ queryKey: ['local-models'] }),
  });
}

export function useHfSearch(query: string) {
  return useQuery({
    queryKey: ['hf-search', query],
    queryFn: () =>
      hfApi.search({
        query: query || undefined,
        library: 'gguf',
        sort: 'downloads',
        limit: 30,
      }),
    enabled: query.length > 0,
    staleTime: 60_000,
  });
}

export function useHfFiles(repo: string | null) {
  return useQuery({
    queryKey: ['hf-files', repo],
    queryFn: () => hfApi.files(repo!),
    enabled: !!repo,
    staleTime: 5 * 60_000,
  });
}

export function useStartDownload() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (params: {
      id: string;
      hfRepo: string;
      hfFile: string;
      destPath: string;
      hfToken?: string;
      resumeFrom?: number;
    }) =>
      downloadApi.start(params).then(() => {
        useDownloadProgressStore
          .getState()
          .addQueued(params.id, params.hfRepo, params.hfFile);
      }),
    onSuccess: () => {
      qc.invalidateQueries({ queryKey: ['local-models'] });
    },
    onError: (e: unknown) => {
      console.error('[Download] failed:', e);
    },
  });
}

export function usePauseDownload() {
  return useMutation({
    mutationFn: (id: string) => downloadApi.pause(id),
  });
}

export function useResumeDownload() {
  return useMutation({
    mutationFn: (id: string) => downloadApi.resume(id),
  });
}

export function useCancelDownload() {
  return useMutation({
    mutationFn: (id: string) => downloadApi.cancel(id),
  });
}

export function useDownloadProgress(): Map<string, DownloadStatus> {
  const [progress, setProgress] = useState<Map<string, DownloadStatus>>(new Map());
  useEffect(() => {
    const unlistenPromise = onDownloadProgress((status) => {
      setProgress((prev) => {
        const next = new Map(prev);
        next.set(status.id, status);
        if (
          status.state === 'completed' ||
          status.state === 'cancelled' ||
          status.state === 'failed'
        ) {
          setTimeout(() => {
            setProgress((cur) => {
              const n = new Map(cur);
              n.delete(status.id);
              return n;
            });
          }, 3000);
        }
        return next;
      });
    });
    return () => {
      unlistenPromise.then((u) => u());
    };
  }, []);
  return progress;
}

export type { LocalModel, DownloadStatus };
