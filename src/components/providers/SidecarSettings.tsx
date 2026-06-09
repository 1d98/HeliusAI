import { RotateCcw, Save } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';

import {
  DEFAULT_SIDECAR_SETTINGS,
  useSidecarSettings,
  type SidecarSettings as Settings,
} from '@/features/sidecar/settings-store';
import { useT } from '@/i18n';
import { cn } from '@/lib/cn';

interface FieldProps {
  label: string;
  hint?: string;
  error?: string | null;
  children: React.ReactNode;
}

function Field({ label, hint, error, children }: FieldProps) {
  return (
    <div>
      <label className="text-sm font-medium text-zinc-700 dark:text-zinc-300 block mb-1">
        {label}
      </label>
      {children}
      {error ? (
        <p className="text-xs text-red-600 dark:text-red-400 mt-1">{error}</p>
      ) : hint ? (
        <p className="text-xs text-zinc-500 dark:text-zinc-400 mt-1">{hint}</p>
      ) : null}
    </div>
  );
}

const inputCls =
  'w-full h-9 px-2.5 text-sm rounded-md border border-zinc-200 dark:border-zinc-800 bg-white dark:bg-zinc-950 text-zinc-900 dark:text-zinc-100 focus:outline-none focus:ring-2 focus:ring-zinc-300 dark:focus:ring-zinc-700 focus:border-transparent transition';

type NumericKey = Exclude<keyof Settings, 'extra_args'>;

