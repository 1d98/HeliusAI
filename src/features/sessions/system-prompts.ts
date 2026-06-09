import type { CustomSystemPrompt } from './system-prompts-api';
import type { ComponentType } from 'react';


import { t } from '@/i18n';

export type PresetId = 'default' | 'coder' | 'translator' | 'analyzer';

export type PresetIconName = 'MessageCircle' | 'Code' | 'Languages' | 'BarChart';

export interface Preset {
  id: PresetId;
  icon: PresetIconName;
}

export const PRESETS: Preset[] = [
  { id: 'default', icon: 'MessageCircle' },
  { id: 'coder', icon: 'Code' },
  { id: 'translator', icon: 'Languages' },
  { id: 'analyzer', icon: 'BarChart' },
];

const PROMPT_KEYS: Record<PresetId, string> = {
  default: 'prompt.default',
  coder: 'prompt.coder',
  translator: 'prompt.translator',
  analyzer: 'prompt.analyzer',
};

export const DEFAULT_PROMPT =
  'You are HeliusAI, a helpful local-first assistant. Be concise, accurate, and friendly.';

export const PRESET_PROMPTS: Record<PresetId, string> = {
  default: DEFAULT_PROMPT,
  coder:
    'You are a senior software engineer. Provide clean, production-ready code with minimal explanation. Prefer idiomatic patterns, include error handling, and call out edge cases only when relevant.',
  translator:
    'You are a professional translator. Preserve tone, idioms, and formatting. Reply in the target language only unless the user asks for a side-by-side comparison.',
  analyzer:
    'You are a data analyst. Answer with structured, quantitative reasoning. Use tables, lists, and concrete numbers when possible. Show your assumptions.',
};

export function getSystemPrompt(
  id: PresetId,
  translate: (key: string, fallback?: string) => string = t,
): string {
  const key = PROMPT_KEYS[id];
  const localized = key ? translate(key, PRESET_PROMPTS[id]) : null;
  if (localized && localized !== key) return localized;
  return PRESET_PROMPTS[id] ?? DEFAULT_PROMPT;
}

export function getPresetLabelKey(id: PresetId): string {
  return `preset.${id}.label`;
}

export function getPresetDescriptionKey(id: PresetId): string {
  return `preset.${id}.description`;
}

export function getPromptKey(id: PresetId): string {
  return PROMPT_KEYS[id];
}

export type PresetIconComponent = ComponentType<{ size?: number; className?: string }>;

/**
 * A row that the picker renders: either a built-in `PresetId` or
 * a user-defined custom preset (keyed by its UUID string).
 */
export type PickerPresetRow =
  | { kind: 'built-in'; id: PresetId; icon: PresetIconName }
  | { kind: 'custom'; preset: CustomSystemPrompt };

export function matchPresetByPrompt(
  currentPrompt: string | null | undefined,
  customs: CustomSystemPrompt[] = [],
): { kind: 'built-in'; id: PresetId } | { kind: 'custom'; id: string } | null {
  if (!currentPrompt) return null;
  const trimmed = currentPrompt.trim();
  if (!trimmed) return null;
  for (const id of PRESETS.map((p) => p.id)) {
    if (getSystemPrompt(id).trim() === trimmed) return { kind: 'built-in', id };
  }
  for (const c of customs) {
    if (c.body.trim() === trimmed) return { kind: 'custom', id: c.id };
  }
  return null;
}

/**
 * Resolve a currently-active preset row (built-in or custom) and
 * return the body that should populate the session's
 * `system_prompt` field. For `null` (i.e. nothing matched), the
 * caller treats the chat as having a free-form custom prompt.
 */
export function resolvePresetBody(
  row:
    | { kind: 'built-in'; id: PresetId }
    | { kind: 'custom'; id: string }
    | null,
  customs: CustomSystemPrompt[],
  translate: (key: string, fallback?: string) => string = t,
): string | null {
  if (!row) return null;
  if (row.kind === 'built-in') return getSystemPrompt(row.id, translate);
  const c = customs.find((p) => p.id === row.id);
  return c?.body ?? null;
}

