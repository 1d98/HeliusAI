import { invoke } from '@tauri-apps/api/core';

export interface CustomSystemPrompt {
  id: string;
  name: string;
  description: string | null;
  body: string;
  created_at: number;
  updated_at: number;
}

export const systemPromptsApi = {
  list: () => invoke<CustomSystemPrompt[]>('list_system_prompts'),
  add: (name: string, description: string | null, body: string) =>
    invoke<CustomSystemPrompt>('add_system_prompt', { name, description, body }),
  update: (id: string, name: string, description: string | null, body: string) =>
    invoke<CustomSystemPrompt>('update_system_prompt', {
      id,
      name,
      description,
      body,
    }),
  remove: (id: string) => invoke<void>('delete_system_prompt', { id }),
};
