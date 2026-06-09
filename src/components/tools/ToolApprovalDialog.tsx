import { AlertCircle, Shield, ShieldCheck, ShieldX } from 'lucide-react';
import { useState } from 'react';

import { Modal } from '@/components/ui/Modal';
import {
  useToolApproval,
  type ToolCall,
} from '@/features/chat/useToolApproval';

interface Props {
  open: boolean;
  toolCall: ToolCall | null;
  onClose: () => void;
}

export function ToolApprovalDialog({ open, toolCall, onClose }: Props) {
  const { decide } = useToolApproval();
  const [busy, setBusy] = useState(false);

  if (!toolCall) {
    // Still render the dialog with `open=false` so the modal
    // unmounts cleanly when the user closes it before the
    // back-end has decided.
    if (!open) return null;
    return (
      <Modal
        open={open}
        onClose={onClose}
        title={titleRow}
        description="Waiting for the tool call details..."
        size="md"
      >
        <div className="text-xs text-zinc-500 dark:text-zinc-400">
          No tool call to approve.
        </div>
      </Modal>
    );
  }

  const handleApprove = async (decision: 'once' | 'always') => {
    if (busy) return;
    setBusy(true);
    try {
      await decide(toolCall.id, decision, decision === 'always');
    } finally {
      setBusy(false);
      onClose();
    }
  };

  const handleDeny = async () => {
    if (busy) return;
    setBusy(true);
    try {
      await decide(toolCall.id, 'deny', false);
    } finally {
      setBusy(false);
      onClose();
    }
  };

  return (
    <Modal
      open={open}
      onClose={onClose}
      title={titleRow}
      description={`The model wants to call: ${toolCall.display_name || toolCall.name}`}
      size="md"
      footer={
        <>
          <button
            type="button"
            className="px-3 py-1.5 text-xs font-medium rounded-md text-zinc-700 dark:text-zinc-200 hover:bg-zinc-100 dark:hover:bg-zinc-800 disabled:opacity-50 transition inline-flex items-center gap-1.5 cursor-pointer focus:outline-none focus:ring-2 focus:ring-zinc-300 dark:focus:ring-zinc-700"
            onClick={handleDeny}
            disabled={busy}
          >
            <ShieldX size={14} />
            Deny
          </button>
          <div className="flex-1" />
          <button
            type="button"
            className="px-3 py-1.5 text-xs font-medium rounded-md border border-zinc-200 dark:border-zinc-700 text-zinc-800 dark:text-zinc-200 bg-white dark:bg-zinc-900 hover:bg-zinc-50 dark:hover:bg-zinc-800 disabled:opacity-50 transition cursor-pointer focus:outline-none focus:ring-2 focus:ring-zinc-300 dark:focus:ring-zinc-700"
            onClick={() => handleApprove('once')}
            disabled={busy}
          >
            Approve once
          </button>
          <button
            type="button"
            className="px-3 py-1.5 text-xs font-medium rounded-md bg-zinc-900 dark:bg-zinc-100 text-white dark:text-zinc-900 hover:bg-zinc-800 dark:hover:bg-zinc-200 disabled:opacity-50 transition inline-flex items-center gap-1.5 cursor-pointer focus:outline-none focus:ring-2 focus:ring-zinc-300 dark:focus:ring-zinc-700"
            onClick={() => handleApprove('always')}
            disabled={busy}
          >
            <ShieldCheck size={14} />
            Always allow
          </button>
        </>
      }
    >
      <div className="space-y-3">
        <div>
          <div className="text-xs font-medium text-zinc-500 dark:text-zinc-400 mb-1">
            Arguments
          </div>
          <pre className="p-3 rounded-md bg-zinc-100 dark:bg-zinc-900 border border-zinc-200 dark:border-zinc-800 text-xs font-mono overflow-x-auto whitespace-pre-wrap break-all">
            {JSON.stringify(toolCall.args, null, 2)}
          </pre>
        </div>
        <div className="text-xs text-zinc-600 dark:text-zinc-400 bg-amber-50 dark:bg-amber-950/30 border border-amber-200 dark:border-amber-900 rounded-md p-2 flex items-start gap-1.5">
          <AlertCircle
            size={12}
            className="shrink-0 mt-0.5"
          />
          <span>
            <strong>Always allow</strong> will skip this dialog for future calls
            to <code>{toolCall.display_name || toolCall.name}</code>. You can revoke in Settings → Tools.
          </span>
        </div>
      </div>
    </Modal>
  );
}

const titleRow = (
  <span className="inline-flex items-center gap-2">
    <Shield size={16} />
    Approve tool execution
  </span>
);
