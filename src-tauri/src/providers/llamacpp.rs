use super::trait_def::*;
use crate::sidecar::manager::SidecarManager;
use async_stream::try_stream;
use futures_util::StreamExt;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::Arc;

pub struct LlamacppProvider {
    sidecar: Arc<SidecarManager>,
    info: ProviderInfo,
}

impl LlamacppProvider {
    pub fn new(sidecar: Arc<SidecarManager>) -> Self {
        let info = ProviderInfo {
            id: "llamacpp-local".to_string(),
            kind: "llamacpp".to_string(),
            name: "Local (llama.cpp)".to_string(),
            models: vec![],
            capabilities: ModelCapabilities {
                tools: true,
                vision: false,
                json_mode: true,
                parallel_tool_calls: false,
            },
        };
        Self { sidecar, info }
    }

    async fn base_url(&self) -> Result<String, String> {
        self.sidecar
            .current_info()
            .await
            .map(|i| i.base_url)
            .ok_or_else(|| "sidecar not running".to_string())
    }
}

#[async_trait::async_trait]
impl Provider for LlamacppProvider {
    fn info(&self) -> &ProviderInfo {
        &self.info
    }

    async fn list_models(&self) -> Result<Vec<ModelDescriptor>, String> {
        let base = self.base_url().await?;
        let url = format!("{base}/v1/models");
        let resp = reqwest::get(&url)
            .await
            .map_err(|e| format!("GET {url}: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("GET {url}: status {}", resp.status()));
        }
        #[derive(Deserialize)]
        struct ModelsResp {
            data: Vec<RawModel>,
        }
        #[derive(Deserialize)]
        struct RawModel {
            id: String,
        }
        let parsed: ModelsResp = resp
            .json()
            .await
            .map_err(|e| format!("parse models: {e}"))?;
        Ok(parsed
            .data
            .into_iter()
            .map(|m| ModelDescriptor {
                id: m.id.clone(),
                display_name: m.id,
                capabilities: self.info.capabilities,
                context_length: None,
                is_embedding_only: false,
            })
            .collect())
    }

    async fn stream_chat(&self, req: ChatRequest) -> Result<ChatStream, String> {
        let base = self.base_url().await?;
        let url = format!("{base}/v1/chat/completions");
        let client = reqwest::Client::new();
        // `stream_options.include_usage` makes llama.cpp send a
        // final chunk with `usage` populated but `choices: []` so
        // we can read prompt/completion token counts at end-of-stream.
        // We build the body manually so the new field is always
        // included even when the caller didn't set it.
        let mut body_json =
            serde_json::to_value(&req).map_err(|e| format!("encode request body: {e}"))?;
        if let Some(obj) = body_json.as_object_mut() {
            obj.insert("stream".to_string(), serde_json::Value::Bool(true));
            obj.insert(
                "stream_options".to_string(),
                serde_json::json!({ "include_usage": true }),
            );
        } else {
            return Err("request body is not a JSON object".to_string());
        }
        let resp = client
            .post(&url)
            .header("Accept", "text/event-stream")
            .json(&body_json)
            .send()
            .await
            .map_err(|e| format!("POST {url}: {e}"))?;
        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(format!("POST {url}: {status} {body}"));
        }
        let byte_stream = resp.bytes_stream();

        let s = try_stream! {
            let mut buffer = String::new();
            let mut stream = byte_stream;

            // Signal the request was accepted and we're past the
            // SSE handshake. The model may still be loading
            // (`load_duration` for a cold start can be 5+ seconds on
            // Apple Silicon) — the front-end uses this to flip from
            // "Loading model…" to "Model is thinking…".
            yield ChatEvent::Started;
            // Reasoning models like DeepSeek R1 / Qwen3 sometimes
            // output the reasoning inline inside `delta.content`
            // wrapped in `<think>...</think>` tags rather than via
            // a dedicated `reasoning_content` field. We accumulate
            // `content` chunks, periodically scan for tags, and emit
            // `Thinking` / `Delta` events. `pending_think_buf` is
            // what still hasn't been emitted — typically a partial
            // `<think>` or `</think>` tag carried over between SSE
            // frames.
            let mut pending_think_buf = String::new();
            let mut acc_usage: Option<ChatUsage> = None;
            // Accumulator for streaming tool calls, keyed by the
            // SSE `delta.tool_calls[i].index` field. OpenAI-compat
            // servers may stream a single call across multiple
            // chunks (name in one, arguments continuation in
            // another), so we merge them here and emit a single
            // `ChatEvent::ToolCall` per call at the end of the
            // stream. Drained to `yield` once the server reports
            // `finish_reason` (or sends `[DONE]` without a finish).
            let mut pending_tool_calls: HashMap<u32, PendingToolCall> = HashMap::new();

            // Drain the accumulator and emit one
            // `ChatEvent::ToolCall` per completed call. Idempotent —
            // safe to call more than once (it clears the map).
            // `arguments` is concatenated across SSE chunks as a
            // JSON fragment; we parse it into a `Value` and fall
            // back to `Value::Null` on parse failure so the chat
            // loop still receives the call with an empty args map
            // (better than dropping the call entirely).
            macro_rules! flush_tool_calls {
                () => {
                    for (_, p) in pending_tool_calls.drain() {
                        let args = serde_json::from_str(&p.arguments)
                            .unwrap_or(serde_json::Value::Null);
                        yield ChatEvent::ToolCall {
                            id: p.id,
                            name: p.name,
                            args,
                        };
                    }
                };
            }

            // Inner macro: emit all fully-formed pieces from the
            // head of `buf`, leaving any partial tag at the tail.
            // We can't use a closure that yields, so we inline it.
            macro_rules! emit_drain {
                ($buf:ident) => {
                    loop {
                        let s: &str = $buf.as_str();
                        if let Some(open_idx) = s.find("<think>") {
                            if open_idx > 0 {
                                // open_idx is a char boundary (from find on &str),
                                // but guard anyway for safety.
                                let end = floor_char_boundary(s, open_idx);
                                if end > 0 {
                                    let head: String = $buf[..end].to_string();
                                    $buf.drain(..end);
                                    yield ChatEvent::Delta { content: head };
                                    continue;
                                }
                            }
                            // open_idx == 0: try to find the close tag.
                            let after_open = &$buf["<think>".len()..];
                            if let Some(close_idx) = after_open.find("</think>") {
                                // close_idx is a char boundary; <think> is ASCII
                                // so the start index is too.
                                let start = "<think>".len();
                                let end = start + floor_char_boundary(after_open, close_idx);
                                let reasoning: String = $buf[start..end].to_string();
                                $buf.drain(..end + "</think>".len());
                                yield ChatEvent::Thinking { content: reasoning };
                                continue;
                            } else {
                                // Unclosed <think> — wait for more.
                                break;
                            }
                        } else {
                            // No <think> — emit everything as
                            // content. But we need to keep back
                            // enough tail in case a `<think>` is
                            // split across two SSE frames. We
                            // hold back a small overlap window.
                            // The head_len math operates on bytes
                            // (len() is byte length), so we have
                            // to round down to a char boundary to
                            // avoid slicing inside a multi-byte
                            // UTF-8 codepoint (e.g. Cyrillic `и`
                            // is 2 bytes D0 B8).
                            const HOLD_BACK: usize = 7; // len("<think>")
                            if $buf.len() > HOLD_BACK {
                                let raw_head_len = $buf.len() - HOLD_BACK;
                                let head_len = floor_char_boundary(s, raw_head_len);
                                if head_len > 0 {
                                    let head: String = $buf[..head_len].to_string();
                                    $buf.drain(..head_len);
                                    yield ChatEvent::Delta { content: head };
                                }
                            }
                            break;
                        }
                    }
                };
            }
            // Inner macro: flush whatever is left in the buffer
            // (used at end-of-stream). If an unclosed <think> is
            // pending, treat the remaining text as reasoning.
            macro_rules! emit_flush {
                ($buf:ident) => {
                    if !$buf.is_empty() {
                        if let Some(open_idx) = $buf.find("<think>") {
                            if open_idx > 0 {
                                let head: String = $buf[..open_idx].to_string();
                                $buf.drain(..open_idx);
                                yield ChatEvent::Delta { content: head };
                            }
                            let after_open = &$buf["<think>".len()..];
                            if !after_open.is_empty() {
                                let r = after_open.to_string();
                                $buf.clear();
                                yield ChatEvent::Thinking { content: r };
                            } else {
                                $buf.clear();
                            }
                        } else {
                            let r = $buf.clone();
                            $buf.clear();
                            yield ChatEvent::Delta { content: r };
                        }
                    }
                };
            }

            while let Some(chunk) = stream.next().await {
                let bytes = chunk.map_err(|e| format!("stream: {e}"))?;
                buffer.push_str(&String::from_utf8_lossy(&bytes));
                while let Some(idx) = buffer.find("\n\n") {
                    let event = buffer[..idx].to_string();
                    buffer = buffer[idx + 2..].to_string();
                    for line in event.lines() {
                        if let Some(stripped) = line.strip_prefix("data: ") {
                            if stripped == "[DONE]" {
                                emit_flush!(pending_think_buf);
                                flush_tool_calls!();
                                yield ChatEvent::Done {
                                    usage: acc_usage.unwrap_or_default(),
                                    finish_reason: "stop".to_string(),
                                };
                                return;
                            }
                            match serde_json::from_str::<SseChunk>(stripped) {
                                Ok(chunk) => {
                                    // Usage + timings may arrive in the
                                    // same chunk as `finish_reason`
                                    // (with `choices: []`). Process
                                    // them FIRST so they don't get
                                    // dropped by an empty choices
                                    // array.
                                    if let Some(u) = chunk.usage {
                                        acc_usage = Some(u);
                                    }
                                    // llama-server b9566 returns
                                    // `timings` in the final chunk —
                                    // it carries the most reliable
                                    // `predicted_n` (completion
                                    // tokens) and
                                    // `predicted_per_second` (tok/s)
                                    // because `stream_options.
                                    // include_usage` is broken in
                                    // that build. Emit a Metrics
                                    // event so the UI shows real
                                    // numbers instead of dashes.
                                    if let Some(t) = chunk.timings.clone() {
                                        let total_ms =
                                            (t.predicted_ms as u64)
                                                + (t.prompt_ms as u64);
                                        // TTFT approximation: roughly
                                        // 60% of prompt eval time is
                                        // first-token wait (prompt
                                        // processing + warmup) on
                                        // llama.cpp. The UI only uses
                                        // it for the "X.Xs" hint.
                                        let first_token_ms = Some(
                                            (t.prompt_ms * 0.6) as u64,
                                        );
                                        let metrics = ChatMetrics {
                                            prompt_tokens: t.prompt_n,
                                            completion_tokens: t.predicted_n,
                                            total_duration_ms: total_ms,
                                            first_token_ms,
                                            tps: t.predicted_per_second,
                                        };
                                        yield ChatEvent::Metrics(metrics);
                                    }
                                    for choice in chunk.choices {
                                        if let Some(content) = choice.delta.content {
                                            if !content.is_empty() {
                                                pending_think_buf.push_str(&content);
                                                emit_drain!(pending_think_buf);
                                            }
                                        }
                                        if let Some(reasoning) = choice.delta.reasoning_content {
                                            if !reasoning.is_empty() {
                                                // `reasoning_content`
                                                // is the dedicated
                                                // field — emit
                                                // directly, don't run
                                                // through the tag
                                                // splitter.
                                                yield ChatEvent::Thinking { content: reasoning };
                                            }
                                        }
                                        // OpenAI-style streaming
                                        // tool calls. The server
                                        // may emit the same `index`
                                        // across multiple chunks
                                        // (name in one, argument
                                        // continuation in another)
                                        // and use distinct indexes
                                        // for parallel calls. We
                                        // merge by `index` here and
                                        // emit the completed calls
                                        // at end-of-stream.
                                        if let Some(tcs) = choice.delta.tool_calls {
                                            for tc in tcs {
                                                let idx = tc.index.unwrap_or(0);
                                                let entry = pending_tool_calls
                                                    .entry(idx)
                                                    .or_default();
                                                if let Some(id) = tc.id {
                                                    entry.id = id;
                                                }
                                                if let Some(func) = tc.function {
                                                    if let Some(name) = func.name {
                                                        entry.name = name;
                                                    }
                                                    if let Some(args) = func.arguments {
                                                        entry.arguments.push_str(&args);
                                                    }
                                                }
                                            }
                                        }
                                        if let Some(reason) = choice.finish_reason {
                                            emit_flush!(pending_think_buf);
                                            flush_tool_calls!();
                                            // Build the final usage
                                            // payload, preferring
                                            // `acc_usage` for completion
                                            // / total but ALWAYS
                                            // merging in prompt_tokens
                                            // from `timings` if
                                            // `acc_usage` didn't carry
                                            // them — llama-server
                                            // b9566 often reports
                                            // timings.prompt_n but
                                            // omits usage.prompt_tokens,
                                            // leaving the chat done
                                            // event with a zero
                                            // prompt count.
                                            let usage = {
                                                let from_acc = acc_usage.or(chunk.usage);
                                                let timings = chunk.timings.as_ref();
                                                match (from_acc, timings) {
                                                    (Some(mut u), Some(t)) => {
                                                        if u.prompt_tokens == 0 && t.prompt_n > 0 {
                                                            u.prompt_tokens = t.prompt_n;
                                                            u.total_tokens =
                                                                t.prompt_n + u.completion_tokens;
                                                        }
                                                        if u.completion_tokens == 0
                                                            && t.predicted_n > 0
                                                        {
                                                            u.completion_tokens = t.predicted_n;
                                                            u.total_tokens =
                                                                u.prompt_tokens + t.predicted_n;
                                                        }
                                                        u
                                                    }
                                                    (Some(u), None) => u,
                                                    (None, Some(t)) => ChatUsage {
                                                        prompt_tokens: t.prompt_n,
                                                        completion_tokens: t.predicted_n,
                                                        total_tokens: t.prompt_n + t.predicted_n,
                                                    },
                                                    (None, None) => ChatUsage::default(),
                                                }
                                            };
                                            yield ChatEvent::Done {
                                                usage,
                                                finish_reason: reason,
                                            };
                                            return;
                                        }
                                    }
                                }
                                Err(e) => {
                                    tracing::warn!("SSE parse error: {e}, line: {stripped}");
                                }
                            }
                        }
                    }
                }
            }
        };

        Ok(Box::pin(s))
    }
}

