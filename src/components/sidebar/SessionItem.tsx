import {
  Archive,
  ArchiveRestore,
  Copy as CopyIcon,
  MoreHorizontal,
  MessageSquare,
  Pencil,
  Star,
  StarOff,
  Trash2,
} from 'lucide-react';
import { useEffect, useRef, useState, type ComponentType, type ReactNode } from 'react';

import type { Session } from '@/features/sessions/api';

import {
  useArchiveSession,
  useDeleteSession,
  usePinSession,
  useRenameSession,
} from '@/features/sessions/queries';
import { useT } from '@/i18n';
import { cn } from '@/lib/cn';


interface Props {
  session: Session;
  active: boolean;
  onSelect: (id: string) => void;
}

type Translator = ReturnType<typeof useT>;

function timeAgoKey(ts: number, t: Translator): string {
  const sec = Math.floor((Date.now() - ts * 1000) / 1000);
  if (sec < 60) return t('time.now', undefined, 'now');
  if (sec < 3600) {
    const m = Math.floor(sec / 60);
    return t('time.minutes', { count: m }, `${m}m`);
  }
  if (sec < 86400) {
    const h = Math.floor(sec / 3600);
    return t('time.hours', { count: h }, `${h}h`);
  }
  const d = Math.floor(sec / 86400);
  return t('time.days', { count: d }, `${d}d`);
}

function MenuItem({
  children,
  onClick,
  danger,
  icon: Icon,
}: {
  children: ReactNode;
  onClick: () => void;
  danger?: boolean;
  icon?: ComponentType<{ size?: number; className?: string }>;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      className={cn(
        'w-full flex items-center gap-2 px-2 py-1.5 text-sm text-left transition cursor-pointer focus:outline-none',
        danger
          ? 'text-red-600 dark:text-red-400 hover:bg-red-50 dark:hover:bg-red-950/40'
          : 'text-zinc-700 dark:text-zinc-300 hover:bg-zinc-100 dark:hover:bg-zinc-800',
      )}
    >
      {Icon && <Icon size={14} className="opacity-70 shrink-0" />}
      <span>{children}</span>
    </button>
  );
}

export function SessionItem({ session, active, onSelect }: Props) {
  const t = useT();
  const [editing, setEditing] = useState(false);
  const [menuOpen, setMenuOpen] = useState(false);
  const [title, setTitle] = useState(session.title);
  const inputRef = useRef<HTMLInputElement>(null);
  const menuRef = useRef<HTMLDivElement>(null);
  const pinMut = usePinSession();
  const renameMut = useRenameSession();
  const archiveMut = useArchiveSession();
  const deleteMut = useDeleteSession();

  useEffect(() => {
    if (editing) inputRef.current?.select();
  }, [editing]);

  useEffect(() => {
    if (!menuOpen) return;
    const handler = (e: MouseEvent) => {
      if (menuRef.current && !menuRef.current.contains(e.target as Node)) {
        setMenuOpen(false);
      }
    };
    document.addEventListener('mousedown', handler);
    return () => document.removeEventListener('mousedown', handler);
  }, [menuOpen]);

  const commitRename = () => {
    setEditing(false);
    const trimmed = title.trim();
    if (trimmed && trimmed !== session.title) {
      renameMut.mutate({ id: session.id, title: trimmed });
    } else {
      setTitle(session.title);
    }
  };

  return (
    <div
      onClick={() => !editing && !menuOpen && onSelect(session.id)}
      onDoubleClick={() => setEditing(true)}
      onContextMenu={(e) => {
        e.preventDefault();
        setMenuOpen(true);
      }}
      className={cn(
        'group relative flex items-center gap-2 px-2 py-1.5 rounded-md text-sm cursor-pointer transition',
        active
          ? 'bg-zinc-900 dark:bg-zinc-100 text-zinc-100 dark:text-zinc-900'
          : 'text-zinc-700 dark:text-zinc-300 hover:bg-zinc-100 dark:hover:bg-zinc-800',
      )}
    >
      <span className={cn('shrink-0', active ? 'opacity-100' : 'opacity-50')}>
        {session.pinned ? (
          <Star size={14} fill="currentColor" />
        ) : (
          <MessageSquare size={14} />
        )}
      </span>
      {editing ? (
        <input
          ref={inputRef}
          type="text"
          value={title}
          onChange={(e) => setTitle(e.target.value)}
          onBlur={commitRename}
          onKeyDown={(e) => {
            if (e.key === 'Enter') commitRename();
            if (e.key === 'Escape') {
              setTitle(session.title);
              setEditing(false);
            }
            e.stopPropagation();
          }}
          onClick={(e) => e.stopPropagation()}
          className="flex-1 min-w-0 bg-transparent border-b border-zinc-400 dark:border-zinc-500 outline-none text-sm"
        />
      ) : (
        <span className="flex-1 min-w-0 truncate">{session.title}</span>
      )}
      <span className={cn('text-xs shrink-0', active ? 'opacity-70' : 'opacity-50')}>
        {timeAgoKey(session.updated_at, t)}
      </span>
      <div className="relative shrink-0">
        <button
          type="button"
          onClick={(e) => {
            e.stopPropagation();
            setMenuOpen((o) => !o);
          }}
          className={cn(
            'p-0.5 rounded hover:bg-zinc-200 dark:hover:bg-zinc-700 cursor-pointer transition focus:outline-none opacity-0 group-hover:opacity-100',
            active && 'opacity-70 hover:opacity-100',
          )}
          title={t('session.actions', 'Session actions')}
          aria-label={t('session.actions', 'Session actions')}
        >
          <MoreHorizontal size={14} />
        </button>
        {menuOpen && (
          <div
            ref={menuRef}
            onClick={(e) => e.stopPropagation()}
            className="absolute right-0 top-full mt-1 min-w-[160px] rounded-md border border-zinc-200 dark:border-zinc-800 bg-white dark:bg-zinc-900 shadow-lg py-1 z-50"
            role="menu"
          >
            <MenuItem
              icon={Pencil}
              onClick={() => {
                setEditing(true);
                setMenuOpen(false);
              }}
            >
              {t('session.rename', 'Rename')}
            </MenuItem>
            <MenuItem
              icon={session.pinned ? StarOff : Star}
              onClick={() => {
                pinMut.mutate({ id: session.id, pinned: !session.pinned });
                setMenuOpen(false);
              }}
            >
              {session.pinned ? t('session.unpin', 'Unpin') : t('session.pin', 'Pin')}
            </MenuItem>
            <MenuItem
              icon={session.archived ? ArchiveRestore : Archive}
              onClick={() => {
                archiveMut.mutate({ id: session.id, archived: !session.archived });
                setMenuOpen(false);
              }}
            >
              {session.archived ? t('session.unarchive', 'Unarchive') : t('session.archive', 'Archive')}
            </MenuItem>
            <MenuItem
              icon={CopyIcon}
              onClick={() => {
                void navigator.clipboard?.writeText(session.id).catch(() => undefined);
                setMenuOpen(false);
              }}
            >
              {t('session.copyId', 'Copy ID')}
            </MenuItem>
            <div className="my-1 h-px bg-zinc-200 dark:bg-zinc-800" />
            <MenuItem
              danger
              icon={Trash2}
              onClick={() => {
                deleteMut.mutate(session.id);
                setMenuOpen(false);
              }}
            >
              {t('session.delete', 'Delete')}
            </MenuItem>
          </div>
        )}
      </div>
    </div>
  );
}
