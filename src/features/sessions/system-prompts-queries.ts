import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';

import {
  systemPromptsApi,
  type CustomSystemPrompt,
} from './system-prompts-api';

const KEY = ['system-prompts', 'custom'] as const;

export function useCustomSystemPrompts() {
  return useQuery({
    queryKey: KEY,
    queryFn: () => systemPromptsApi.list(),
    staleTime: 30_000,
  });
}

export function useAddSystemPrompt() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (input: { name: string; description: string | null; body: string }) =>
      systemPromptsApi.add(input.name, input.description, input.body),
    onSuccess: () => qc.invalidateQueries({ queryKey: KEY }),
  });
}

export function useUpdateSystemPrompt() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (input: {
      id: string;
      name: string;
      description: string | null;
      body: string;
    }) => systemPromptsApi.update(input.id, input.name, input.description, input.body),
    onSuccess: () => qc.invalidateQueries({ queryKey: KEY }),
  });
}

export function useDeleteSystemPrompt() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (id: string) => systemPromptsApi.remove(id),
    onSuccess: () => qc.invalidateQueries({ queryKey: KEY }),
  });
}

export type { CustomSystemPrompt };