#[derive(Deserialize, Default, Debug, Clone)]
struct Timings {
    #[serde(default)]
    prompt_n: u32,
    #[serde(default)]
    prompt_ms: f64,
    #[serde(default)]
    predicted_n: u32,
    #[serde(default)]
    predicted_ms: f64,
    #[serde(default)]
    predicted_per_second: f32,
}

#[derive(Deserialize)]
struct SseChunk {
    choices: Vec<SseChoice>,
    #[serde(default)]
    usage: Option<ChatUsage>,
    /// llama-server b9566 reports per-request timings in the final
    /// chunk (often alongside `usage` or in the `finish_reason`
    /// chunk). `stream_options.include_usage` is unreliable on
    /// b9566 — timings are the most reliable source of truth for
    /// token counts and tok/s on this build.
    #[serde(default)]
    timings: Option<Timings>,
}

#[derive(Deserialize)]
struct SseChoice {
    delta: SseDelta,
    #[serde(default)]
    finish_reason: Option<String>,
}

#[derive(Deserialize, Default)]
struct SseDelta {
    #[serde(default)]
    content: Option<String>,
    #[serde(default)]
    reasoning_content: Option<String>,
    /// OpenAI-style streaming tool-call deltas. The server may emit
    /// these piecemeal: a `tc-1` chunk with just `name`, then a
    /// follow-up chunk with the `arguments` continuation, and a
    /// separate index for a second parallel call. We accumulate by
    /// `index` in a HashMap and emit a single `ChatEvent::ToolCall`
    /// per completed call when the stream ends.
    #[serde(default)]
    tool_calls: Option<Vec<SseToolCall>>,
}

