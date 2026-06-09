import { useQuery, useQueryClient } from '@tanstack/react-query';
import {
  BarChart,
  Check,
  Code,
  Edit3,
  Languages,
  MessageCircle,
  Pencil,
  Plus,
  Settings2,
  Sparkles,
  Trash2,
  X,
} from 'lucide-react';
import { useEffect, useRef, useState } from 'react';

import { InlineConfirm } from '@/components/ui/InlineConfirm';
import { toast } from '@/components/ui/toast-store';
import { sessionsApi } from '@/features/sessions/api';
import { useSessionsStore } from '@/features/sessions/store';
import {
  getSystemPrompt,
  matchPresetByPrompt,
  PRESETS,
  resolvePresetBody,
  type PresetId,
  type PresetIconName,
} from '@/features/sessions/system-prompts';
import {
  useAddSystemPrompt,
  useCustomSystemPrompts,
  useDeleteSystemPrompt,
  useUpdateSystemPrompt,
  type CustomSystemPrompt,
} from '@/features/sessions/system-prompts-queries';
import { useT } from '@/i18n';
import { cn } from '@/lib/cn';

const ICONS: Record<PresetIconName, typeof MessageCircle> = {
  MessageCircle,
  Code,
  Languages,
  BarChart,
};

/**
 * Modal for editing the prompt body of the *current* session without
 * saving it as a custom preset. The textarea is pre-filled with the
 * current `system_prompt`. Saving calls `sessionsApi.update`.
 */
function SessionPromptModal({
  initialValue,
  onClose,
  onSave,
}: {
  initialValue: string;
  onClose: () => void;
  onSave: (value: string) => Promise<void>;
}) {
  const t = useT();
  const [value, setValue] = useState(initialValue);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
  }, [onClose]);

  const save = async () => {
    await onSave(value);
  };

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label={t('preset.edit.title', 'Edit system prompt')}
      className="fixed inset-0 z-[60] flex items-center justify-center p-4 bg-zinc-900/40 backdrop-blur-sm"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div
        data-testid="preset-edit-modal"
        className="w-full max-w-lg rounded-lg border border-zinc-200 dark:border-zinc-800 bg-white dark:bg-zinc-900 shadow-2xl p-4 space-y-3"
      >
        <div className="flex items-center justify-between">
          <h2 className="text-sm font-semibold text-zinc-900 dark:text-zinc-100">
            {t('preset.edit.title', 'Edit system prompt')}
          </h2>
          <button
            type="button"
            onClick={onClose}
            aria-label={t('common.close', 'Close')}
            className="h-7 w-7 inline-flex items-center justify-center rounded-md text-zinc-500 dark:text-zinc-400 hover:bg-zinc-100 dark:hover:bg-zinc-800 cursor-pointer focus:outline-none"
          >
            <X size={14} aria-hidden />
          </button>
        </div>
        <textarea
          autoFocus
          value={value}
          onChange={(e) => setValue(e.target.value)}
          placeholder={t('preset.edit.placeholder', 'You are a helpful AI assistant…')}
          rows={8}
          data-testid="preset-edit-textarea"
          className="w-full px-3 py-2 rounded-md border border-zinc-200 dark:border-zinc-800 bg-zinc-50 dark:bg-zinc-950 text-sm text-zinc-900 dark:text-zinc-100 placeholder:text-zinc-400 dark:placeholder:text-zinc-500 focus:outline-none focus:ring-2 focus:ring-zinc-300 dark:focus:ring-zinc-700 resize-y"
        />
        <p className="text-xs text-zinc-500 dark:text-zinc-400">
          {t(
            'preset.edit.hint',
            'Applied to the current chat only. Switch back to a preset to overwrite.',
          )}
        </p>
        <div className="flex justify-end gap-2">
          <button
            type="button"
            onClick={onClose}
            data-testid="preset-edit-cancel"
            className="h-8 px-3 rounded-md text-sm text-zinc-700 dark:text-zinc-300 hover:bg-zinc-100 dark:hover:bg-zinc-800 cursor-pointer focus:outline-none"
          >
            {t('common.cancel', 'Cancel')}
          </button>
          <button
            type="button"
            onClick={save}
            disabled={!value.trim()}
            data-testid="preset-edit-save"
            className="h-8 px-3 rounded-md text-sm font-medium bg-zinc-900 dark:bg-zinc-100 text-zinc-50 dark:text-zinc-900 hover:opacity-90 cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed focus:outline-none"
          >
            {t('common.save', 'Save')}
          </button>
        </div>
      </div>
    </div>
  );
}

