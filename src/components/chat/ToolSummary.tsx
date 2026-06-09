import { Wrench } from 'lucide-react';

import { useT } from '@/i18n';

interface Props {
  tools: string[];
}

export function ToolSummary({ tools }: Props) {
  const t = useT();
  if (tools.length === 0) return null;
  return (
    <div
      data-testid="tool-summary"
      className="flex items-center gap-1.5 text-[10px] text-zinc-500 dark:text-zinc-400 px-3 py-1 ml-1 select-none"
    >
      <Wrench size={10} />
      <span className="font-medium">
        {t('chat.usedTools', { count: tools.length })}
      </span>
      <span aria-hidden>·</span>
      <div className="flex flex-wrap gap-1">
        {tools.map((name, i) => (
          <span
            key={`${name}-${i}`}
            className="px-1.5 py-0.5 rounded bg-zinc-100 dark:bg-zinc-800 font-mono text-[9px]"
          >
            {name}
          </span>
        ))}
      </div>
    </div>
  );
}
