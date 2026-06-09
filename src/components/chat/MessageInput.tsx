import { Paperclip, Send, Square } from 'lucide-react';
import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type ChangeEvent,
  type DragEvent,
  type KeyboardEvent,
} from 'react';

import { AttachmentChips } from './AttachmentChips';

import { useAttachmentsStore, type AttachedFile } from '@/features/chat/attachments-store';
import { useT } from '@/i18n';
import { cn } from '@/lib/cn';

interface Props {
  onSend: (text: string) => void;
  onStop?: () => void;
  disabled?: boolean;
  isStreaming?: boolean;
}

function makeAttachedFile(f: File): AttachedFile {
  const path = (f as File & { path?: string }).path;
  return {
    id: `${Date.now()}-${Math.random().toString(36).slice(2, 8)}`,
    name: f.name,
    size: f.size,
    path: path ?? f.name,
    isImage: f.type.startsWith('image/'),
  };
}

export function MessageInput({ onSend, onStop, disabled, isStreaming }: Props) {
  const [text, setText] = useState('');
  const [isDragging, setIsDragging] = useState(false);
  const ref = useRef<HTMLTextAreaElement>(null);
  const dragDepthRef = useRef(0);
  const { add, clear } = useAttachmentsStore();
  const t = useT();

  useEffect(() => {
    const el = ref.current;
    if (el) {
      el.style.height = 'auto';
      el.style.height = `${Math.min(el.scrollHeight, 200)}px`;
    }
  }, [text]);

  const handleFiles = useCallback(
    (fileList: FileList | null) => {
      if (!fileList || fileList.length === 0) return;
      const attached = Array.from(fileList).slice(0, 10).map(makeAttachedFile);
      add(attached);
    },
    [add],
  );

  const handleDrop = useCallback(
    (e: DragEvent<HTMLDivElement>) => {
      e.preventDefault();
      e.stopPropagation();
      dragDepthRef.current = 0;
      setIsDragging(false);
      handleFiles(e.dataTransfer.files);
    },
    [handleFiles],
  );

  const handleDragOver = useCallback((e: DragEvent<HTMLDivElement>) => {
    e.preventDefault();
    e.stopPropagation();
  }, []);

  const handleDragEnter = useCallback((e: DragEvent<HTMLDivElement>) => {
    e.preventDefault();
    e.stopPropagation();
    dragDepthRef.current += 1;
    setIsDragging(true);
  }, []);

  const handleDragLeave = useCallback((e: DragEvent<HTMLDivElement>) => {
    e.preventDefault();
    e.stopPropagation();
    dragDepthRef.current = Math.max(0, dragDepthRef.current - 1);
    if (dragDepthRef.current === 0) setIsDragging(false);
  }, []);

  const handleSend = () => {
    const t = text.trim();
    if (!t || disabled) return;
    onSend(t);
    setText('');
    clear();
  };

  const handleKey = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    if (e.key === 'Enter' && !e.shiftKey) {
      e.preventDefault();
      handleSend();
    }
  };

  const handleFileInputChange = (e: ChangeEvent<HTMLInputElement>) => {
    handleFiles(e.target.files);
    e.target.value = '';
  };

  return (
    <div
      onDrop={handleDrop}
      onDragOver={handleDragOver}
      onDragEnter={handleDragEnter}
      onDragLeave={handleDragLeave}
      className={cn('relative', isDragging && 'ring-2 ring-blue-400 dark:ring-blue-500 rounded-md')}
      data-testid="message-input-dropzone"
    >
      <AttachmentChips />
      {isDragging && (
        <div
          className="absolute inset-0 z-10 flex items-center justify-center bg-blue-50/80 dark:bg-blue-950/80 rounded-md border-2 border-dashed border-blue-400 dark:border-blue-500 pointer-events-none"
          data-testid="message-input-dropzone-active"
        >
          <span className="text-sm font-medium text-blue-700 dark:text-blue-300">
            {t('common.dragFiles')}
          </span>
        </div>
      )}
      <div className="flex gap-2 items-end">
        <button
          type="button"
          onClick={() => document.getElementById('message-input-file-input')?.click()}
          disabled={disabled}
          className="h-9 w-9 flex items-center justify-center rounded-md text-zinc-500 dark:text-zinc-400 hover:bg-zinc-100 dark:hover:bg-zinc-800 hover:text-zinc-900 dark:hover:text-zinc-100 transition cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed focus:outline-none"
          aria-label={t('chat.input.attach', 'Attach files')}
          title={t('chat.input.attach', 'Attach files')}
          data-testid="message-input-attach"
        >
          <Paperclip size={16} />
        </button>
        <input
          id="message-input-file-input"
          type="file"
          multiple
          onChange={handleFileInputChange}
          className="hidden"
          data-testid="message-input-file-input"
        />
        <textarea
          ref={ref}
          value={text}
          onChange={(e) => setText(e.target.value)}
          onKeyDown={handleKey}
          placeholder={t(
            'chat.input.placeholder',
            'Type a message… (Enter to send, Shift+Enter for newline)',
          )}
          rows={1}
          disabled={disabled}
          className="flex-1 px-3.5 py-2.5 rounded-md border border-zinc-200 dark:border-zinc-800 bg-zinc-50 dark:bg-zinc-950 text-sm text-zinc-900 dark:text-zinc-100 resize-none placeholder:text-zinc-400 dark:placeholder:text-zinc-500 focus:outline-none focus:ring-2 focus:ring-zinc-300 dark:focus:ring-zinc-700 focus:border-transparent transition disabled:opacity-50"
          style={{ minHeight: 40, maxHeight: 200 }}
          data-testid="message-input-textarea"
        />
        {isStreaming ? (
          <button
            type="button"
            onClick={onStop}
            className="h-9 w-9 flex items-center justify-center rounded-md bg-zinc-900 dark:bg-zinc-100 text-zinc-50 dark:text-zinc-900 hover:bg-zinc-800 dark:hover:bg-zinc-200 active:scale-95 transition cursor-pointer focus:outline-none focus:ring-2 focus:ring-zinc-300 dark:focus:ring-zinc-700"
            aria-label={t('chat.input.stopTitle', 'Stop generation')}
            title={t('common.stop', 'Stop')}
          >
            <Square size={14} fill="currentColor" />
          </button>
        ) : (
          <button
            type="button"
            onClick={handleSend}
            disabled={disabled || !text.trim()}
            data-testid="message-input-send"
            className="h-9 w-9 flex items-center justify-center rounded-md bg-zinc-900 dark:bg-zinc-100 text-zinc-50 dark:text-zinc-900 hover:bg-zinc-800 dark:hover:bg-zinc-200 active:scale-95 transition disabled:opacity-50 disabled:cursor-not-allowed cursor-pointer focus:outline-none focus:ring-2 focus:ring-zinc-300 dark:focus:ring-zinc-700"
            aria-label={t('chat.input.sendTitle', 'Send message')}
            title={t('chat.input.send', 'Send')}
          >
            <Send size={14} />
          </button>
        )}
      </div>
      <div
        className="flex items-center gap-1.5 text-[10px] text-zinc-400 dark:text-zinc-500 mt-1 px-1 select-none"
        data-testid="message-input-hints"
      >
        <kbd className="px-1 py-0.5 rounded bg-zinc-100 dark:bg-zinc-800 text-zinc-500 dark:text-zinc-400 font-mono">
          Enter
        </kbd>
        <span>{t('chat.input.hintEnter', 'to send')}</span>
        <span className="text-zinc-300 dark:text-zinc-600">·</span>
        <kbd className="px-1 py-0.5 rounded bg-zinc-100 dark:bg-zinc-800 text-zinc-500 dark:text-zinc-400 font-mono">
          Shift+Enter
        </kbd>
        <span>{t('chat.input.hintShift', 'for newline')}</span>
      </div>
    </div>
  );
}