/**
 * Modal for creating or editing a *named, persistent* custom preset.
 * If `editing` is null, the modal acts as a "new preset" form. If
 * set, the fields are pre-filled and saving updates the existing row.
 */
function PresetFormModal({
  editing,
  onClose,
}: {
  editing: CustomSystemPrompt | null;
  onClose: () => void;
}) {
  const t = useT();
  const add = useAddSystemPrompt();
  const update = useUpdateSystemPrompt();
  const [name, setName] = useState(editing?.name ?? '');
  const [description, setDescription] = useState(editing?.description ?? '');
  const [body, setBody] = useState(editing?.body ?? '');
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
  }, [onClose]);

  const save = async () => {
    if (!name.trim() || !body.trim()) {
      setError(t('preset.manage.requiredFields', 'Name and body are required.'));
      return;
    }
    setError(null);
    try {
      if (editing) {
        await update.mutateAsync({
          id: editing.id,
          name: name.trim(),
          description: description.trim() || null,
          body,
        });
      } else {
        await add.mutateAsync({
          name: name.trim(),
          description: description.trim() || null,
          body,
        });
      }
      onClose();
    } catch (e) {
      setError(String(e));
    }
  };

  const pending = add.isPending || update.isPending;

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label={editing ? t('preset.manage.editTitle', 'Edit preset') : t('preset.manage.addTitle', 'New preset')}
      className="fixed inset-0 z-[60] flex items-center justify-center p-4 bg-zinc-900/40 backdrop-blur-sm"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="w-full max-w-lg rounded-lg border border-zinc-200 dark:border-zinc-800 bg-white dark:bg-zinc-900 shadow-2xl p-4 space-y-3">
        <div className="flex items-center justify-between">
          <h2 className="text-sm font-semibold text-zinc-900 dark:text-zinc-100">
            {editing
              ? t('preset.manage.editTitle', 'Edit preset')
              : t('preset.manage.addTitle', 'New preset')}
          </h2>
          <button
            type="button"
            onClick={onClose}
            aria-label={t('common.close', 'Close')}
            className="h-7 w-7 inline-flex items-center justify-center rounded-md text-zinc-500 dark:text-zinc-400 hover:bg-zinc-100 dark:hover:bg-zinc-800 cursor-pointer focus:outline-none"
          >
            <X size={14} aria-hidden />
          </button>
        </div>
        <div>
          <label className="block text-xs text-zinc-500 dark:text-zinc-400 mb-1">
            {t('preset.manage.name', 'Name')}
          </label>
          <input
            type="text"
            value={name}
            onChange={(e) => setName(e.target.value)}
            maxLength={64}
            data-testid="preset-form-name"
            className="w-full px-3 py-1.5 rounded-md border border-zinc-200 dark:border-zinc-800 bg-zinc-50 dark:bg-zinc-950 text-sm text-zinc-900 dark:text-zinc-100 focus:outline-none focus:ring-2 focus:ring-zinc-300 dark:focus:ring-zinc-700"
          />
        </div>
        <div>
          <label className="block text-xs text-zinc-500 dark:text-zinc-400 mb-1">
            {t('preset.manage.description', 'Short description')}
          </label>
          <input
            type="text"
            value={description}
            onChange={(e) => setDescription(e.target.value)}
            maxLength={120}
            data-testid="preset-form-description"
            className="w-full px-3 py-1.5 rounded-md border border-zinc-200 dark:border-zinc-800 bg-zinc-50 dark:bg-zinc-950 text-sm text-zinc-900 dark:text-zinc-100 focus:outline-none focus:ring-2 focus:ring-zinc-300 dark:focus:ring-zinc-700"
          />
        </div>
        <div>
          <label className="block text-xs text-zinc-500 dark:text-zinc-400 mb-1">
            {t('preset.manage.body', 'Prompt body')}
          </label>
          <textarea
            value={body}
            onChange={(e) => setBody(e.target.value)}
            rows={8}
            data-testid="preset-form-body"
            className="w-full px-3 py-2 rounded-md border border-zinc-200 dark:border-zinc-800 bg-zinc-50 dark:bg-zinc-950 text-sm text-zinc-900 dark:text-zinc-100 placeholder:text-zinc-400 dark:placeholder:text-zinc-500 focus:outline-none focus:ring-2 focus:ring-zinc-300 dark:focus:ring-zinc-700 resize-y"
          />
        </div>
        {error && (
          <p className="text-xs text-red-600 dark:text-red-400" data-testid="preset-form-error">
            {error}
          </p>
        )}
        <div className="flex justify-end gap-2">
          <button
            type="button"
            onClick={onClose}
            disabled={pending}
            className="h-8 px-3 rounded-md text-sm text-zinc-700 dark:text-zinc-300 hover:bg-zinc-100 dark:hover:bg-zinc-800 cursor-pointer focus:outline-none disabled:opacity-50"
          >
            {t('common.cancel', 'Cancel')}
          </button>
          <button
            type="button"
            onClick={save}
            disabled={pending || !name.trim() || !body.trim()}
            data-testid="preset-form-save"
            className="h-8 px-3 rounded-md text-sm font-medium bg-zinc-900 dark:bg-zinc-100 text-zinc-50 dark:text-zinc-900 hover:opacity-90 cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed focus:outline-none"
          >
            {pending ? t('common.loading', 'Loading…') : t('common.save', 'Save')}
          </button>
        </div>
      </div>
    </div>
  );
}