#[derive(Deserialize, Default, Debug, Clone)]
struct SseToolCall {
    #[serde(default)]
    id: Option<String>,
    /// Streaming index — the same index spans multiple SSE chunks
    /// for a single tool call. Defaults to 0 (single-call streams).
    #[serde(default)]
    index: Option<u32>,
    #[serde(default)]
    function: Option<SseToolCallFunction>,
}

#[derive(Deserialize, Default, Debug, Clone)]
struct SseToolCallFunction {
    #[serde(default)]
    name: Option<String>,
    /// OpenAI convention: arguments arrive as a (possibly partial)
    /// JSON string, not a structured object. We concatenate across
    /// chunks and parse at end-of-stream.
    #[serde(default)]
    arguments: Option<String>,
}

/// In-flight accumulator for a streaming tool call. The same index
/// may receive multiple `SseToolCall` chunks; we merge their
/// fields and only emit a `ChatEvent::ToolCall` once the stream
/// ends (or `finish_reason` is observed) so the chat loop gets a
/// complete, parseable payload.
#[derive(Default, Debug, Clone)]
struct PendingToolCall {
    id: String,
    name: String,
    arguments: String,
}

/// One piece produced by [`split_thinking`].
#[derive(Debug, PartialEq, Eq)]
#[allow(dead_code)] // used only by tests; production code inlines the same logic
pub(crate) enum ThinkingPiece<'a> {
    /// Text between `<think>` and `</think>` (or after an unclosed
    /// `<think>` if the model never closed it).
    Reasoning(&'a str),
    /// Text outside the reasoning block — the actual content.
    Content(&'a str),
}

/// Split a content string into reasoning / content pieces based on
/// `<think>...</think>` tags.
///
/// This is a pure helper used by the test suite to verify the same
/// state machine that runs inline in `stream_chat`. The production
/// SSE loop inlines the equivalent logic so it can `yield` events
/// from inside the `async_stream` macro.
///
/// Handles:
/// - `<think>reasoning</think> content`  → `[Reasoning, Content]`
/// - `<think>\nmulti\nline</think>`     → `[Reasoning("multi\nline"), Content("")]`
/// - `<think>partial_reason`            → `[Reasoning("partial_reason")]`  (unclosed)
/// - `plain content`                    → `[Content("plain content")]`
/// - empty string                       → `[]`
#[allow(dead_code)]
pub(crate) fn split_thinking(s: &str) -> Vec<ThinkingPiece<'_>> {
    if s.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut rest = s;
    while !rest.is_empty() {
        if let Some(open_idx) = rest.find("<think>") {
            if open_idx > 0 {
                out.push(ThinkingPiece::Content(&rest[..open_idx]));
            }
            let after_open = &rest[open_idx + "<think>".len()..];
            if let Some(close_idx) = after_open.find("</think>") {
                out.push(ThinkingPiece::Reasoning(&after_open[..close_idx]));
                rest = &after_open[close_idx + "</think>".len()..];
            } else {
                // Unclosed think block — treat the rest as reasoning.
                out.push(ThinkingPiece::Reasoning(after_open));
                rest = "";
            }
        } else {
            out.push(ThinkingPiece::Content(rest));
            rest = "";
        }
    }
    out
}

