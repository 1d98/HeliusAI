import {
  ArrowLeft,
  ArrowRight,
  CheckCircle2,
  MessageSquare,
  Sparkles,
  Wrench,
} from 'lucide-react';
import { useEffect, useState, type ReactNode } from 'react';
import { createPortal } from 'react-dom';

import {
  TOTAL_ONBOARDING_STEPS,
  useOnboardingStore,
} from '@/features/system/onboarding-store';
import { useT } from '@/i18n';
import { cn } from '@/lib/cn';

interface Step {
  icon: ReactNode;
  titleKey: string;
  bodyKey: string;
  ctaKey: string;
  defaultTitle: string;
  defaultBody: string;
}

const STEPS: Step[] = [
  {
    icon: <Sparkles size={32} />,
    titleKey: 'onboarding.welcome.title',
    bodyKey: 'onboarding.welcome.body',
    ctaKey: 'onboarding.welcome.cta',
    defaultTitle: 'Welcome to HeliusAI',
    defaultBody:
      'A local-first AI workspace. Your conversations stay on your machine, sidecars run models locally, and you decide which tools the model may call.',
  },
  {
    icon: <MessageSquare size={32} />,
    titleKey: 'onboarding.chat.title',
    bodyKey: 'onboarding.chat.body',
    ctaKey: 'onboarding.chat.cta',
    defaultTitle: 'Chats and sessions',
    defaultBody:
      'Start a new chat from the sidebar. Each session remembers its model, system prompt, and history. Pin important conversations so they stay on top.',
  },
  {
    icon: <Wrench size={32} />,
    titleKey: 'onboarding.tools.title',
    bodyKey: 'onboarding.tools.body',
    ctaKey: 'onboarding.tools.cta',
    defaultTitle: 'Tools and MCP servers',
    defaultBody:
      'HeliusAI can call local tools and MCP servers. You approve each call the first time, and can revoke access at any moment in Settings.',
  },
  {
    icon: <CheckCircle2 size={32} />,
    titleKey: 'onboarding.done.title',
    bodyKey: 'onboarding.done.body',
    ctaKey: 'onboarding.done.cta',
    defaultTitle: 'You are ready',
    defaultBody:
      'That is the basics. Configure a provider in Settings, then head back here and start a conversation. You can replay this tour from Settings \u2192 Advanced.',
  },
];

export function OnboardingTour() {
  const t = useT();
  const { completed, currentStep, next, prev, skip, reset } =
    useOnboardingStore();
  const [delayed, setDelayed] = useState(false);
  const shouldShow = !completed;

  useEffect(() => {
    if (!shouldShow) return undefined;
    const id = setTimeout(() => setDelayed(true), 600);
    return () => clearTimeout(id);
  }, [shouldShow]);

  useEffect(() => {
    const handler = (e: KeyboardEvent) => {
      if (e.shiftKey && (e.metaKey || e.ctrlKey) && e.key === '?') {
        e.preventDefault();
        reset();
      }
    };
    document.addEventListener('keydown', handler);
    return () => document.removeEventListener('keydown', handler);
  }, [reset]);

  if (!shouldShow || !delayed) return null;
  if (typeof document === 'undefined') return null;

  const safeStep = Math.min(
    Math.max(0, currentStep),
    STEPS.length - 1,
  );
  const step: Step | undefined = STEPS[safeStep];
  if (!step) return null;
  const isFirst = safeStep === 0;
  const isLast = safeStep === STEPS.length - 1;

  return createPortal(
    <div
      className="fixed inset-0 z-[400] flex items-center justify-center bg-zinc-950/70 backdrop-blur-sm"
      role="dialog"
      aria-modal="true"
      aria-labelledby="onboarding-title"
    >
      <div
        className="w-full max-w-md mx-4 bg-white dark:bg-zinc-900 rounded-xl border border-zinc-200 dark:border-zinc-800 shadow-2xl overflow-hidden"
        data-testid="onboarding-tour"
        data-step={safeStep}
      >
        <div className="flex items-center justify-center gap-1.5 pt-4">
          {STEPS.map((_, i) => (
            <span
              key={i}
              aria-hidden
              className={cn(
                'h-1.5 rounded-full transition-all',
                i === safeStep
                  ? 'w-6 bg-zinc-900 dark:bg-zinc-100'
                  : i < safeStep
                    ? 'w-1.5 bg-zinc-400 dark:bg-zinc-600'
                    : 'w-1.5 bg-zinc-200 dark:bg-zinc-800',
              )}
            />
          ))}
        </div>

        <div className="px-6 py-6 text-center">
          <div className="mx-auto w-16 h-16 rounded-full bg-zinc-100 dark:bg-zinc-800 flex items-center justify-center text-zinc-700 dark:text-zinc-300 mb-3">
            {step.icon}
          </div>
          <h2
            id="onboarding-title"
            className="text-lg font-semibold text-zinc-900 dark:text-zinc-100 mb-2"
          >
            {t(step.titleKey, step.defaultTitle)}
          </h2>
          <p className="text-sm text-zinc-600 dark:text-zinc-400 leading-relaxed">
            {t(step.bodyKey, step.defaultBody)}
          </p>
        </div>

        <div className="flex items-center gap-2 px-6 py-4 border-t border-zinc-200 dark:border-zinc-800 bg-zinc-50 dark:bg-zinc-900/50">
          <button
            type="button"
            onClick={skip}
            className="text-xs text-zinc-500 dark:text-zinc-400 hover:text-zinc-900 dark:hover:text-zinc-100 transition cursor-pointer focus:outline-none"
          >
            {t('common.skip', 'Skip')}
          </button>
          <div className="flex-1" />
          {!isFirst && (
            <button
              type="button"
              onClick={prev}
              className="h-8 px-3 inline-flex items-center gap-1 text-sm rounded-md text-zinc-700 dark:text-zinc-300 hover:bg-zinc-100 dark:hover:bg-zinc-800 transition cursor-pointer focus:outline-none"
            >
              <ArrowLeft size={14} />
              {t('common.back', 'Back')}
            </button>
          )}
          <button
            type="button"
            onClick={next}
            data-testid="onboarding-next"
            className="h-8 px-4 inline-flex items-center gap-1 text-sm rounded-md bg-zinc-900 dark:bg-zinc-100 text-zinc-50 dark:text-zinc-900 hover:bg-zinc-800 dark:hover:bg-zinc-200 active:scale-[0.98] transition cursor-pointer focus:outline-none"
          >
            {isLast ? t('common.done', 'Done') : t('common.next', 'Next')}
            {!isLast && <ArrowRight size={14} />}
          </button>
        </div>
      </div>
    </div>,
    document.body,
  );
}

export { TOTAL_ONBOARDING_STEPS };