/**
 * The "Manage presets" modal: lists built-in and custom presets with
 * edit/delete actions for the custom ones, and a "New preset" button
 * at the top.
 */
function ManagePresetsModal({
  customs,
  onClose,
  onEdit,
  onNew,
}: {
  customs: CustomSystemPrompt[];
  onClose: () => void;
  onEdit: (p: CustomSystemPrompt) => void;
  onNew: () => void;
}) {
  const t = useT();
  const remove = useDeleteSystemPrompt();

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
  }, [onClose]);

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label={t('preset.manage.title', 'System prompt presets')}
      className="fixed inset-0 z-[60] flex items-center justify-center p-4 bg-zinc-900/40 backdrop-blur-sm"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div
        data-testid="preset-manage-modal"
        className="w-full max-w-lg max-h-[80vh] flex flex-col rounded-lg border border-zinc-200 dark:border-zinc-800 bg-white dark:bg-zinc-900 shadow-2xl"
      >
        <div className="flex items-center justify-between p-4 border-b border-zinc-200 dark:border-zinc-800">
          <h2 className="text-sm font-semibold text-zinc-900 dark:text-zinc-100">
            {t('preset.manage.title', 'System prompt presets')}
          </h2>
          <div className="flex items-center gap-1">
            <button
              type="button"
              onClick={onNew}
              data-testid="preset-manage-new"
              className="h-7 px-2.5 inline-flex items-center gap-1 rounded-md text-xs font-medium bg-zinc-900 dark:bg-zinc-100 text-zinc-50 dark:text-zinc-900 hover:opacity-90 cursor-pointer focus:outline-none"
            >
              <Plus size={12} aria-hidden />
              <span>{t('preset.manage.add', 'New preset')}</span>
            </button>
            <button
              type="button"
              onClick={onClose}
              aria-label={t('common.close', 'Close')}
              className="h-7 w-7 inline-flex items-center justify-center rounded-md text-zinc-500 dark:text-zinc-400 hover:bg-zinc-100 dark:hover:bg-zinc-800 cursor-pointer focus:outline-none"
            >
              <X size={14} aria-hidden />
            </button>
          </div>
        </div>
        <div className="flex-1 overflow-y-auto p-2 space-y-3">
          <section>
            <div className="px-2.5 py-1 text-[10px] uppercase tracking-wider text-zinc-500 dark:text-zinc-400 font-medium">
              {t('preset.manage.builtIn', 'Built-in')}
            </div>
            {PRESETS.map((p) => {
              const Icon = ICONS[p.icon];
              return (
                <div
                  key={p.id}
                  className="flex items-start gap-2 px-2.5 py-1.5 rounded-md text-sm text-zinc-700 dark:text-zinc-300"
                  data-testid={`manage-preset-builtin-${p.id}`}
                >
                  <Icon
                    size={14}
                    className="mt-0.5 shrink-0 text-zinc-500 dark:text-zinc-400"
                  />
                  <div className="flex-1 min-w-0">
                    <div className="font-medium">{t(`preset.${p.id}.label`, p.id)}</div>
                    <div className="text-xs text-zinc-500 dark:text-zinc-400 truncate">
                      {t(`preset.${p.id}.description`, '')}
                    </div>
                  </div>
                  <span className="text-[10px] uppercase tracking-wider text-zinc-400 dark:text-zinc-500 shrink-0 mt-0.5">
                    {t('preset.manage.builtIn', 'Built-in')}
                  </span>
                </div>
              );
            })}
          </section>
          <section>
            <div className="px-2.5 py-1 text-[10px] uppercase tracking-wider text-zinc-500 dark:text-zinc-400 font-medium flex items-center justify-between">
              <span>{t('preset.manage.custom', 'Custom')}</span>
              <span className="font-mono">{customs.length}</span>
            </div>
            {customs.length === 0 ? (
              <div className="px-2.5 py-3 text-sm text-zinc-500 dark:text-zinc-400">
                {t('preset.manage.empty', 'No custom presets yet')}
              </div>
            ) : (
              customs.map((p) => (
                <div
                  key={p.id}
                  className="flex items-start gap-2 px-2.5 py-1.5 rounded-md text-sm text-zinc-700 dark:text-zinc-300 hover:bg-zinc-100 dark:hover:bg-zinc-800 group"
                  data-testid={`manage-preset-custom-${p.id}`}
                >
                  <Sparkles
                    size={14}
                    className="mt-0.5 shrink-0 text-zinc-500 dark:text-zinc-400"
                  />
                  <div className="flex-1 min-w-0">
                    <div className="font-medium truncate">{p.name}</div>
                    {p.description && (
                      <div className="text-xs text-zinc-500 dark:text-zinc-400 truncate">
                        {p.description}
                      </div>
                    )}
                  </div>
                  <div className="flex items-center gap-0.5 shrink-0 mt-0.5 opacity-0 group-hover:opacity-100 transition">
                    <button
                      type="button"
                      onClick={() => onEdit(p)}
                      aria-label={t('common.edit', 'Edit')}
                      data-testid={`manage-preset-edit-${p.id}`}
                      className="h-6 w-6 inline-flex items-center justify-center rounded text-zinc-500 dark:text-zinc-400 hover:text-zinc-900 dark:hover:text-zinc-100 hover:bg-zinc-200 dark:hover:bg-zinc-700 cursor-pointer focus:outline-none"
                    >
                      <Pencil size={12} aria-hidden />
                    </button>
                    <InlineConfirm
                      triggerIcon={Trash2}
                      triggerLabel={t('common.delete', 'Delete')}
                      confirmLabel={t('preset.manage.deleteConfirm', { name: p.name }, 'Delete preset "{{name}}"?')}
                      variant="danger"
                      onConfirm={async () => {
                        try {
                          await remove.mutateAsync(p.id);
                        } catch (e) {
                          toast.error(t('common.error', 'Error'), String(e));
                        }
                      }}
                      isPending={remove.isPending && remove.variables === p.id}
                    />
                  </div>
                </div>
              ))
            )}
          </section>
        </div>
      </div>
    </div>
  );
}

