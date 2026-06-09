import { useEffect, useLayoutEffect, useRef } from 'react';

export interface HotkeyDef {
  key: string;
  meta?: boolean;
  ctrl?: boolean;
  shift?: boolean;
  alt?: boolean;
  description?: string;
  handler: (e: KeyboardEvent) => void;
  preventDefault?: boolean;
}

function isTypingTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  if (target.isContentEditable) return true;
  const tag = target.tagName;
  return tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT';
}

function detectMac(): boolean {
  if (typeof navigator === 'undefined') return false;
  const uaData = (
    navigator as unknown as {
      userAgentData?: { platform?: string };
    }
  ).userAgentData;
  if (uaData?.platform === 'macOS') return true;
  const platform = navigator.platform || '';
  const userAgent = navigator.userAgent || '';
  return /Mac|iPod|iPhone|iPad/.test(platform) || /Mac OS X/.test(userAgent);
}

export function useHotkey(def: HotkeyDef): void {
  const handlerRef = useRef(def.handler);
  useLayoutEffect(() => {
    handlerRef.current = def.handler;
  });

  useEffect(() => {
    const match = (e: KeyboardEvent): boolean => {
      if (isTypingTarget(e.target)) return false;

      if (def.shift && !e.shiftKey) return false;
      if (def.alt && !e.altKey) return false;
      if (def.meta && !e.metaKey) return false;
      if (def.ctrl && !e.ctrlKey) return false;

      return e.key.toLowerCase() === def.key.toLowerCase();
    };

    const fire = (e: KeyboardEvent) => {
      if (!match(e)) return;
      if (def.preventDefault !== false) e.preventDefault();
      if (typeof process === 'undefined' || process.env.NODE_ENV !== 'production') {
        if (def.description) {
          console.info(
            '[hotkey] fired',
            def.description,
            def.meta ? `(Cmd/${detectMac() ? 'Mac' : 'Win'})` : '',
          );
        }
      }
      handlerRef.current(e);
    };

    const keydownHandler = (e: KeyboardEvent) => {
      fire(e);
    };

    document.addEventListener('keydown', keydownHandler);

    // Fallback for `/` on macOS WKWebView: `keydown` may not fire reliably
    // for the slash key when modifiers are held (it's also the Help menu
    // shortcut on some apps). `keypress` captures it consistently.
    let keypressHandler: ((e: KeyboardEvent) => void) | undefined;
    if (def.key === '/') {
      keypressHandler = (e: KeyboardEvent) => {
        if (e.key !== '/') return;
        if (isTypingTarget(e.target)) return;
        if (def.meta && !e.metaKey) return;
        if (def.ctrl && !e.ctrlKey) return;
        if (def.preventDefault !== false) e.preventDefault();
        handlerRef.current(e);
      };
      document.addEventListener('keypress', keypressHandler as unknown as EventListener);
    }

    return () => {
      document.removeEventListener('keydown', keydownHandler);
      if (keypressHandler) {
        document.removeEventListener('keypress', keypressHandler as unknown as EventListener);
      }
    };
  }, [def.key, def.meta, def.ctrl, def.shift, def.alt, def.preventDefault, def.description]);
}