/// Find the largest char boundary at or before `byte_idx` in `s`.
/// Returns the byte index of the start of the codepoint that contains
/// `byte_idx`, or `byte_idx` itself if it's already on a boundary.
/// Returns `s.len()` when `byte_idx >= s.len()`.
///
/// This is used by the SSE-thinking tag splitter to safely slice into
/// buffers that may contain multi-byte UTF-8 characters (Cyrillic,
/// CJK, emoji, etc.) when the buffer is being held back to detect a
/// possible `<think>` tag split across frames.
fn floor_char_boundary(s: &str, byte_idx: usize) -> usize {
    if byte_idx >= s.len() {
        return s.len();
    }
    let mut i = byte_idx;
    while i > 0 && !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_sse_data_line() {
        let line = r#"data: {"choices":[{"delta":{"content":"hi"}}]}"#;
        assert!(line.starts_with("data: "));
        let json_str = &line[6..];
        let chunk: SseChunk = serde_json::from_str(json_str).unwrap();
        assert_eq!(chunk.choices.len(), 1);
        assert_eq!(chunk.choices[0].delta.content.as_deref(), Some("hi"));
    }

    #[test]
    fn parse_sse_done_marker() {
        let line = "data: [DONE]";
        let stripped = line.strip_prefix("data: ").unwrap();
        assert_eq!(stripped, "[DONE]");
    }

    #[test]
    fn parse_sse_full_buffer() {
        let mut buf = String::new();
        buf.push_str("data: {\"choices\":[{\"delta\":{\"content\":\"He\"}}]}\n\n");
        buf.push_str("data: {\"choices\":[{\"delta\":{\"content\":\"llo\"}}]}\n\n");
        buf.push_str("data: [DONE]\n\n");
        let mut events = vec![];
        while let Some(idx) = buf.find("\n\n") {
            let event = buf[..idx].to_string();
            buf = buf[idx + 2..].to_string();
            for line in event.lines() {
                if let Some(stripped) = line.strip_prefix("data: ") {
                    if stripped == "[DONE]" {
                        events.push("done".to_string());
                    } else if let Ok(c) = serde_json::from_str::<SseChunk>(stripped) {
                        for ch in c.choices {
                            if let Some(content) = ch.delta.content {
                                events.push(content);
                            }
                        }
                    }
                }
            }
        }
        assert_eq!(events, vec!["He", "llo", "done"]);
    }

    // ---- split_thinking state machine ----

    #[test]
    fn split_thinking_simple() {
        let pieces = split_thinking("<think>reasoning</think>hello");
        assert_eq!(
            pieces,
            vec![
                ThinkingPiece::Reasoning("reasoning"),
                ThinkingPiece::Content("hello"),
            ]
        );
    }

    #[test]
    fn split_thinking_multiline() {
        let input = "<think>\nline1\nline2\n</think>\nresponse";
        let pieces = split_thinking(input);
        assert_eq!(
            pieces,
            vec![
                ThinkingPiece::Reasoning("\nline1\nline2\n"),
                ThinkingPiece::Content("\nresponse"),
            ]
        );
    }

    #[test]
    fn split_thinking_unclosed_treats_rest_as_reasoning() {
        let pieces = split_thinking("<think>partial reason");
        assert_eq!(pieces, vec![ThinkingPiece::Reasoning("partial reason")]);
    }

    #[test]
    fn split_thinking_plain_content() {
        let pieces = split_thinking("just a normal answer");
        assert_eq!(pieces, vec![ThinkingPiece::Content("just a normal answer")]);
    }

    #[test]
    fn split_thinking_empty() {
        assert!(split_thinking("").is_empty());
    }

    #[test]
    fn split_thinking_multiple_blocks() {
        let input = "<think>a</think>b<think>c</think>d";
        let pieces = split_thinking(input);
        assert_eq!(
            pieces,
            vec![
                ThinkingPiece::Reasoning("a"),
                ThinkingPiece::Content("b"),
                ThinkingPiece::Reasoning("c"),
                ThinkingPiece::Content("d"),
            ]
        );
    }

    // ---- multi-byte UTF-8 safety (regression: emit_drain panic on Cyrillic) ----

    #[test]
    fn floor_char_boundary_safety() {
        // ASCII — already on boundaries
        assert_eq!(floor_char_boundary("hello", 0), 0);
        assert_eq!(floor_char_boundary("hello", 5), 5);
        // Cyrillic: "привет" — each char is 2 bytes (D0 B8 etc.)
        // 'и' is at bytes 4..6, 'в' at 6..8, 'е' at 8..10, 'т' at 10..12
        let s = "привет";
        assert_eq!(
            floor_char_boundary(s, 5),
            4,
            "must step back from inside 'и'"
        );
        assert_eq!(floor_char_boundary(s, 4), 4, "boundary at start of 'и'");
        assert_eq!(floor_char_boundary(s, 6), 6, "boundary at end of 'и'");
        assert_eq!(floor_char_boundary(s, 0), 0);
        assert_eq!(floor_char_boundary(s, 12), 12);
        // 4-byte emoji: "hi 😀!" — '😀' is bytes 3..7
        let s2 = "hi 😀!";
        assert_eq!(
            floor_char_boundary(s2, 5),
            3,
            "must step back from inside emoji"
        );
        assert_eq!(floor_char_boundary(s2, 7), 7, "boundary at end of emoji");
        assert_eq!(floor_char_boundary(s2, 3), 3, "boundary at start of emoji");
        // Out of range returns len
        assert_eq!(floor_char_boundary("hi", 100), 2);
    }

    #[test]
    fn split_thinking_with_multibyte_chars_does_not_panic() {
        // Russian: "и" is 2 bytes (D0 B8). The old code would panic
        // when slicing `pending_think_buf` with a byte index that
        // landed inside `и`. This test guards split_thinking as a
        // representative of the same code path.
        let pieces = split_thinking("привет мир");
        assert_eq!(pieces, vec![ThinkingPiece::Content("привет мир")]);
    }

    #[test]
    fn split_thinking_with_multibyte_in_thinking_block() {
        let pieces = split_thinking("<think>привет</think>ответ");
        assert_eq!(
            pieces,
            vec![
                ThinkingPiece::Reasoning("привет"),
                ThinkingPiece::Content("ответ"),
            ]
        );
    }

    #[test]
    fn split_thinking_emoji_multibyte() {
        // 4-byte UTF-8 emoji
        let pieces = split_thinking("hi 😀 there");
        assert_eq!(pieces, vec![ThinkingPiece::Content("hi 😀 there")]);
    }

    #[test]
    fn split_thinking_emoji_in_thinking() {
        let pieces = split_thinking("<think>😀</think>end");
        assert_eq!(
            pieces,
            vec![
                ThinkingPiece::Reasoning("😀"),
                ThinkingPiece::Content("end"),
            ]
        );
    }

    #[test]
    fn floor_char_boundary_matches_hold_back_scenario() {
        // Reproduce the exact panic scenario: pending_think_buf holds
        // "привет" (12 bytes = 6 chars × 2 bytes), HOLD_BACK = 7,
        // so raw_head_len = 12 - 7 = 5, which lands inside 'и'
        // (bytes 4..6). The old code did `&buf[..5]` → panic.
        // With the fix, floor_char_boundary must step back to 4.
        let s = "привет";
        let raw_head_len = s.len() - 7;
        let safe = floor_char_boundary(s, raw_head_len);
        assert!(
            s.is_char_boundary(safe),
            "floor_char_boundary returned non-boundary: {safe}"
        );
        assert_eq!(safe, 4);
    }

    // ---- wiremock-backed integration tests ----

    use crate::sidecar::{SidecarInfo, SidecarState};
    use futures_util::StreamExt;
    use std::path::PathBuf;
    use std::sync::Arc;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    /// Build a `LlamacppProvider` whose `SidecarManager` reports the
    /// given wiremock server as the running sidecar.
    async fn provider_for(server: &MockServer) -> LlamacppProvider {
        let sm = Arc::new(SidecarManager::new(PathBuf::from("/tmp/fake-llama")));
        sm.set_info_for_test(SidecarInfo {
            model_id: "fake".to_string(),
            model_path: PathBuf::new(),
            base_url: server.uri(),
            port: 0,
            pid: 0,
            state: SidecarState::Ready,
        })
        .await;
        LlamacppProvider::new(sm)
    }

    fn chat_request() -> ChatRequest {
        ChatRequest {
            model: "test-model".to_string(),
            messages: vec![crate::providers::trait_def::ChatMessage {
                role: crate::providers::trait_def::ChatRole::User,
                content: "hi".to_string(),
                name: None,
                tool_call_id: None,
                tool_calls: None,
            }],
            temperature: None,
            max_tokens: None,
            context_length: None,
            stream: Some(true),
            tools: None,
            tool_choice: None,
        }
    }

    #[tokio::test]
    async fn stream_chat_includes_include_usage_in_request_body() {
        use wiremock::matchers::body_partial_json;

        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .and(body_partial_json(serde_json::json!({
                "stream_options": { "include_usage": true }
            })))
            .respond_with(ResponseTemplate::new(200).set_body_string(
                "data: {\"choices\":[{\"delta\":{\"content\":\"hi\"}}]}\n\n\
                 data: {\"choices\":[],\"usage\":{\"prompt_tokens\":1,\"completion_tokens\":1,\"total_tokens\":2}}\n\n\
                 data: [DONE]\n\n",
            ))
            .mount(&server)
            .await;

        let p = provider_for(&server).await;
        let mut s = p.stream_chat(chat_request()).await.expect("stream_chat ok");
        while let Some(ev) = s.next().await {
            let _ = ev;
        }
    }

    #[tokio::test]
    async fn stream_chat_usage_extraction_emits_done_with_usage() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(ResponseTemplate::new(200).set_body_string(
                "data: {\"choices\":[{\"delta\":{\"content\":\"He\"}}]}\n\n\
                 data: {\"choices\":[{\"delta\":{\"content\":\"llo\"},\"finish_reason\":\"stop\"}],\"usage\":{\"prompt_tokens\":7,\"completion_tokens\":2,\"total_tokens\":9}}\n\n\
                 data: [DONE]\n\n",
            ))
            .mount(&server)
            .await;

        let p = provider_for(&server).await;
        let mut s = p.stream_chat(chat_request()).await.expect("stream_chat ok");
        let mut saw_done = false;
        while let Some(ev) = s.next().await {
            if let Ok(ChatEvent::Done { usage, .. }) = ev {
                assert_eq!(usage.prompt_tokens, 7);
                assert_eq!(usage.completion_tokens, 2);
                assert_eq!(usage.total_tokens, 9);
                saw_done = true;
            }
        }
        assert!(saw_done, "expected Done event with usage");
    }

    #[tokio::test]
    async fn stream_chat_thinking_extraction_inline_tags() {
        let server = MockServer::start().await;
        // content with embedded <think>...</think> block (DeepSeek R1 / Qwen3
        // style when llama.cpp is built without --reasoning-format).
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(ResponseTemplate::new(200).set_body_string(
                "data: {\"choices\":[{\"delta\":{\"content\":\"<think>reasoning</think>hello\"}}]}\n\n\
                 data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}]}\n\n\
                 data: [DONE]\n\n",
            ))
            .mount(&server)
            .await;

        let p = provider_for(&server).await;
        let mut s = p.stream_chat(chat_request()).await.expect("stream_chat ok");
        let mut deltas: Vec<String> = Vec::new();
        let mut thinkings: Vec<String> = Vec::new();
        while let Some(ev) = s.next().await {
            match ev {
                Ok(ChatEvent::Delta { content }) => deltas.push(content),
                Ok(ChatEvent::Thinking { content }) => thinkings.push(content),
                _ => {}
            }
        }
        let delta: String = deltas.concat();
        let thinking: String = thinkings.concat();
        assert_eq!(delta, "hello");
        assert_eq!(thinking, "reasoning");
    }

    #[tokio::test]
    async fn stream_chat_thinking_extraction_multiline() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(ResponseTemplate::new(200).set_body_string(
                "data: {\"choices\":[{\"delta\":{\"content\":\"<think>\\nline1\\nline2\\n</think>\\nresponse\"}}]}\n\n\
                 data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}]}\n\n\
                 data: [DONE]\n\n",
            ))
            .mount(&server)
            .await;

        let p = provider_for(&server).await;
        let mut s = p.stream_chat(chat_request()).await.expect("stream_chat ok");
        let mut deltas: Vec<String> = Vec::new();
        let mut thinkings: Vec<String> = Vec::new();
        while let Some(ev) = s.next().await {
            match ev {
                Ok(ChatEvent::Delta { content }) => deltas.push(content),
                Ok(ChatEvent::Thinking { content }) => thinkings.push(content),
                _ => {}
            }
        }
        let delta: String = deltas.concat();
        let thinking: String = thinkings.concat();
        assert_eq!(thinking, "\nline1\nline2\n");
        assert_eq!(delta, "\nresponse");
    }

    #[tokio::test]
    async fn stream_chat_thinking_extraction_partial_chunk() {
        let server = MockServer::start().await;
        // Split across two SSE frames: first half carries
        // "<think>reason" (no closing tag yet), second carries
        // "ing</think>content" (closes the tag).
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(ResponseTemplate::new(200).set_body_string(
                "data: {\"choices\":[{\"delta\":{\"content\":\"<think>reason\"}}]}\n\n\
                 data: {\"choices\":[{\"delta\":{\"content\":\"ing</think>content\"}}]}\n\n\
                 data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}]}\n\n\
                 data: [DONE]\n\n",
            ))
            .mount(&server)
            .await;

        let p = provider_for(&server).await;
        let mut s = p.stream_chat(chat_request()).await.expect("stream_chat ok");
        let mut deltas: Vec<String> = Vec::new();
        let mut thinkings: Vec<String> = Vec::new();
        while let Some(ev) = s.next().await {
            match ev {
                Ok(ChatEvent::Delta { content }) => deltas.push(content),
                Ok(ChatEvent::Thinking { content }) => thinkings.push(content),
                _ => {}
            }
        }
        let delta: String = deltas.concat();
        let thinking: String = thinkings.concat();
        assert_eq!(thinking, "reasoning");
        assert_eq!(delta, "content");
    }

    #[tokio::test]
    async fn stream_chat_dedicated_reasoning_content_field() {
        // When llama.cpp is built with --reasoning-format, the
        // reasoning arrives on a separate `reasoning_content` field
        // and `content` carries the user-visible answer only.
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(ResponseTemplate::new(200).set_body_string(
                "data: {\"choices\":[{\"delta\":{\"reasoning_content\":\"r1\"}}]}\n\n\
                 data: {\"choices\":[{\"delta\":{\"content\":\"a1\"}}]}\n\n\
                 data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}]}\n\n\
                 data: [DONE]\n\n",
            ))
            .mount(&server)
            .await;

        let p = provider_for(&server).await;
        let mut s = p.stream_chat(chat_request()).await.expect("stream_chat ok");
        let mut deltas: Vec<String> = Vec::new();
        let mut thinkings: Vec<String> = Vec::new();
        while let Some(ev) = s.next().await {
            match ev {
                Ok(ChatEvent::Delta { content }) => deltas.push(content),
                Ok(ChatEvent::Thinking { content }) => thinkings.push(content),
                _ => {}
            }
        }
        let delta: String = deltas.concat();
        let thinking: String = thinkings.concat();
        assert_eq!(delta, "a1");
        assert_eq!(thinking, "r1");
    }

    #[tokio::test]
    async fn stream_chat_parses_timings_field() {
        // Regression: on llama-server b9566 the
        // `stream_options.include_usage` flag is broken (no usage
        // arrives in the final chunk), but the server still
        // returns a top-level `timings` object with the
        // per-request predicted_n / predicted_per_second. The
        // provider must turn that into a `ChatEvent::Metrics` so
        // the UI shows real numbers instead of dashes.
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(ResponseTemplate::new(200).set_body_string(
                "data: {\"choices\":[{\"delta\":{\"content\":\"hi\"}}]}\n\n\
                 data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}],\"timings\":{\"cache_n\":0,\"prompt_n\":22,\"prompt_ms\":255.927,\"predicted_n\":8,\"predicted_ms\":170.605,\"predicted_per_token_ms\":21.33,\"predicted_per_second\":46.89}}\n\n\
                 data: [DONE]\n\n",
            ))
            .mount(&server)
            .await;

        let p = provider_for(&server).await;
        let mut s = p.stream_chat(chat_request()).await.expect("stream_chat ok");
        let mut metrics_event: Option<ChatMetrics> = None;
        while let Some(ev) = s.next().await {
            if let Ok(ChatEvent::Metrics(m)) = ev {
                metrics_event = Some(m);
            }
        }
        let m = metrics_event.expect("provider must emit Metrics from timings field");
        assert_eq!(m.prompt_tokens, 22, "prompt_tokens from timings.prompt_n");
        assert_eq!(
            m.completion_tokens, 8,
            "completion_tokens from timings.predicted_n"
        );
        assert!(
            (m.tps - 46.89).abs() < 0.01,
            "tps from timings.predicted_per_second, got {}",
            m.tps
        );
        // total_duration_ms = prompt_ms + predicted_ms (rounded down
        // to ms)
        assert!(m.total_duration_ms >= 400 && m.total_duration_ms <= 500);
    }

    #[tokio::test]
    async fn stream_chat_no_timings_field_does_not_emit_metrics() {
        // When the server omits the `timings` field, the
        // provider must not emit a Metrics event (the fallback
        // in `run_stream_loop` will synthesise one from
        // accumulated content + elapsed wall-clock).
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(ResponseTemplate::new(200).set_body_string(
                "data: {\"choices\":[{\"delta\":{\"content\":\"hi\"}}]}\n\n\
                 data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}]}\n\n\
                 data: [DONE]\n\n",
            ))
            .mount(&server)
            .await;

        let p = provider_for(&server).await;
        let mut s = p.stream_chat(chat_request()).await.expect("stream_chat ok");
        let mut saw_metrics = false;
        while let Some(ev) = s.next().await {
            if matches!(ev, Ok(ChatEvent::Metrics(_))) {
                saw_metrics = true;
            }
        }
        assert!(!saw_metrics, "no Metrics event when timings are absent");
    }

    #[tokio::test]
    async fn stream_chat_done_event_carries_prompt_from_timings_when_usage_omits_it() {
        // Regression: llama-server b9566 often reports a usage
        // block with `prompt_tokens: 0` in the final SSE chunk
        // while timings.prompt_n carries the real count (21 in
        // this test). The Done event must carry the backfilled
        // prompt_tokens (merged from timings) so the persisted
        // ChatMessage and the `chat://done` event agree with the
        // Metrics event the UI already saw.
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(ResponseTemplate::new(200).set_body_string(
                "data: {\"choices\":[{\"delta\":{\"content\":\"He\"}}]}\n\n\
                 data: {\"choices\":[{\"delta\":{\"content\":\"llo\"}}]}\n\n\
                 data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}],\
                        \"usage\":{\"prompt_tokens\":0,\"completion_tokens\":50,\"total_tokens\":0},\
                        \"timings\":{\"cache_n\":0,\"prompt_n\":21,\"prompt_ms\":241.47,\
                                    \"predicted_n\":50,\"predicted_ms\":1221.557,\
                                    \"predicted_per_token_ms\":24.43,\
                                    \"predicted_per_second\":40.93}}\n\n\
                 data: [DONE]\n\n",
            ))
            .mount(&server)
            .await;

        let p = provider_for(&server).await;
        let mut s = p.stream_chat(chat_request()).await.expect("stream_chat ok");
        let mut done_usage: Option<ChatUsage> = None;
        while let Some(ev) = s.next().await {
            if let Ok(ChatEvent::Done { usage, .. }) = ev {
                done_usage = Some(usage);
            }
        }
        let u = done_usage.expect("Done event must be emitted");
        assert_eq!(
            u.prompt_tokens, 21,
            "prompt_tokens must be backfilled from timings.prompt_n, got {}",
            u.prompt_tokens
        );
        assert_eq!(u.completion_tokens, 50);
        assert_eq!(u.total_tokens, 71);
    }

    // ---- T3: tool-calling wire format ----

    /// When the caller passes `tools: Some(vec![...])` the request
    /// body must include the `tools` array. The body is built with
    /// `serde_json::to_value(&req)` which respects
    /// `skip_serializing_if = "Option::is_none"` on `ChatRequest`,
    /// so an empty `tools: None` is dropped — llama-server's
    /// OpenAI-compat shim rejects an empty `tools` array.
    #[tokio::test]
    async fn stream_chat_request_body_includes_tools_when_set() {
        use wiremock::matchers::body_partial_json;

        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .and(body_partial_json(serde_json::json!({
                "tools": [{
                    "type": "function",
                    "function": {
                        "name": "read_file",
                        "description": "Read a file"
                    }
                }]
            })))
            .respond_with(ResponseTemplate::new(200).set_body_string(
                "data: {\"choices\":[{\"delta\":{\"content\":\"hi\"}}]}\n\n\
                 data: [DONE]\n\n",
            ))
            .expect(1)
            .mount(&server)
            .await;

        let p = provider_for(&server).await;
        let mut req = chat_request();
        req.tools = Some(vec![serde_json::json!({
            "type": "function",
            "function": {
                "name": "read_file",
                "description": "Read a file"
            }
        })]);
        let mut s = p.stream_chat(req).await.expect("stream_chat ok");
        while let Some(ev) = s.next().await {
            let _ = ev;
        }
        // `expect(1)` on the mock enforces the request was matched.
    }

    /// When `tools` is `None` the body must NOT include a `tools`
    /// key. This is enforced by the `skip_serializing_if` on
    /// `ChatRequest::tools`.
    #[tokio::test]
    async fn stream_chat_request_body_omits_tools_when_none() {
        use std::sync::Arc;
        use tokio::sync::Mutex;
        let server = MockServer::start().await;
        let captured: Arc<Mutex<Option<serde_json::Value>>> = Arc::new(Mutex::new(None));
        let cap_clone = captured.clone();
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(move |req: &wiremock::Request| {
                let body: serde_json::Value =
                    req.body_json().unwrap_or_else(|_| serde_json::json!({}));
                let body_clone = body.clone();
                let cap = cap_clone.clone();
                tokio::spawn(async move {
                    *cap.lock().await = Some(body_clone);
                });
                ResponseTemplate::new(200).set_body_string(
                    "data: {\"choices\":[{\"delta\":{\"content\":\"hi\"}}]}\n\n\
                     data: [DONE]\n\n",
                )
            })
            .mount(&server)
            .await;

        let p = provider_for(&server).await;
        let mut req = chat_request();
        req.tools = None;
        let mut s = p.stream_chat(req).await.expect("stream_chat ok");
        while let Some(ev) = s.next().await {
            let _ = ev;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        let body = captured.lock().await.clone();
        let body = body.expect("mock must have captured the body");
        assert!(
            body.get("tools").is_none(),
            "tools key must be absent when None, got body: {body}"
        );
    }

    // ---- T3: tool-call wire format ----

    /// When the SSE stream carries `delta.tool_calls`, the provider
    /// must parse them and emit a `ChatEvent::ToolCall` for each
    /// completed call. The arguments may arrive as a partial JSON
    /// string spread across multiple chunks — we concatenate and
    /// parse on `[DONE]`.
    #[tokio::test]
    async fn stream_chat_parses_delta_tool_calls() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(ResponseTemplate::new(200).set_body_string(
                "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"call_1\",\"function\":{\"name\":\"read_file\",\"arguments\":\"{\\\"\"}}]}}]}\n\n\
                 data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"arguments\":\"path\\\":\\\"/tmp/x\\\"}\"}}]}}]}\n\n\
                 data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"tool_calls\"}]}\n\n\
                 data: [DONE]\n\n",
            ))
            .mount(&server)
            .await;

        let p = provider_for(&server).await;
        let mut s = p.stream_chat(chat_request()).await.expect("stream_chat ok");
        let mut tool_calls: Vec<(String, String, serde_json::Value)> = Vec::new();
        while let Some(ev) = s.next().await {
            if let Ok(ChatEvent::ToolCall { id, name, args }) = ev {
                tool_calls.push((id, name, args));
            }
        }
        assert_eq!(tool_calls.len(), 1, "expected exactly one tool call");
        assert_eq!(tool_calls[0].0, "call_1");
        assert_eq!(tool_calls[0].1, "read_file");
        assert_eq!(tool_calls[0].2, serde_json::json!({"path": "/tmp/x"}));
    }

    /// Parallel tool calls (distinct `index` values in a single
    /// stream) must both be surfaced. The accumulator merges
    /// per-index and emits one `ChatEvent::ToolCall` per call.
    #[tokio::test]
    async fn stream_chat_parses_parallel_delta_tool_calls() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(ResponseTemplate::new(200).set_body_string(
                "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"a\",\"function\":{\"name\":\"read_file\",\"arguments\":\"{}\"}},{\"index\":1,\"id\":\"b\",\"function\":{\"name\":\"list_directory\",\"arguments\":\"{}\"}}]}}]}\n\n\
                 data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"tool_calls\"}]}\n\n\
                 data: [DONE]\n\n",
            ))
            .mount(&server)
            .await;

        let p = provider_for(&server).await;
        let mut s = p.stream_chat(chat_request()).await.expect("stream_chat ok");
        let mut tool_calls: Vec<(String, String)> = Vec::new();
        while let Some(ev) = s.next().await {
            if let Ok(ChatEvent::ToolCall { id, name, .. }) = ev {
                tool_calls.push((id, name));
            }
        }
        assert_eq!(tool_calls.len(), 2, "expected two parallel tool calls");
        let ids: std::collections::HashSet<&str> =
            tool_calls.iter().map(|(id, _)| id.as_str()).collect();
        assert!(ids.contains("a"));
        assert!(ids.contains("b"));
    }
}
