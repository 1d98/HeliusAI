import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';

import { ThinkingBlock } from './ThinkingBlock';

describe('ThinkingBlock', () => {
  it('renders nothing when content is empty and not streaming', () => {
    const { container } = render(<ThinkingBlock content="" isStreaming={false} />);
    expect(container.firstChild).toBeNull();
  });

  it('shows the Thinking label and Brain icon when not streaming', () => {
    render(<ThinkingBlock content="Let me think..." isStreaming={false} />);
    expect(screen.getByText('Thinking')).toBeInTheDocument();
  });

  it('toggles expanded state when header is clicked', async () => {
    const user = userEvent.setup();
    render(<ThinkingBlock content="hello" isStreaming={false} />);
    const toggle = screen.getByRole('button', { name: /thinking/i });
    expect(toggle).toHaveAttribute('aria-expanded', 'true');
    await user.click(toggle);
    expect(toggle).toHaveAttribute('aria-expanded', 'false');
    await user.click(toggle);
    expect(toggle).toHaveAttribute('aria-expanded', 'true');
  });

  it('shows a spinner (not the Brain icon) when isStreaming=true', () => {
    render(<ThinkingBlock content="reasoning..." isStreaming={true} />);
    expect(screen.getByTestId('thinking-spinner')).toBeInTheDocument();
  });

  it('shows elapsed time and token estimate when isStreaming=true', () => {
    render(<ThinkingBlock content={'a'.repeat(40)} isStreaming={true} />);
    // 40 chars / 4 = 10 tokens
    const elapsed = screen.getByTestId('thinking-elapsed');
    expect(elapsed.textContent).toMatch(/tokens/);
    expect(elapsed.textContent).toMatch(/10/);
  });

  it('shows the "Starting…" placeholder when isStreaming but content is empty', () => {
    render(<ThinkingBlock content="" isStreaming={true} />);
    expect(screen.getByTestId('thinking-starting')).toHaveTextContent('Starting');
  });

  it('hides elapsed info when not streaming', () => {
    render(<ThinkingBlock content="done thinking" isStreaming={false} />);
    expect(screen.queryByTestId('thinking-elapsed')).toBeNull();
  });

  it('shows a token estimate (not elapsed) after streaming', () => {
    render(<ThinkingBlock content={'x'.repeat(40)} isStreaming={false} />);
    expect(screen.getByTestId('thinking-token-estimate')).toBeInTheDocument();
    // 40 chars / 4 = 10 tokens
    expect(screen.getByTestId('thinking-token-estimate').textContent).toMatch(/10 tokens/);
  });

  it('auto-collapses after streaming if content > 500 chars', () => {
    const long = 'x'.repeat(600);
    render(<ThinkingBlock content={long} isStreaming={false} />);
    const toggle = screen.getByRole('button', { name: /thinking/i });
    expect(toggle).toHaveAttribute('aria-expanded', 'false');
  });

  it('keeps expanded for short content after streaming', () => {
    render(<ThinkingBlock content="short" isStreaming={false} />);
    const toggle = screen.getByRole('button', { name: /thinking/i });
    expect(toggle).toHaveAttribute('aria-expanded', 'true');
  });

  it('body has max-h-48 and overflow-y-auto', () => {
    const { container } = render(
      <ThinkingBlock content="some content" isStreaming={false} />,
    );
    const body = container.querySelector('.max-h-48');
    expect(body).not.toBeNull();
    expect(body).toHaveClass('overflow-y-auto');
  });
});
