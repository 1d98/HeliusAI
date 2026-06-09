import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, test, vi } from 'vitest';

import { MessageInput } from './MessageInput';

import { useAttachmentsStore } from '@/features/chat/attachments-store';

function makeFile(name: string, type: string, size = 100): File {
  const f = new File([new Uint8Array(size)], name, { type });
  Object.defineProperty(f, 'path', { value: `/tmp/${name}`, configurable: true });
  return f;
}

function makeDropEvent(files: File[]) {
  return {
    preventDefault: vi.fn(),
    stopPropagation: vi.fn(),
    dataTransfer: {
      files,
    },
  } as unknown as React.DragEvent<HTMLDivElement>;
}

function makeChangeEvent(files: File[]) {
  const input = document.createElement('input');
  Object.defineProperty(input, 'files', {
    value: files,
    configurable: true,
  });
  return {
    target: input,
    preventDefault: vi.fn(),
  } as unknown as React.ChangeEvent<HTMLInputElement>;
}

describe('MessageInput', () => {
  afterEach(() => {
    cleanup();
    useAttachmentsStore.setState({ files: [] });
    vi.restoreAllMocks();
  });

  test('renders textarea, attach button and send button', () => {
    render(<MessageInput onSend={vi.fn()} />);
    expect(screen.getByTestId('message-input-textarea')).toBeInTheDocument();
    expect(screen.getByTestId('message-input-attach')).toBeInTheDocument();
    expect(screen.getByTestId('message-input-send')).toBeInTheDocument();
  });

  test('Enter sends the trimmed text and clears the textarea', () => {
    const onSend = vi.fn();
    render(<MessageInput onSend={onSend} />);
    const ta = screen.getByTestId('message-input-textarea') as HTMLTextAreaElement;
    fireEvent.change(ta, { target: { value: '  hello  ' } });
    fireEvent.keyDown(ta, { key: 'Enter' });
    expect(onSend).toHaveBeenCalledWith('hello');
    expect(ta.value).toBe('');
  });

  test('Shift+Enter does NOT send (newline)', () => {
    const onSend = vi.fn();
    render(<MessageInput onSend={onSend} />);
    const ta = screen.getByTestId('message-input-textarea') as HTMLTextAreaElement;
    fireEvent.change(ta, { target: { value: 'hello' } });
    fireEvent.keyDown(ta, { key: 'Enter', shiftKey: true });
    expect(onSend).not.toHaveBeenCalled();
  });

  test('dragenter shows the drop overlay', () => {
    render(<MessageInput onSend={vi.fn()} />);
    const dz = screen.getByTestId('message-input-dropzone');

    fireEvent.dragEnter(dz, makeDropEvent([]));
    expect(screen.getByTestId('message-input-dropzone-active')).toBeInTheDocument();
  });

  test('drop on the dropzone adds files to the attachments store', () => {
    render(<MessageInput onSend={vi.fn()} />);
    const dz = screen.getByTestId('message-input-dropzone');

    const f1 = makeFile('a.txt', 'text/plain', 50);
    const f2 = makeFile('b.png', 'image/png', 200);

    fireEvent.drop(dz, makeDropEvent([f1, f2]));

    const files = useAttachmentsStore.getState().files;
    expect(files).toHaveLength(2);
    expect(files[0]?.name).toBe('a.txt');
    expect(files[0]?.isImage).toBe(false);
    expect(files[1]?.name).toBe('b.png');
    expect(files[1]?.isImage).toBe(true);
    expect(files[0]?.path).toBe('/tmp/a.txt');
    expect(screen.queryByTestId('message-input-dropzone-active')).toBeNull();
  });

  test('clear is called on send, removing pending attachments', () => {
    useAttachmentsStore.setState({
      files: [
        {
          id: 'x',
          name: 'a.txt',
          size: 10,
          path: '/tmp/a.txt',
          isImage: false,
        },
      ],
    });
    const onSend = vi.fn();
    render(<MessageInput onSend={onSend} />);
    const ta = screen.getByTestId('message-input-textarea') as HTMLTextAreaElement;
    fireEvent.change(ta, { target: { value: 'hi' } });
    fireEvent.keyDown(ta, { key: 'Enter' });

    expect(onSend).toHaveBeenCalledWith('hi');
    expect(useAttachmentsStore.getState().files).toEqual([]);
  });

  test('send button is disabled when disabled=true', () => {
    render(<MessageInput onSend={vi.fn()} disabled={true} />);
    const sendBtn = screen.getByTestId('message-input-send') as HTMLButtonElement;
    expect(sendBtn).toBeDisabled();
  });

  test('Stop button replaces Send when isStreaming=true', () => {
    const onStop = vi.fn();
    render(<MessageInput onSend={vi.fn()} onStop={onStop} isStreaming={true} />);
    const stopBtn = screen.getByRole('button', { name: 'Stop generation' });
    expect(stopBtn).toBeInTheDocument();
    fireEvent.click(stopBtn);
    expect(onStop).toHaveBeenCalled();
  });

  test('file input change adds selected files and resets the input value', () => {
    render(<MessageInput onSend={vi.fn()} />);
    const input = screen.getByTestId(
      'message-input-file-input',
    ) as HTMLInputElement;
    const f = makeFile('note.md', 'text/markdown', 30);
    fireEvent.change(input, makeChangeEvent([f]));

    expect(useAttachmentsStore.getState().files).toHaveLength(1);
    expect(useAttachmentsStore.getState().files[0]?.name).toBe('note.md');
    expect(input.value).toBe('');
  });
});
