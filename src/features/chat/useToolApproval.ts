import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { useCallback, useEffect, useRef, useState } from 'react';

export interface ToolCall {
  id: string;
  /// Canonical id (e.g. `list_directory`) the registry stores the
  /// tool under and the permission store is keyed on. The
  /// back-end resolves fuzzy variants of the model-hallucinated
  /// name to this id before emitting the approval event.
  name: string;
  /// Human-readable label for the dialog. Falls back to `name`
  /// when the back-end didn't ship one.
  display_name: string;
  args: Record<string, unknown>;
}

export type ApprovalDecision = 'once' | 'always' | 'deny';

interface ApprovalRequestPayload {
  session_id: string;
  request_id: string;
  tool_call_id: string;
  tool_id: string;
  display_name?: string;
  args: Record<string, unknown>;
}

/**
 * React hook that listens for `chat://tool_approval_request` events
 * from the back-end and exposes the current pending tool call to the
 * UI. The component (typically `ToolApprovalDialog`) calls `decide`
 * to send the user's choice back to the Rust chat loop.
 *
 * Why a separate hook (not folded into `useChat`):
 * - The dialog is a one-off, modal UI concern — keeping it out of
 *   the streaming reducer avoids forcing the reducer to grow
 *   approval-specific state.
 * - Multiple components may want to listen to approvals in the
 *   future (a sound effect, a system notification, …) without
 *   each paying the cost of the streaming-event subscription in
 *   `useChat`.
 */
export function useToolApproval() {
  const [pending, setPending] = useState<ToolCall | null>(null);
  const [requestId, setRequestId] = useState<string | null>(null);
  const [toolId, setToolId] = useState<string | null>(null);
  // Latest session id we've accepted an approval for. Used to
  // silently drop stale requests after the user switched sessions.
  const acceptedSessionRef = useRef<string | null>(null);

  useEffect(() => {
    let unlisten: UnlistenFn | undefined;
    let cancelled = false;
    (async () => {
      const u = await listen<ApprovalRequestPayload>(
        'chat://tool_approval_request',
        (e) => {
          if (cancelled) return;
          if (acceptedSessionRef.current &&
              e.payload.session_id !== acceptedSessionRef.current) {
            // User switched sessions; auto-deny the stale request
            // so the chat loop doesn't hang.
            void invoke('tool_approval_respond', {
              requestId: e.payload.request_id,
              decision: 'deny',
              toolId: e.payload.tool_id,
            }).catch(() => undefined);
            return;
          }
          acceptedSessionRef.current = e.payload.session_id;
          setPending({
            id: e.payload.tool_call_id,
            name: e.payload.tool_id,
            display_name: e.payload.display_name ?? e.payload.tool_id,
            args: e.payload.args,
          });
          setRequestId(e.payload.request_id);
          setToolId(e.payload.tool_id);
        },
      );
      if (cancelled) {
        // The component unmounted while `await listen(...)` was in
        // flight — drop the just-registered listener so the closure
        // can't fire setState on an unmounted component.
        u();
      } else {
        unlisten = u;
      }
    })();
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, []);

  /**
   * Send the user's decision to the back-end. Resolves with no
   * value — back-end errors are logged but never surfaced to the
   * caller (the chat loop's caller is the dialog itself, which
   * closes regardless).
   */
  const decide = useCallback(
    async (
      _id: string,
      decision: ApprovalDecision,
      _setAlways: boolean,
    ): Promise<void> => {
      if (!requestId) {
        setPending(null);
        return;
      }
      const req = requestId;
      const tid = toolId;
      setPending(null);
      setRequestId(null);
      setToolId(null);
      try {
        await invoke('tool_approval_respond', {
          requestId: req,
          decision,
          toolId: tid,
        });
      } catch (e) {
        console.warn('tool_approval_respond failed:', e);
      }
    },
    [requestId, toolId],
  );

  return { pending, decide };
}
