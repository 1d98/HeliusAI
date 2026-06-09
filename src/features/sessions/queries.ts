import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useEffect } from 'react';

import { onSessionsChanged, sessionsApi, type Session } from './api';
import { useSessionsStore } from './store';

export function useSessions(includeArchived = false) {
  const qc = useQueryClient();
  useEffect(() => {
    const unlisten = onSessionsChanged(() =>
      qc.invalidateQueries({ queryKey: ['sessions'] }),
    );
    return () => {
      unlisten.then((u) => u());
    };
  }, [qc]);
  return useQuery({
    queryKey: ['sessions', includeArchived],
    queryFn: () => sessionsApi.list(includeArchived),
  });
}

export function useCreateSession() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (params: {
      title: string;
      providerId: string;
      modelId: string;
      systemPrompt?: string;
    }) =>
      sessionsApi.create(
        params.title,
        params.providerId,
        params.modelId,
        params.systemPrompt,
      ),
    onSuccess: () => qc.invalidateQueries({ queryKey: ['sessions'] }),
  });
}

export function useRenameSession() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (params: { id: string; title: string }) =>
      sessionsApi.update(params.id, params.title),
    onSuccess: () => qc.invalidateQueries({ queryKey: ['sessions'] }),
  });
}

export function usePinSession() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (params: { id: string; pinned: boolean }) =>
      sessionsApi.pin(params.id, params.pinned),
    onSuccess: () => qc.invalidateQueries({ queryKey: ['sessions'] }),
  });
}

export function useArchiveSession() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (params: { id: string; archived: boolean }) =>
      sessionsApi.archive(params.id, params.archived),
    onSuccess: () => qc.invalidateQueries({ queryKey: ['sessions'] }),
  });
}

export function useDeleteSession() {
  const qc = useQueryClient();
  const setActiveSessionId = useSessionsStore((s) => s.setActiveSessionId);
  return useMutation({
    mutationFn: (id: string) => sessionsApi.delete(id),
    onSuccess: (_data, id) => {
      qc.invalidateQueries({ queryKey: ['sessions'] });
      qc.removeQueries({ queryKey: ['session', id] });
      qc.removeQueries({ queryKey: ['messages', id] });
      if (useSessionsStore.getState().activeSessionId === id) {
        setActiveSessionId(null);
      }
    },
  });
}

export type { Session };
