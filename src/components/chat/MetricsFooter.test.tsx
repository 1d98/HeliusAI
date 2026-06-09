import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import { MetricsFooter } from './MetricsFooter';

import type { ChatMetrics } from '@/features/chat/types';


const baseMetrics: ChatMetrics = {
  prompt_tokens: 100,
  completion_tokens: 50,
  total_duration_ms: 1234,
  first_token_ms: 200,
  tps: 40.5,
};

describe('MetricsFooter', () => {
  it('renders tps with 1 decimal place', () => {
    render(<MetricsFooter metrics={baseMetrics} />);
    expect(screen.getByText('40.5')).toBeInTheDocument();
  });

  it('renders total time in seconds with 2 decimals', () => {
    render(<MetricsFooter metrics={baseMetrics} />);
    expect(screen.getByText('1.23')).toBeInTheDocument();
  });

  it('renders completion_tokens count', () => {
    render(<MetricsFooter metrics={baseMetrics} />);
    expect(screen.getByText('50')).toBeInTheDocument();
  });

  it('hides prompt section when prompt_tokens = 0', () => {
    render(
      <MetricsFooter
        metrics={{ ...baseMetrics, prompt_tokens: 0 }}
      />,
    );
    expect(screen.queryByText('prompt')).not.toBeInTheDocument();
  });

  it('shows prompt section when prompt_tokens > 0', () => {
    render(<MetricsFooter metrics={baseMetrics} />);
    expect(screen.getByText('100')).toBeInTheDocument();
    expect(screen.getByText('prompt')).toBeInTheDocument();
  });

  it('shows dash instead of tps when tps = 0', () => {
    render(<MetricsFooter metrics={{ ...baseMetrics, tps: 0 }} />);
    expect(screen.getByText('–')).toBeInTheDocument();
  });

  it('estimates prompt tokens from promptChars when prompt_tokens is 0', () => {
    render(
      <MetricsFooter
        metrics={{ ...baseMetrics, prompt_tokens: 0 }}
        promptChars={400}
      />,
    );
    // 400 / 4 = 100, with "~" prefix
    expect(screen.getByText('~100')).toBeInTheDocument();
  });

  it('prefers exact prompt_tokens over estimated value', () => {
    render(<MetricsFooter metrics={baseMetrics} promptChars={9999} />);
    expect(screen.getByText('100')).toBeInTheDocument();
    expect(screen.queryByText('~2499')).not.toBeInTheDocument();
  });
});
