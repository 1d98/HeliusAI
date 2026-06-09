import { describe, expect, it } from 'vitest';

import { extractQuant } from '@/features/models/quant';

describe('extractQuant', () => {
  it('extracts Q4_K_M from typical gguf filename', () => {
    expect(extractQuant('qwen2.5-7b-instruct-q4_k_m.gguf')).toBe('Q4_K_M');
  });

  it('extracts Q5_K_S', () => {
    expect(extractQuant('llama-3.1-8b-instruct-q5_k_s.gguf')).toBe('Q5_K_S');
  });

  it('extracts Q8_0', () => {
    expect(extractQuant('gemma-3-1b-it-q8_0.gguf')).toBe('Q8_0');
  });

  it('extracts MXFP4', () => {
    expect(extractQuant('gpt-oss-20b-mxfp4.gguf')).toBe('MXFP4');
  });

  it('extracts IQ quants', () => {
    expect(extractQuant('model-iq2_xxs.gguf')).toBe('IQ2_XXS');
  });

  it('returns null when no quant found', () => {
    expect(extractQuant('README.md')).toBeNull();
    expect(extractQuant('config.json')).toBeNull();
  });

  it('returns null for empty string', () => {
    expect(extractQuant('')).toBeNull();
  });
});