export function SystemPromptPreset() {
  const t = useT();
  const activeSessionId = useSessionsStore((s) => s.activeSessionId);
  const qc = useQueryClient();
  const [applying, setApplying] = useState<string | null>(null);
  const [open, setOpen] = useState(false);
  const [editingSession, setEditingSession] = useState(false);
  const [editingPreset, setEditingPreset] = useState<CustomSystemPrompt | null>(null);
  const [creatingPreset, setCreatingPreset] = useState(false);
  const [managing, setManaging] = useState(false);
  const ref = useRef<HTMLDivElement>(null);

  const sessionQuery = useQuery({
    queryKey: ['session', activeSessionId],
    queryFn: () =>
      activeSessionId ? sessionsApi.get(activeSessionId) : Promise.resolve(null),
    enabled: !!activeSessionId,
  });

  const customsQuery = useCustomSystemPrompts();
  const customs = customsQuery.data ?? [];

  const currentPrompt = sessionQuery.data?.system_prompt ?? null;
  const currentMatch = matchPresetByPrompt(currentPrompt, customs);
  const isCustomFreeForm = currentPrompt !== null && currentMatch === null;
  const activeCustomId = currentMatch?.kind === 'custom' ? currentMatch.id : null;

  useEffect(() => {
    if (!open) return;
    const onClick = (e: MouseEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node)) {
        setOpen(false);
      }
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setOpen(false);
    };
    document.addEventListener('mousedown', onClick);
    document.addEventListener('keydown', onKey);
    return () => {
      document.removeEventListener('mousedown', onClick);
      document.removeEventListener('keydown', onKey);
    };
  }, [open]);

  const updateSessionPrompt = async (prompt: string | null) => {
    if (!activeSessionId) {
      toast.warning(
        t('chat.empty', 'No active chat'),
        t('preset.toast.noChat', 'Create a chat first'),
      );
      return false;
    }
    if (prompt === null) return false;
    await sessionsApi.update(activeSessionId, undefined, prompt);
    qc.invalidateQueries({ queryKey: ['session', activeSessionId] });
    qc.invalidateQueries({ queryKey: ['sessions'] });
    return true;
  };

  const applyBuiltIn = async (id: PresetId) => {
    setApplying(id);
    setOpen(false);
    try {
      const ok = await updateSessionPrompt(getSystemPrompt(id, t));
      if (ok) {
        toast.success(
          t('common.save', 'Saved'),
          `${t('preset.toast.applied', 'Applied preset')}: ${t(`preset.${id}.label`, id)}`,
        );
      }
    } catch (e) {
      toast.error(t('common.error', 'Error'), String(e));
    } finally {
      setApplying(null);
    }
  };

  const applyCustom = async (preset: CustomSystemPrompt) => {
    setApplying(preset.id);
    setOpen(false);
    try {
      const ok = await updateSessionPrompt(preset.body);
      if (ok) {
        toast.success(
          t('common.save', 'Saved'),
          `${t('preset.toast.applied', 'Applied preset')}: ${preset.name}`,
        );
      }
    } catch (e) {
      toast.error(t('common.error', 'Error'), String(e));
    } finally {
      setApplying(null);
    }
  };

  const saveSessionPrompt = async (value: string) => {
    try {
      await updateSessionPrompt(value);
      toast.success(t('preset.edit.saved', 'Prompt updated'));
      setEditingSession(false);
    } catch (e) {
      toast.error(t('common.error', 'Error'), String(e));
    }
  };

  let buttonLabel: string;
  let buttonIcon: typeof Sparkles;
  if (currentMatch?.kind === 'built-in') {
    buttonLabel = t(`preset.${currentMatch.id}.label`, currentMatch.id);
    buttonIcon = ICONS[PRESETS.find((p) => p.id === currentMatch.id)!.icon];
  } else if (activeCustomId) {
    const c = customs.find((p) => p.id === activeCustomId);
    buttonLabel = c?.name ?? t('preset.custom', 'Custom prompt');
    buttonIcon = Sparkles;
  } else if (isCustomFreeForm) {
    buttonLabel = t('preset.custom', 'Custom prompt');
    buttonIcon = Sparkles;
  } else {
    buttonLabel = t('preset.placeholder', 'System prompt');
    buttonIcon = Sparkles;
  }

  return (
    <div ref={ref} className="relative w-full">
      <button
        type="button"
        onClick={() => setOpen((o) => !o)}
        disabled={applying !== null}
        aria-label={t('preset.ariaLabel', 'System prompt preset')}
        aria-haspopup="listbox"
        aria-expanded={open}
        data-testid="system-prompt-trigger"
        title={
          isCustomFreeForm && currentPrompt
            ? currentPrompt
            : currentMatch
              ? resolvePresetBody(currentMatch, customs, t) ?? t('preset.placeholder', 'System prompt')
              : t('preset.placeholder', 'System prompt')
        }
        className={cn(
          'w-full flex items-center gap-2 px-2.5 h-9 rounded-md border text-sm transition cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed focus:outline-none focus:ring-2 focus:ring-zinc-300 dark:focus:ring-zinc-700',
          'border-zinc-200 dark:border-zinc-800 bg-white dark:bg-zinc-900 text-zinc-900 dark:text-zinc-100 hover:bg-zinc-50 dark:hover:bg-zinc-800',
        )}
      >
        <span className="shrink-0 text-zinc-500 dark:text-zinc-400">
          {(() => {
            const Icon = buttonIcon;
            return <Icon size={14} aria-hidden />;
          })()}
        </span>
        <span className="flex-1 min-w-0 text-left truncate">{buttonLabel}</span>
        {currentMatch && (
          <span
            aria-hidden
            className="text-[10px] px-1.5 py-0.5 rounded bg-zinc-100 dark:bg-zinc-800 text-zinc-500 dark:text-zinc-400 font-mono shrink-0"
          >
            {currentMatch.kind === 'built-in' ? currentMatch.id : 'custom'}
          </span>
        )}
      </button>

      {open && (
        <div
          role="listbox"
          className="absolute top-full mt-1 w-[min(360px,calc(100vw-1.5rem))] left-0 rounded-md border border-zinc-200 dark:border-zinc-800 bg-white dark:bg-zinc-900 shadow-xl py-1 z-50"
        >
          <div className="px-2.5 pt-1 pb-1.5 text-[10px] uppercase tracking-wider text-zinc-500 dark:text-zinc-400 font-medium flex items-center justify-between">
            <span>{t('preset.menu.change', 'Apply preset')}</span>
            <button
              type="button"
              onClick={() => {
                setOpen(false);
                setManaging(true);
              }}
              data-testid="preset-option-manage"
              className="text-zinc-500 dark:text-zinc-400 hover:text-zinc-900 dark:hover:text-zinc-100 cursor-pointer focus:outline-none normal-case tracking-normal"
              aria-label={t('preset.manage.title', 'System prompt presets')}
            >
              <Settings2 size={12} aria-hidden className="inline-block" />
            </button>
          </div>
          {PRESETS.map((p) => {
            const Icon = ICONS[p.icon];
            const isActive = currentMatch?.kind === 'built-in' && currentMatch.id === p.id;
            return (
              <button
                key={p.id}
                type="button"
                role="option"
                aria-selected={isActive}
                disabled={applying !== null}
                onClick={() => applyBuiltIn(p.id)}
                data-testid={`preset-option-${p.id}`}
                className={cn(
                  'w-full flex items-start gap-2 px-2.5 py-1.5 text-sm text-left transition cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed focus:outline-none',
                  isActive
                    ? 'bg-zinc-100 dark:bg-zinc-800 text-zinc-900 dark:text-zinc-100'
                    : 'text-zinc-900 dark:text-zinc-100 hover:bg-zinc-100 dark:hover:bg-zinc-800',
                )}
              >
                <Icon
                  size={14}
                  className="mt-0.5 shrink-0 text-zinc-500 dark:text-zinc-400"
                />
                <span className="flex-1 min-w-0">
                  <span className="flex items-center gap-1.5">
                    <span className="font-medium">
                      {t(`preset.${p.id}.label`, p.id)}
                    </span>
                    {isActive && (
                      <span className="text-[10px] uppercase tracking-wider text-zinc-500 dark:text-zinc-400">
                        · {t('preset.menu.current', 'Current')}
                      </span>
                    )}
                  </span>
                  <span className="block text-xs text-zinc-500 dark:text-zinc-400 truncate">
                    {t(`preset.${p.id}.description`, '')}
                  </span>
                </span>
                {isActive && (
                  <Check
                    size={14}
                    className="text-zinc-700 dark:text-zinc-300 shrink-0 mt-0.5"
                    aria-hidden
                  />
                )}
              </button>
            );
          })}
          {customs.length > 0 && (
            <>
              <div className="my-1 h-px bg-zinc-200 dark:bg-zinc-800" />
              {customs.map((p) => {
                const isActive = activeCustomId === p.id;
                return (
                  <button
                    key={p.id}
                    type="button"
                    role="option"
                    aria-selected={isActive}
                    disabled={applying !== null}
                    onClick={() => applyCustom(p)}
                    data-testid={`preset-option-custom-${p.id}`}
                    className={cn(
                      'w-full flex items-start gap-2 px-2.5 py-1.5 text-sm text-left transition cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed focus:outline-none',
                      isActive
                        ? 'bg-zinc-100 dark:bg-zinc-800 text-zinc-900 dark:text-zinc-100'
                        : 'text-zinc-900 dark:text-zinc-100 hover:bg-zinc-100 dark:hover:bg-zinc-800',
                    )}
                  >
                    <Sparkles
                      size={14}
                      className="mt-0.5 shrink-0 text-zinc-500 dark:text-zinc-400"
                    />
                    <span className="flex-1 min-w-0">
                      <span className="flex items-center gap-1.5">
                        <span className="font-medium truncate">{p.name}</span>
                        {isActive && (
                          <span className="text-[10px] uppercase tracking-wider text-zinc-500 dark:text-zinc-400">
                            · {t('preset.menu.current', 'Current')}
                          </span>
                        )}
                      </span>
                      {p.description && (
                        <span className="block text-xs text-zinc-500 dark:text-zinc-400 truncate">
                          {p.description}
                        </span>
                      )}
                    </span>
                    {isActive && (
                      <Check
                        size={14}
                        className="text-zinc-700 dark:text-zinc-300 shrink-0 mt-0.5"
                        aria-hidden
                      />
                    )}
                  </button>
                );
              })}
            </>
          )}
          <div className="my-1 h-px bg-zinc-200 dark:bg-zinc-800" />
          <button
            type="button"
            role="option"
            aria-selected={isCustomFreeForm}
            onClick={() => {
              setOpen(false);
              setEditingSession(true);
            }}
            data-testid="preset-option-custom"
            className={cn(
              'w-full flex items-start gap-2 px-2.5 py-1.5 text-sm text-left transition cursor-pointer focus:outline-none',
              isCustomFreeForm
                ? 'bg-zinc-100 dark:bg-zinc-800 text-zinc-900 dark:text-zinc-100'
                : 'text-zinc-900 dark:text-zinc-100 hover:bg-zinc-100 dark:hover:bg-zinc-800',
            )}
          >
            <Edit3
              size={14}
              className="mt-0.5 shrink-0 text-zinc-500 dark:text-zinc-400"
            />
            <span className="flex-1 min-w-0">
              <span className="flex items-center gap-1.5">
                <span className="font-medium">
                  {t('preset.custom', 'Custom prompt')}
                </span>
                {isCustomFreeForm && (
                  <span className="text-[10px] uppercase tracking-wider text-zinc-500 dark:text-zinc-400">
                    · {t('preset.menu.current', 'Current')}
                  </span>
                )}
              </span>
              <span className="block text-xs text-zinc-500 dark:text-zinc-400 truncate">
                {t('preset.custom.description', 'Write your own instructions')}
              </span>
            </span>
            {isCustomFreeForm && (
              <Check
                size={14}
                className="text-zinc-700 dark:text-zinc-300 shrink-0 mt-0.5"
                aria-hidden
              />
            )}
          </button>
        </div>
      )}

      {editingSession && (
        <SessionPromptModal
          initialValue={currentPrompt ?? ''}
          onClose={() => setEditingSession(false)}
          onSave={saveSessionPrompt}
        />
      )}

      {managing && (
        <ManagePresetsModal
          customs={customs}
          onClose={() => setManaging(false)}
          onNew={() => {
            setManaging(false);
            setEditingPreset(null);
            setCreatingPreset(true);
          }}
          onEdit={(p) => {
            setManaging(false);
            setEditingPreset(p);
            setCreatingPreset(true);
          }}
        />
      )}

      {creatingPreset && (
        <PresetFormModal
          editing={editingPreset}
          onClose={() => {
            setCreatingPreset(false);
            setEditingPreset(null);
          }}
        />
      )}
    </div>
  );
}
