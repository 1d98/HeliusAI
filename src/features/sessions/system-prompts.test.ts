import { describe, expect, test } from 'vitest';

import {
  DEFAULT_PROMPT,
  getSystemPrompt,
  getPresetDescriptionKey,
  getPresetLabelKey,
  getPromptKey,
  matchPresetByPrompt,
  PRESETS,
  PRESET_PROMPTS,
  resolvePresetBody,
  type PresetId,
} from './system-prompts';

describe('system-prompts', () => {
  test('PRESETS exposes the four documented presets in order', () => {
    expect(PRESETS.map((p) => p.id)).toEqual(['default', 'coder', 'translator', 'analyzer']);
  });

  test('getSystemPrompt falls back to canonical English when i18n has no key', () => {
    const translateMissing = (key: string, fallback?: string) => fallback ?? key;
    expect(getSystemPrompt('default', translateMissing)).toBe(PRESET_PROMPTS.default);
    expect(getSystemPrompt('coder', translateMissing)).toBe(PRESET_PROMPTS.coder);
    expect(getSystemPrompt('translator', translateMissing)).toBe(PRESET_PROMPTS.translator);
    expect(getSystemPrompt('analyzer', translateMissing)).toBe(PRESET_PROMPTS.analyzer);
  });

  test('getSystemPrompt uses the localized string when the dictionary has it', () => {
    const translateRu = (key: string, fallback?: string) => {
      const ru: Record<string, string> = {
        'prompt.default': 'RU: помощник',
        'prompt.coder': 'RU: кодер',
      };
      return ru[key] ?? fallback ?? key;
    };
    expect(getSystemPrompt('default', translateRu)).toBe('RU: помощник');
    expect(getSystemPrompt('coder', translateRu)).toBe('RU: кодер');
    expect(getSystemPrompt('translator', translateRu)).toBe(PRESET_PROMPTS.translator);
  });

  test('getSystemPrompt falls back to DEFAULT_PROMPT for unknown id', () => {
    const translate = (key: string) => key;
    const unknown = 'unknown' as PresetId;
    expect(getSystemPrompt(unknown, translate)).toBe(DEFAULT_PROMPT);
  });

  test('preset prompts are non-empty and distinct', () => {
    const ids: PresetId[] = ['default', 'coder', 'translator', 'analyzer'];
    const values = ids.map((id) => getSystemPrompt(id));
    for (const v of values) {
      expect(v.length).toBeGreaterThan(10);
    }
    expect(new Set(values).size).toBe(values.length);
  });

  test('key helpers produce stable strings', () => {
    expect(getPromptKey('default')).toBe('prompt.default');
    expect(getPresetLabelKey('coder')).toBe('preset.coder.label');
    expect(getPresetDescriptionKey('analyzer')).toBe('preset.analyzer.description');
  });

  test('matchPresetByPrompt identifies the active preset by exact text match', () => {
    expect(matchPresetByPrompt(null)).toBeNull();
    expect(matchPresetByPrompt(undefined)).toBeNull();
    expect(matchPresetByPrompt('')).toBeNull();
    // The default locale is 'en' so getSystemPrompt returns the
    // i18n-resolved English text, not the canonical PRESET_PROMPTS.
    expect(matchPresetByPrompt(getSystemPrompt('coder'))).toEqual({
      kind: 'built-in',
      id: 'coder',
    });
    expect(matchPresetByPrompt(`  ${getSystemPrompt('translator')}  `)).toEqual({
      kind: 'built-in',
      id: 'translator',
    });
    expect(matchPresetByPrompt('Custom instructions the user wrote')).toBeNull();
  });

  test('matchPresetByPrompt finds custom presets by exact body match', () => {
    const customs = [
      {
        id: 'cu1',
        name: 'Reviewer',
        description: null,
        body: 'You are a strict code reviewer.',
        created_at: 0,
        updated_at: 0,
      },
    ];
    expect(matchPresetByPrompt('You are a strict code reviewer.', customs)).toEqual({
      kind: 'custom',
      id: 'cu1',
    });
  });

  test('resolvePresetBody returns the localized text for built-ins and the raw body for customs', () => {
    const customs = [
      {
        id: 'cu1',
        name: 'Reviewer',
        description: null,
        body: 'You are a strict code reviewer.',
        created_at: 0,
        updated_at: 0,
      },
    ];
    const t = (key: string, fallback?: string) => fallback ?? key;
    expect(resolvePresetBody({ kind: 'built-in', id: 'coder' }, customs, t)).toBe(
      PRESET_PROMPTS.coder,
    );
    expect(resolvePresetBody({ kind: 'custom', id: 'cu1' }, customs, t)).toBe(
      'You are a strict code reviewer.',
    );
    expect(resolvePresetBody(null, customs, t)).toBeNull();
  });
});
