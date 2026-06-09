import { RotateCcw, Save } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';

import {
  DEFAULT_OLLAMA_CONFIG,
  useOllamaSettings,
  type OllamaConfig,
  type ThinkMode,
} from '@/features/providers/ollama-settings-store';
import { useT } from '@/i18n';
import { cn } from '@/lib/cn';

function validate(c: OllamaConfig, t: (k: string, fb?: string) => string): Record<string, string> {
  const errors: Record<string, string> = {};
  try {
    const u = new URL(c.base_url);
    if (!['http:', 'https:'].includes(u.protocol)) {
      errors.base_url = t('settings.ollama.errors.badProtocol');
    }
  } catch {
    errors.base_url = t('settings.ollama.errors.invalidUrl');
  }
  if (!Number.isFinite(c.request_timeout) || c.request_timeout < 5) {
    errors.request_timeout = t('settings.ollama.errors.minTimeout');
  } else if (c.request_timeout > 3600) {
    errors.request_timeout = t('settings.ollama.errors.maxTimeout');
  } else if (!Number.isInteger(c.request_timeout)) {
    errors.request_timeout = t('settings.errors.integer');
  }
  return errors;
}

export function OllamaSettings() {
  const t = useT();
  const { config, save, reset, load } = useOllamaSettings();

  // The store boots with defaults; pull persisted values once on mount.
  useEffect(() => {
    void load();
  }, [load]);

  const [baseUrl, setBaseUrl] = useState(config.base_url);
  const [timeout, setTimeout] = useState(String(config.request_timeout));
  const [thinkMode, setThinkMode] = useState<ThinkMode>(config.think_mode);
  const [errors, setErrors] = useState<Record<string, string>>({});
  const [saved, setSaved] = useState(false);

  // `useState` initializers only run on first render, so without this
  // sync the form would stay pinned to the defaults even after
  // `load()` resolves. Re-sync only when the store replaces the
  // config object (load / reset / save), not on every render.
  const lastSyncedRef = useRef<OllamaConfig>(config);
  useEffect(() => {
    if (lastSyncedRef.current === config) return;
    lastSyncedRef.current = config;
    setBaseUrl(config.base_url);
    setTimeout(String(config.request_timeout));
    setThinkMode(config.think_mode);
  }, [config]);

  const handleSave = async () => {
    const c: OllamaConfig = {
      base_url: baseUrl.trim(),
      request_timeout: Number(timeout),
      think_mode: thinkMode,
    };
    const newErrors = validate(c, t);
    if (Object.keys(newErrors).length > 0) {
      setErrors(newErrors);
      return;
    }
    setErrors({});
    await save(c);
    setSaved(true);
    window.setTimeout(() => setSaved(false), 1500);
  };

  const handleReset = async () => {
    const def = await reset();
    setBaseUrl(def.base_url);
    setTimeout(String(def.request_timeout));
    setThinkMode(def.think_mode);
    setErrors({});
  };

  return (
    <div className="space-y-3">
      <div
        className="p-3 rounded-md bg-blue-50 dark:bg-blue-950/30 border border-blue-200 dark:border-blue-900 text-xs text-blue-700 dark:text-blue-300"
        data-testid="ollama-intro"
      >
        {t('settings.ollama.intro')}
      </div>

      <div>
        <label className="text-sm font-medium text-zinc-700 dark:text-zinc-300 block mb-1">
          {t('settings.ollama.baseUrl')}
        </label>
        <input
          type="text"
          value={baseUrl}
          onChange={(e) => setBaseUrl(e.target.value)}
          className={cn(
            'w-full h-9 px-2.5 text-sm rounded-md border bg-white dark:bg-zinc-950 text-zinc-900 dark:text-zinc-100 focus:outline-none focus:ring-2 focus:ring-zinc-300 dark:focus:ring-zinc-700 focus:border-transparent transition font-mono',
            errors.base_url ? 'border-red-500' : 'border-zinc-200 dark:border-zinc-800',
          )}
          placeholder={DEFAULT_OLLAMA_CONFIG.base_url}
          data-testid="ollama-base-url"
        />
        {errors.base_url && (
          <p
            className="text-xs text-red-600 dark:text-red-400 mt-1"
            data-testid="ollama-base-url-error"
          >
            {errors.base_url}
          </p>
        )}
      </div>

      <div>
        <label className="text-sm font-medium text-zinc-700 dark:text-zinc-300 block mb-1">
          {t('settings.ollama.requestTimeout')}
        </label>
        <input
          type="text"
          inputMode="numeric"
          value={timeout}
          onChange={(e) => setTimeout(e.target.value)}
          className={cn(
            'w-full h-9 px-2.5 text-sm rounded-md border bg-white dark:bg-zinc-950 text-zinc-900 dark:text-zinc-100 focus:outline-none focus:ring-2 focus:ring-zinc-300 dark:focus:ring-zinc-700 focus:border-transparent transition',
            errors.request_timeout ? 'border-red-500' : 'border-zinc-200 dark:border-zinc-800',
          )}
          placeholder={String(DEFAULT_OLLAMA_CONFIG.request_timeout)}
          data-testid="ollama-timeout"
        />
        {errors.request_timeout && (
          <p
            className="text-xs text-red-600 dark:text-red-400 mt-1"
            data-testid="ollama-timeout-error"
          >
            {errors.request_timeout}
          </p>
        )}
      </div>

      <div>
        <label className="text-sm font-medium text-zinc-700 dark:text-zinc-300 block mb-1">
          {t('settings.ollama.thinkMode')}
        </label>
        <select
          value={thinkMode}
          onChange={(e) => setThinkMode(e.target.value as ThinkMode)}
          data-testid="ollama-think-mode"
          className="w-full h-9 px-2.5 text-sm rounded-md border border-zinc-200 dark:border-zinc-800 bg-white dark:bg-zinc-950 text-zinc-900 dark:text-zinc-100 focus:outline-none focus:ring-2 focus:ring-zinc-300 dark:focus:ring-zinc-700 focus:border-transparent transition"
        >
          <option value="auto">{t('settings.ollama.thinkModeAuto')}</option>
          <option value="on">{t('settings.ollama.thinkModeOn')}</option>
          <option value="off">{t('settings.ollama.thinkModeOff')}</option>
        </select>
        <p className="text-xs text-zinc-500 dark:text-zinc-400 mt-1">
          {t('settings.ollama.thinkModeHint')}
        </p>
      </div>

      <div className="flex items-center gap-2 pt-2 border-t border-zinc-200 dark:border-zinc-800">
        <button
          type="button"
          onClick={handleReset}
          data-testid="ollama-reset"
          className="h-9 px-3 inline-flex items-center gap-1.5 text-sm text-zinc-600 dark:text-zinc-400 hover:text-zinc-900 dark:hover:text-zinc-100 hover:bg-zinc-100 dark:hover:bg-zinc-800 rounded-md transition cursor-pointer focus:outline-none"
        >
          <RotateCcw size={14} /> {t('settings.sidecar.reset')}
        </button>
        <div className="flex-1" />
        {saved && (
          <span
            className="text-xs text-green-600 dark:text-green-400"
            data-testid="ollama-saved-feedback"
          >
            {t('settings.sidecar.saved')}
          </span>
        )}
        <button
          type="button"
          onClick={handleSave}
          data-testid="ollama-save"
          className="h-9 px-4 inline-flex items-center gap-1.5 text-sm rounded-md bg-zinc-900 dark:bg-zinc-100 text-zinc-50 dark:text-zinc-900 hover:bg-zinc-800 dark:hover:bg-zinc-200 active:scale-[0.98] transition cursor-pointer focus:outline-none"
        >
          <Save size={14} />
          <span>{t('common.save')}</span>
        </button>
      </div>
    </div>
  );
}
