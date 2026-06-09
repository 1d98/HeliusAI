import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import { MessageList } from './MessageList';

import type { ChatMessage } from '@/features/sessions/api';

describe('MessageList', () => {
  it('returns null when sessionId is missing', () => {
    const { container } = render(
      <MessageList
        sessionId={null}
        messages={[]}
        streamingContent=""
      />,
    );
    expect(container.firstChild).toBeNull();
  });

  it('shows the empty-state hint when no messages and not streaming', () => {
    render(
      <MessageList
        sessionId="s1"
        messages={[]}
        streamingContent=""
        streamingThinking=""
        isStreaming={false}
      />,
    );
    expect(screen.getByText(/start a conversation/i)).toBeInTheDocument();
  });

  it('renders the streaming MessageItem when isStreaming=true even with empty content', () => {
    // Regression: when the provider is still in the warmup /
    // thinking phase and no content has streamed yet, the user
    // should still see the streaming bubble (with the spinner
    // Thinking block) so the UI doesn't look frozen.
    render(
      <MessageList
        sessionId="s1"
        messages={[]}
        streamingContent=""
        streamingThinking=""
        isStreaming={true}
      />,
    );
    expect(screen.getByTestId('thinking-block')).toBeInTheDocument();
    expect(screen.getByTestId('thinking-spinner')).toBeInTheDocument();
    // The empty-state hint must NOT be shown when streaming.
    expect(screen.queryByText(/start a conversation/i)).toBeNull();
  });

  it('renders the streaming MessageItem when only thinking is present', () => {
    render(
      <MessageList
        sessionId="s1"
        messages={[]}
        streamingContent=""
        streamingThinking="step 1..."
        isStreaming={true}
      />,
    );
    const block = screen.getByTestId('thinking-block');
    expect(block).toBeInTheDocument();
    expect(block.textContent).toContain('step 1...');
  });

  it('does not render the streaming MessageItem when no stream is active', () => {
    render(
      <MessageList
        sessionId="s1"
        messages={[]}
        streamingContent=""
        streamingThinking=""
        isStreaming={false}
      />,
    );
    expect(screen.queryByTestId('thinking-block')).toBeNull();
  });

  it('renders the loading indicator when loadingState is "starting"', () => {
    render(
      <MessageList
        sessionId="s1"
        messages={[]}
        streamingContent=""
        streamingThinking=""
        loadingState="starting"
        isStreaming={true}
      />,
    );
    const indicator = screen.getByTestId('chat-loading-indicator');
    expect(indicator).toHaveAttribute('data-loading-state', 'starting');
  });

  it('renders the loading indicator when loadingState is "started"', () => {
    render(
      <MessageList
        sessionId="s1"
        messages={[]}
        streamingContent=""
        streamingThinking=""
        loadingState="started"
        isStreaming={true}
      />,
    );
    const indicator = screen.getByTestId('chat-loading-indicator');
    expect(indicator).toHaveAttribute('data-loading-state', 'started');
  });

  it('hides the loading indicator when loadingState is "complete"', () => {
    render(
      <MessageList
        sessionId="s1"
        messages={[]}
        streamingContent=""
        streamingThinking=""
        loadingState="complete"
        isStreaming={false}
      />,
    );
    expect(screen.queryByTestId('chat-loading-indicator')).toBeNull();
  });

  it('does not render tool messages even when present in the list', () => {
    const messages: ChatMessage[] = [
      { id: '1', role: 'user', content: 'hi', created_at: 0 },
      {
        id: '2',
        role: 'assistant',
        content: '',
        created_at: 1,
        tool_calls: [{ id: 'tc1', name: 'read_file', args: {} }],
      },
      {
        id: '3',
        role: 'tool',
        content: '{"result":"secret"}',
        created_at: 2,
        tool_call_id: 'tc1',
        name: 'read_file',
      },
      { id: '4', role: 'assistant', content: 'here is the file', created_at: 3 },
    ];

    render(
      <MessageList
        sessionId="s1"
        messages={messages}
        streamingContent=""
        streamingThinking=""
        isStreaming={false}
      />,
    );

    // Raw tool payload must not leak into the DOM.
    expect(screen.queryByText('"result":"secret"')).toBeNull();
    expect(screen.queryByText('{"result":"secret"}')).toBeNull();
    // Surrounding turns are still rendered.
    expect(screen.getByText('hi')).toBeInTheDocument();
    expect(screen.getByText('here is the file')).toBeInTheDocument();
    // Tool summary chip is shown for the assistant that called the tool.
    expect(screen.getByTestId('tool-summary')).toBeInTheDocument();
    expect(screen.getByText('read_file')).toBeInTheDocument();
  });

  it('renders multiple tool names in a single summary chip', () => {
    const messages: ChatMessage[] = [
      { id: '1', role: 'user', content: 'do stuff', created_at: 0 },
      {
        id: '2',
        role: 'assistant',
        content: '',
        created_at: 1,
        tool_calls: [
          { id: 'tc1', name: 'read_file', args: {} },
          { id: 'tc2', name: 'write_file', args: {} },
        ],
      },
      {
        id: '3',
        role: 'tool',
        content: 'a',
        created_at: 2,
        tool_call_id: 'tc1',
        name: 'read_file',
      },
      {
        id: '4',
        role: 'tool',
        content: 'b',
        created_at: 3,
        tool_call_id: 'tc2',
        name: 'write_file',
      },
      { id: '5', role: 'assistant', content: 'done', created_at: 4 },
    ];

    render(
      <MessageList
        sessionId="s1"
        messages={messages}
        streamingContent=""
        streamingThinking=""
        isStreaming={false}
      />,
    );

    expect(screen.getByText('Used 2 tools')).toBeInTheDocument();
    expect(screen.getByText('read_file')).toBeInTheDocument();
    expect(screen.getByText('write_file')).toBeInTheDocument();
  });

  it('shows a streaming tool summary when toolResults arrive mid-stream', () => {
    render(
      <MessageList
        sessionId="s1"
        messages={[]}
        streamingContent=""
        streamingThinking=""
        isStreaming={true}
        toolResults={[
          { id: 'tc1', name: 'read_file', content: 'x', isError: false },
        ]}
      />,
    );

    expect(screen.getByTestId('tool-summary')).toBeInTheDocument();
    expect(screen.getByText('Used 1 tool')).toBeInTheDocument();
    expect(screen.getByText('read_file')).toBeInTheDocument();
  });
});
