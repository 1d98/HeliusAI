import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

import type { ChatMetrics } from '@/features/chat/types';

export interface Session {
  id: string;
  title: string;
  provider_id: string;
  model_id: string;
  system_prompt: string | null;
  pinned: number;
  archived: number;
  created_at: number;
  updated_at: number;
}

export interface ChatMessage {
  id: string;
  role: 'system' | 'user' | 'assistant' | 'tool';
  content: string;
  created_at: number;
  tool_calls?: { id: string; name: string; args: Record<string, unknown> }[];
  tool_call_id?: string;
  name?: string;
  is_error?: boolean;
  thinking?: string;
  metrics?: ChatMetrics;
}

export const sessionsApi = {
  list: (includeArchived = false) =>
    invoke<Session[]>('list_sessions', { includeArchived }),
  get: (id: string) => invoke<Session | null>('get_session', { id }),
  create: (title: string, providerId: string, modelId: string, systemPrompt?: string) =>
    invoke<Session>('create_session', { title, providerId, modelId, systemPrompt }),
  update: (id: string, title?: string, systemPrompt?: string) =>
    invoke<void>('update_session', { id, title, systemPrompt }),
  pin: (id: string, pinned: boolean) => invoke<void>('pin_session', { id, pinned }),
  archive: (id: string, archived: boolean) =>
    invoke<void>('archive_session', { id, archived }),
  delete: (id: string) => invoke<void>('delete_session', { id }),
  listMessages: (sessionId: string) =>
    invoke<ChatMessage[]>('list_messages', { sessionId }),
  appendMessage: (sessionId: string, message: ChatMessage) =>
    invoke<void>('append_message', { sessionId, message }),
  export: (
    sessionId: string,
    format: 'markdown' | 'json',
    suggestedFilename?: string,
  ) =>
    invoke<{ path: string; bytes_written: number } | null>('export_session', {
      request: {
        session_id: sessionId,
        format,
        suggested_filename: suggestedFilename ?? null,
      },
    }),
};

export function onSessionsChanged(handler: () => void): Promise<UnlistenFn> {
  return listen('sessions://changed', () => handler());
}
