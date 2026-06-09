export interface ChatMetrics {
  prompt_tokens: number;
  completion_tokens: number;
  total_duration_ms: number;
  first_token_ms: number | null;
  tps: number;
}

export type MessageMetrics = ChatMetrics;