export function SidecarSettings() {
  const t = useT();
  const { settings, save, reset, load } = useSidecarSettings();

  // The zustand store initializes with defaults (the persisted values
  // live in the DB and are not in the JS bundle). Kick off a load
  // once on mount so the form reflects what's actually persisted.
  useEffect(() => {
    void load();
  }, [load]);

  // Use STRING inputs so the user can type freely, including empty,
  // negative (for gpu_layers), or transient invalid values. We
  // validate only on Save so HTML min/max attributes don't silently
  // strip characters the user is mid-way through typing.
  const [draft, setDraft] = useState<Record<NumericKey, string>>(() => ({
    context_size: String(settings.context_size),
    gpu_layers: String(settings.gpu_layers),
    batch_size: String(settings.batch_size),
    threads: String(settings.threads),
  }));
  const [extraArgs, setExtraArgs] = useState(settings.extra_args);
  const [errors, setErrors] = useState<Record<string, string | null>>({});
  const [saved, setSaved] = useState(false);

  // `useState` initializers only run on first render, so the draft
  // would stay pinned to the defaults even after `load()` resolves.
  // Re-sync whenever the underlying store settings change — but only
  // when the settings object itself is a new reference (load / reset
  // / save), not on every parent re-render.
  const lastSyncedRef = useRef<Settings>(settings);
  useEffect(() => {
    if (lastSyncedRef.current === settings) return;
    lastSyncedRef.current = settings;
    setDraft({
      context_size: String(settings.context_size),
      gpu_layers: String(settings.gpu_layers),
      batch_size: String(settings.batch_size),
      threads: String(settings.threads),
    });
    setExtraArgs(settings.extra_args);
  }, [settings]);

  const handleSave = async () => {
    const newErrors: Record<string, string | null> = {};

    const cs = Number(draft.context_size);
    if (!Number.isFinite(cs) || cs < 128) {
      newErrors.context_size = t('settings.errors.minContext');
    } else if (cs > 1_048_576) {
      newErrors.context_size = t('settings.errors.maxContext');
    } else if (!Number.isInteger(cs)) {
      newErrors.context_size = t('settings.errors.integer');
    }

    const gl = Number(draft.gpu_layers);
    if (!Number.isFinite(gl) || gl < -1) {
      newErrors.gpu_layers = t('settings.errors.minGpu');
    } else if (gl > 999) {
      newErrors.gpu_layers = t('settings.errors.maxGpu');
    } else if (!Number.isInteger(gl)) {
      newErrors.gpu_layers = t('settings.errors.integer');
    }

    const bs = Number(draft.batch_size);
    if (!Number.isFinite(bs) || bs < 32) {
      newErrors.batch_size = t('settings.errors.minBatch');
    } else if (bs > 8192) {
      newErrors.batch_size = t('settings.errors.maxBatch');
    } else if (!Number.isInteger(bs)) {
      newErrors.batch_size = t('settings.errors.integer');
    }

    const th = Number(draft.threads);
    if (!Number.isFinite(th) || th < 0) {
      newErrors.threads = t('settings.errors.minThreads');
    } else if (th > 128) {
      newErrors.threads = t('settings.errors.maxThreads');
    } else if (!Number.isInteger(th)) {
      newErrors.threads = t('settings.errors.integer');
    }

    if (Object.values(newErrors).some((e) => e != null)) {
      setErrors(newErrors);
      return;
    }

    setErrors({});
    const validated: Settings = {
      context_size: cs,
      gpu_layers: gl,
      batch_size: bs,
      threads: th,
      extra_args: extraArgs.trim(),
    };
    await save(validated);
    setSaved(true);
    window.setTimeout(() => setSaved(false), 1500);
  };

  const handleReset = async () => {
    const def = await reset();
    setDraft({
      context_size: String(def.context_size),
      gpu_layers: String(def.gpu_layers),
      batch_size: String(def.batch_size),
      threads: String(def.threads),
    });
    setExtraArgs(def.extra_args);
    setErrors({});
  };

  return (
    <div className="space-y-3">
      <div
        className="p-3 rounded-md bg-blue-50 dark:bg-blue-950/30 border border-blue-200 dark:border-blue-900 text-xs text-blue-700 dark:text-blue-300"
        data-testid="sidecar-intro"
      >
        {t('settings.sidecar.intro')}
      </div>
      <Field
        label={t('settings.contextSize')}
        hint={t('settings.sidecar.hint.contextSize')}
        error={errors.context_size}
      >
        <input
          type="text"
          inputMode="numeric"
          value={draft.context_size}
          onChange={(e) => setDraft({ ...draft, context_size: e.target.value })}
          className={cn(inputCls, errors.context_size && 'border-red-500')}
          placeholder={String(DEFAULT_SIDECAR_SETTINGS.context_size)}
          data-testid="sidecar-context-size"
        />
      </Field>
      <Field
        label={t('settings.gpuLayers')}
        hint={t('settings.sidecar.hint.gpuLayers')}
        error={errors.gpu_layers}
      >
        <input
          type="text"
          inputMode="numeric"
          value={draft.gpu_layers}
          onChange={(e) => setDraft({ ...draft, gpu_layers: e.target.value })}
          className={cn(inputCls, errors.gpu_layers && 'border-red-500')}
          placeholder={String(DEFAULT_SIDECAR_SETTINGS.gpu_layers)}
          data-testid="sidecar-gpu-layers"
        />
      </Field>
      <Field
        label={t('settings.batchSize')}
        hint={t('settings.sidecar.hint.batchSize')}
        error={errors.batch_size}
      >
        <input
          type="text"
          inputMode="numeric"
          value={draft.batch_size}
          onChange={(e) => setDraft({ ...draft, batch_size: e.target.value })}
          className={cn(inputCls, errors.batch_size && 'border-red-500')}
          placeholder={String(DEFAULT_SIDECAR_SETTINGS.batch_size)}
          data-testid="sidecar-batch-size"
        />
      </Field>
      <Field
        label={t('settings.threads')}
        hint={t('settings.sidecar.hint.threads')}
        error={errors.threads}
      >
        <input
          type="text"
          inputMode="numeric"
          value={draft.threads}
          onChange={(e) => setDraft({ ...draft, threads: e.target.value })}
          className={cn(inputCls, errors.threads && 'border-red-500')}
          placeholder={String(DEFAULT_SIDECAR_SETTINGS.threads)}
          data-testid="sidecar-threads"
        />
      </Field>
      <Field
        label={t('settings.extraArgs')}
        hint={t('settings.sidecar.hint.extraArgs')}
      >
        <input
          type="text"
          value={extraArgs}
          onChange={(e) => setExtraArgs(e.target.value)}
          placeholder={t('settings.sidecar.placeholder.extraArgs')}
          className={cn(inputCls, 'font-mono')}
          data-testid="sidecar-extra-args"
        />
      </Field>

      <div className="flex items-center gap-2 pt-2 border-t border-zinc-200 dark:border-zinc-800">
        <button
          type="button"
          onClick={handleReset}
          data-testid="sidecar-reset"
          className="h-9 px-3 inline-flex items-center gap-1.5 text-sm text-zinc-600 dark:text-zinc-400 hover:text-zinc-900 dark:hover:text-zinc-100 hover:bg-zinc-100 dark:hover:bg-zinc-800 rounded-md transition cursor-pointer focus:outline-none"
        >
          <RotateCcw size={14} /> {t('settings.sidecar.reset')}
        </button>
        <div className="flex-1" />
        {saved && (
          <span
            className="text-xs text-green-600 dark:text-green-400"
            data-testid="sidecar-saved-feedback"
          >
            {t('settings.sidecar.saved')}
          </span>
        )}
        <button
          type="button"
          onClick={handleSave}
          data-testid="sidecar-save"
          className="h-9 px-4 inline-flex items-center gap-1.5 text-sm rounded-md bg-zinc-900 dark:bg-zinc-100 text-zinc-50 dark:text-zinc-900 hover:bg-zinc-800 dark:hover:bg-zinc-200 active:scale-[0.98] transition cursor-pointer focus:outline-none"
        >
          <Save size={14} />
          <span>{t('common.save')}</span>
        </button>
      </div>
    </div>
  );
}
