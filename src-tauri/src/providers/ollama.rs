// Native Ollama `/api/chat` NDJSON streaming. Switched from the
// OpenAI-compatible `/v1/chat/completions` endpoint to access
// `message.thinking` (Qwen3 / DeepSeek / Gemma 4 reasoning) and
// per-request `eval_count` / `prompt_eval_count` / `total_duration`
// metrics on the final `done: true` frame.

use super::trait_def::{
    ChatEvent, ChatMetrics, ChatRequest, ChatStream, ChatUsage, ModelCapabilities, ModelDescriptor,
    Provider, ProviderInfo,
};
use async_stream::try_stream;
use futures_util::StreamExt;
use serde::Deserialize;
use std::time::Duration;

pub const OLLAMA_DEFAULT_BASE_URL: &str = "http://localhost:11434";
pub const OLLAMA_REQUEST_TIMEOUT_SECS: u64 = 300;
pub const OLLAMA_LIST_TIMEOUT_SECS: u64 = 3;
const OLLAMA_SHOW_CONCURRENCY: usize = 4;

/// Per-model info returned by `list_models_with_capabilities`.
///
/// Combines the lightweight `/api/tags` payload with the rich
/// `POST /api/show` payload so the front-end can tell chat models
/// apart from embedding-only ones.
#[derive(Debug, Clone)]
pub struct OllamaModelInfo {
    pub id: String,
    pub display_name: String,
    pub family: Option<String>,
    pub parameter_size: Option<String>,
    pub quantization_level: Option<String>,
    pub context_length: Option<u32>,
    /// True iff the model reports `capabilities` containing `"embedding"`
    /// and NOT containing `"completion"`.
    pub is_embedding_only: bool,
}

#[derive(Debug, Deserialize)]
struct TagsModel {
    name: String,
    #[serde(default)]
    details: Option<TagsModelDetails>,
}

#[derive(Debug, Default, Deserialize)]
struct TagsModelDetails {
    #[serde(default)]
    family: Option<String>,
    #[serde(default)]
    parameter_size: Option<String>,
    #[serde(default)]
    quantization_level: Option<String>,
}

#[derive(Debug, Deserialize)]
struct TagsResponse {
    models: Vec<TagsModel>,
}

#[derive(Debug, Deserialize)]
struct ShowDetails {
    #[serde(default)]
    family: Option<String>,
    #[serde(default)]
    parameter_size: Option<String>,
    #[serde(default)]
    quantization_level: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ShowResponse {
    #[serde(default)]
    capabilities: Option<Vec<String>>,
    #[serde(default)]
    details: Option<ShowDetails>,
    /// `model_info` is a free-form map of arch-specific metadata. We only
    /// use it as a fallback to extract context length when present
    /// (e.g. `*.context_length`).
    #[serde(default)]
    model_info: Option<serde_json::Value>,
}

fn is_embedding_only_cap(caps: &[String]) -> bool {
    let has_embedding = caps.iter().any(|c| c == "embedding");
    if !has_embedding {
        return false;
    }
    // Some chat models are multi-capable (e.g. ["completion", "tools"]).
    // Embedding-only models report just ["embedding"].
    let has_completion = caps.iter().any(|c| c == "completion");
    !has_completion
}

fn context_length_from_model_info(model_info: &serde_json::Value) -> Option<u32> {
    let obj = model_info.as_object()?;
    for (key, value) in obj {
        if key.ends_with(".context_length") {
            if let Some(n) = value.as_u64() {
                return u32::try_from(n).ok();
            }
        }
    }
    None
}

impl OllamaProvider {
    /// Fetch every model available locally with per-model capabilities
    /// derived from `POST /api/show`.
    ///
    /// Strategy:
    /// 1. `GET /api/tags` → list of model names + basic details.
    /// 2. For each model, in parallel (max 4 in flight), `POST /api/show`
    ///    with `{name}`. Capabilities come from the response.
    /// 3. If `/api/show` fails for a particular model (network blip,
    ///    transient 5xx, …) we skip that model — we don't know whether
    ///    it's chat-capable, so the safe choice is to hide it from the
    ///    picker rather than risk a 400 "does not support chat".
    /// 4. Returns one [`OllamaModelInfo`] per model that we successfully
    ///    inspected, in the same order as `/api/tags`.
    pub async fn list_models_with_capabilities(&self) -> Result<Vec<OllamaModelInfo>, String> {
        let tags_url = format!("{}/api/tags", self.base_url);
        let client = Self::build_client(Duration::from_secs(OLLAMA_LIST_TIMEOUT_SECS))?;

        let resp = client.get(&tags_url).send().await.map_err(|e| {
            if e.is_connect() || e.is_timeout() {
                format!(
                    "Ollama unreachable at {}: {e}. Is `ollama serve` running?",
                    self.base_url
                )
            } else {
                format!("GET {tags_url}: {e}")
            }
        })?;
        if !resp.status().is_success() {
            return Err(format!("GET {tags_url}: status {}", resp.status()));
        }
        let parsed: TagsResponse = resp
            .json()
            .await
            .map_err(|e| format!("parse /api/tags response: {e}"))?;

        // Seed every model with the cheap info from /api/tags so we always
        // have a fallback `family`/`parameter_size` even if /api/show
        // omits them.
        let infos: Vec<OllamaModelInfo> = parsed
            .models
            .into_iter()
            .map(|m| {
                let details = m.details.unwrap_or_default();
                OllamaModelInfo {
                    id: m.name.clone(),
                    display_name: m.name,
                    family: details.family,
                    parameter_size: details.parameter_size,
                    quantization_level: details.quantization_level,
                    context_length: None,
                    is_embedding_only: false,
                }
            })
            .collect();

        // Now enrich with /api/show, in parallel with bounded concurrency.
        let show_url = format!("{}/api/show", self.base_url);
        let show_timeout = Duration::from_secs(OLLAMA_LIST_TIMEOUT_SECS);

        // Run /api/show for every model, in parallel with bounded
        // concurrency, and remember which ones we successfully inspected.
        // `None` means: the request failed or returned an unparseable
        // body → we drop the model from the result to avoid exposing
        // a possibly-embedding-only model as a chat target.
        let shows: Vec<Option<ShowResponse>> = {
            let url = show_url.clone();
            let names: Vec<String> = infos.iter().map(|i| i.id.clone()).collect();
            futures_util::stream::iter(names.into_iter().map(|name| {
                let client = client.clone();
                let url = url.clone();
                async move {
                    let body = serde_json::json!({ "name": name });
                    let res = client
                        .post(&url)
                        .timeout(show_timeout)
                        .json(&body)
                        .send()
                        .await;
                    match res {
                        Ok(resp) if resp.status().is_success() => {
                            match resp.json::<ShowResponse>().await {
                                Ok(show) => Some(show),
                                Err(e) => {
                                    tracing::warn!("ollama /api/show parse for {name}: {e}");
                                    None
                                }
                            }
                        }
                        Ok(resp) => {
                            tracing::warn!("ollama /api/show for {name}: status {}", resp.status());
                            None
                        }
                        Err(e) => {
                            tracing::warn!("ollama /api/show for {name}: {e}");
                            None
                        }
                    }
                }
            }))
            .buffer_unordered(OLLAMA_SHOW_CONCURRENCY)
            .collect()
            .await
        };

        // Apply the enriched info, then drop models we couldn't verify.
        let mut out: Vec<OllamaModelInfo> = Vec::with_capacity(infos.len());
        for (mut info, show) in infos.into_iter().zip(shows) {
            let Some(show) = show else {
                continue;
            };
            if let Some(caps) = show.capabilities {
                info.is_embedding_only = is_embedding_only_cap(&caps);
            }
            if let Some(details) = show.details {
                if info.family.is_none() {
                    info.family = details.family;
                }
                if info.parameter_size.is_none() {
                    info.parameter_size = details.parameter_size;
                }
                if info.quantization_level.is_none() {
                    info.quantization_level = details.quantization_level;
                }
            }
            if info.context_length.is_none() {
                if let Some(mi) = show.model_info.as_ref() {
                    info.context_length = context_length_from_model_info(mi);
                }
            }
            out.push(info);
        }

        Ok(out)
    }
}

pub struct OllamaProvider {
    base_url: String,
    info: ProviderInfo,
}

impl OllamaProvider {
    pub fn new(base_url: impl Into<String>) -> Self {
        let info = ProviderInfo {
            id: "ollama-local".to_string(),
            kind: "ollama".to_string(),
            name: "Ollama".to_string(),
            models: vec![],
            capabilities: ModelCapabilities {
                tools: true,
                vision: false,
                json_mode: true,
                parallel_tool_calls: false,
            },
        };
        Self {
            base_url: base_url.into(),
            info,
        }
    }

    pub fn with_default_url() -> Self {
        Self::new(OLLAMA_DEFAULT_BASE_URL)
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    fn detect_vision(model_id: &str) -> bool {
        let lower = model_id.to_lowercase();
        lower.contains("llava") || lower.contains("vision") || lower.contains("vl")
    }

    fn capabilities_for(model_id: &str) -> ModelCapabilities {
        ModelCapabilities {
            tools: true,
            vision: Self::detect_vision(model_id),
            json_mode: true,
            parallel_tool_calls: false,
        }
    }

    fn build_client(timeout: Duration) -> Result<reqwest::Client, String> {
        reqwest::Client::builder()
            .timeout(timeout)
            .build()
            .map_err(|e| format!("client build: {e}"))
    }
}

#[async_trait::async_trait]
impl Provider for OllamaProvider {
    fn info(&self) -> &ProviderInfo {
        &self.info
    }

    async fn list_models(&self) -> Result<Vec<ModelDescriptor>, String> {
        // Use the rich /api/tags + /api/show pipeline so we can tag
        // embedding-only models and hide them from the chat picker.
        // Models we can't verify via /api/show are dropped (see
        // `list_models_with_capabilities`).
        let infos = self.list_models_with_capabilities().await?;
        Ok(infos
            .into_iter()
            .map(|info| {
                let caps = Self::capabilities_for(&info.id);
                ModelDescriptor {
                    id: info.id,
                    display_name: info.display_name,
                    capabilities: caps,
                    context_length: info.context_length,
                    is_embedding_only: info.is_embedding_only,
                }
            })
            .collect())
    }

    async fn stream_chat(&self, req: ChatRequest) -> Result<ChatStream, String> {
        let url = format!("{}/api/chat", self.base_url);
        let client = Self::build_client(Duration::from_secs(OLLAMA_REQUEST_TIMEOUT_SECS))?;

        // Native Ollama API. `think: true` requests reasoning from
        // capable models (Qwen3, DeepSeek R1, Gemma 4, …); models
        // that don't support it simply omit the field on the response.
        // We pass `stream: true` so the response is an SSE stream of
        // NDJSON-ish frames terminated by `{ "done": true, ... }`.
        //
        // Tool calling: Ollama 0.5+ supports a `tools` array. The
        // `ChatRequest::tools` field uses
        // `skip_serializing_if = "Option::is_none"` so an empty
        // (None) value is dropped from the request — Ollama returns
        // an error if it sees an empty `tools` array.
        let mut body = serde_json::json!({
            "model": req.model,
            "messages": req.messages,
            "stream": true,
            "think": true,
            "options": {
                "temperature": req.temperature,
                "num_ctx": req.context_length(),
                "num_predict": req.max_tokens,
            }
        });
        if let Some(tools) = &req.tools {
            if !tools.is_empty() {
                if let Some(obj) = body.as_object_mut() {
                    obj.insert("tools".to_string(), serde_json::Value::Array(tools.clone()));
                }
            }
        }

        let resp = client
            .post(&url)
            .header("Accept", "application/x-ndjson")
            .json(&body)
            .send()
            .await
            .map_err(|e| {
                if e.is_connect() {
                    format!(
                        "Ollama unreachable at {}: {e}. Start `ollama serve` first.",
                        self.base_url
                    )
                } else if e.is_timeout() {
                    format!("Ollama request timeout to {url}: {e}")
                } else {
                    format!("Ollama error: {e}")
                }
            })?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(format!("POST {url}: {status} {body}"));
        }

        let byte_stream = resp.bytes_stream();

        let s = try_stream! {
            // Use a raw-byte buffer so a multibyte UTF-8 character
            // (e.g. Cyrillic 'П' = 0xD0 0x9F or any CJK glyph) split
            // across two HTTP chunks isn't turned into a U+FFFD
            // replacement. Each `\n` boundary ends a complete JSON
            // frame, so a line that successfully splits is — by
            // construction — valid UTF-8 from the server's NDJSON
            // encoder.
            let mut buffer: Vec<u8> = Vec::new();
            let mut stream = byte_stream;

            // Signal that the request has been sent and we're past
            // the connection handshake. Ollama may still be loading
            // the model into memory (prompt_eval_duration), but the
            // front-end now knows the chat pipeline is alive.
            yield ChatEvent::Started;
            // Track best-effort token counts in case the final `done`
            // frame omits `eval_count` / `prompt_eval_count`. We
            // accumulate visible content length as a fallback only
            // when the server provides nothing.
            let mut acc_prompt_tokens: u32 = 0;
            let mut acc_completion_tokens: u32 = 0;
            let mut acc_total_ns: u64 = 0;
            let mut acc_eval_ns: u64 = 0;

            while let Some(chunk) = stream.next().await {
                let bytes = chunk.map_err(|e| format!("stream: {e}"))?;
                buffer.extend_from_slice(&bytes);
                // Native /api/chat streams NDJSON (one JSON object per
                // line). We split on `\n`; empty lines are skipped.
                while let Some(idx) = buffer.iter().position(|b| *b == b'\n') {
                    // Drain up to and including the `\n`.
                    let line_bytes: Vec<u8> = buffer.drain(..=idx).collect();
                    // Drop the trailing `\n` (last byte of the drained range).
                    let line_bytes = &line_bytes[..line_bytes.len() - 1];

                    // A complete NDJSON line must be valid UTF-8.
                    let line = match std::str::from_utf8(line_bytes) {
                        Ok(s) => s,
                        Err(e) => {
                            tracing::warn!(
                                "ollama: invalid utf-8 in NDJSON line: {e}"
                            );
                            continue;
                        }
                    };
                    let trimmed = line.trim();
                    if trimmed.is_empty() {
                        continue;
                    }
                    let parsed: Result<NativeChunk, _> = serde_json::from_str(trimmed);
                    match parsed {
                        Ok(c) => {
                            if let Some(msg) = c.message {
                                if let Some(content) = msg.content {
                                    if !content.is_empty() {
                                        yield ChatEvent::Delta { content };
                                    }
                                }
                                if let Some(thinking) = msg.thinking {
                                    if !thinking.is_empty() {
                                        yield ChatEvent::Thinking { content: thinking };
                                    }
                                }
                                // Tool calls: Ollama's `arguments`
                                // is a structured `Value` (object)
                                // on current builds, but older
                                // versions and OpenAI-compat
                                // proxies may stringise it. Accept
                                // both and pass through as a
                                // `Value`. We synthesise a call id
                                // (`call_<uuid>`) because Ollama
                                // does not assign one — the chat
                                // loop keys tool-result messages
                                // on this id, so it must be unique
                                // and stable for the call.
                                if let Some(tcs) = msg.tool_calls {
                                    for tc in tcs {
                                        if let Some(func) = tc.function {
                                            let name = func.name.unwrap_or_default();
                                            let args = match func.arguments {
                                                Some(serde_json::Value::String(s)) => {
                                                    serde_json::from_str(&s)
                                                        .unwrap_or(serde_json::Value::Null)
                                                }
                                                Some(v) => v,
                                                None => serde_json::Value::Null,
                                            };
                                            yield ChatEvent::ToolCall {
                                                id: format!(
                                                    "call_{}",
                                                    uuid::Uuid::now_v7()
                                                ),
                                                name,
                                                args,
                                            };
                                        }
                                    }
                                }
                            }
                            if c.done {
                                if let Some(p) = c.prompt_eval_count {
                                    acc_prompt_tokens = p;
                                }
                                if let Some(ec) = c.eval_count {
                                    acc_completion_tokens = ec;
                                }
                                if let Some(td) = c.total_duration {
                                    acc_total_ns = td;
                                }
                                if let Some(ed) = c.eval_duration {
                                    acc_eval_ns = ed;
                                }

                                // Compute metrics. Per Ollama docs:
                                //   total_duration: ns from request start to response end
                                //   eval_duration:  ns spent in evaluation (post-TTFT window)
                                // `eval_count` is the number of generated tokens.
                                let total_ms = acc_total_ns / 1_000_000;
                                let eval_secs = (acc_eval_ns as f64) / 1e9;
                                let tps = if eval_secs > 0.0 && acc_completion_tokens > 0 {
                                    (acc_completion_tokens as f64 / eval_secs) as f32
                                } else {
                                    0.0
                                };
                                // For native Ollama we don't have a
                                // separate TTFT signal — total_ms
                                // already covers the full request,
                                // so first_token_ms is left None.
                                if acc_completion_tokens > 0
                                    || acc_prompt_tokens > 0
                                    || acc_total_ns > 0
                                {
                                    yield ChatEvent::Metrics(ChatMetrics {
                                        prompt_tokens: acc_prompt_tokens,
                                        completion_tokens: acc_completion_tokens,
                                        total_duration_ms: total_ms,
                                        first_token_ms: None,
                                        tps,
                                    });
                                }
                                yield ChatEvent::Done {
                                    usage: ChatUsage {
                                        prompt_tokens: acc_prompt_tokens,
                                        completion_tokens: acc_completion_tokens,
                                        total_tokens: acc_prompt_tokens
                                            + acc_completion_tokens,
                                    },
                                    finish_reason: "stop".to_string(),
                                };
                                return;
                            }
                        }
                        Err(e) => tracing::warn!(
                            "ollama native parse: {e}, line: {trimmed}"
                        ),
                    }
                }
            }
            // End of stream: if the server didn't terminate the last
            // frame with a `\n`, attempt to parse the trailing
            // remainder as a final line. Fall back to lossy UTF-8
            // decoding here only — by this point a chunk-boundary
            // corruption is no longer possible, the only failure
            // mode is a genuinely malformed final frame.
            if !buffer.is_empty() {
                if let Ok(line) = std::str::from_utf8(&buffer) {
                    let trimmed = line.trim();
                    if !trimmed.is_empty() {
                        if let Ok(c) = serde_json::from_str::<NativeChunk>(trimmed) {
                            if let Some(msg) = c.message {
                                if let Some(content) = msg.content {
                                    if !content.is_empty() {
                                        yield ChatEvent::Delta { content };
                                    }
                                }
                                if let Some(thinking) = msg.thinking {
                                    if !thinking.is_empty() {
                                        yield ChatEvent::Thinking { content: thinking };
                                    }
                                }
                            }
                            if c.done {
                                if let Some(p) = c.prompt_eval_count {
                                    acc_prompt_tokens = p;
                                }
                                if let Some(ec) = c.eval_count {
                                    acc_completion_tokens = ec;
                                }
                            }
                        }
                    }
                } else {
                    let line = String::from_utf8_lossy(&buffer);
                    tracing::warn!(
                        "ollama: trailing non-utf8 bytes at stream end: {line}"
                    );
                }
                buffer.clear();
            }
            // Stream ended without an explicit `done: true` — emit a
            // Done with whatever we accumulated so the caller can
            // finalise the message.
            yield ChatEvent::Done {
                usage: ChatUsage {
                    prompt_tokens: acc_prompt_tokens,
                    completion_tokens: acc_completion_tokens,
                    total_tokens: acc_prompt_tokens + acc_completion_tokens,
                },
                finish_reason: "stop".to_string(),
            };
        };

        Ok(Box::pin(s))
    }
}

impl ChatRequest {
    /// Backwards-compat shim: returns the explicit `context_length`
    /// field if present. Some providers (Ollama) accept a
    /// per-request `num_ctx`; others ignore it.
    pub fn context_length(&self) -> Option<u32> {
        self.context_length
    }
}

#[derive(Deserialize)]
struct NativeChunk {
    #[serde(default)]
    message: Option<NativeMessage>,
    #[serde(default)]
    done: bool,
    #[serde(default)]
    total_duration: Option<u64>,
    #[serde(default)]
    eval_duration: Option<u64>,
    #[serde(default)]
    prompt_eval_count: Option<u32>,
    #[serde(default)]
    eval_count: Option<u32>,
}

#[derive(Deserialize, Default, Debug)]
struct NativeMessage {
    #[serde(default)]
    content: Option<String>,
    #[serde(default)]
    thinking: Option<String>,
    /// Ollama 0.5+ tool calls attached to the assistant message.
    /// May be empty / absent for plain text replies. Ollama's
    /// wire format uses a structured `arguments` object (unlike
    /// OpenAI's string-typed arguments); we accept both shapes
    /// via `serde_json::Value` and normalise to `Value` in the
    /// loop below.
    #[serde(default)]
    tool_calls: Option<Vec<NativeToolCall>>,
}

#[derive(Deserialize, Default, Debug)]
struct NativeToolCall {
    #[serde(default)]
    function: Option<NativeToolCallFunction>,
}

#[derive(Deserialize, Default, Debug)]
struct NativeToolCallFunction {
    #[serde(default)]
    name: Option<String>,
    /// Ollama may send `arguments` as a structured object
    /// (`{"path": "/x"}`) or — on older builds — as a stringified
    /// JSON fragment. We accept both.
    #[serde(default)]
    arguments: Option<serde_json::Value>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_vision_for_llava() {
        assert!(OllamaProvider::detect_vision("llava:13b"));
        assert!(OllamaProvider::detect_vision("llama3.2-vision:11b"));
        assert!(OllamaProvider::detect_vision("qwen2-vl:7b"));
        assert!(OllamaProvider::detect_vision("llava-llama3:latest"));
        assert!(!OllamaProvider::detect_vision("llama3.1:8b"));
        assert!(!OllamaProvider::detect_vision("gemma3:1b"));
        assert!(!OllamaProvider::detect_vision("mistral:7b"));
    }

    #[test]
    fn capabilities_for_known_models() {
        let caps = OllamaProvider::capabilities_for("llava:13b");
        assert!(caps.vision);
        assert!(caps.tools);
        let caps = OllamaProvider::capabilities_for("llama3.1:8b");
        assert!(!caps.vision);
    }

    #[test]
    fn embedding_only_detection() {
        let embedding_only = vec!["embedding".to_string()];
        assert!(is_embedding_only_cap(&embedding_only));

        let chat = vec!["completion".to_string()];
        assert!(!is_embedding_only_cap(&chat));

        let tools = vec!["completion".to_string(), "tools".to_string()];
        assert!(!is_embedding_only_cap(&tools));

        let multi_no_completion = vec!["embedding".to_string(), "tools".to_string()];
        assert!(is_embedding_only_cap(&multi_no_completion));

        let multi_with_completion = vec![
            "embedding".to_string(),
            "completion".to_string(),
            "tools".to_string(),
        ];
        // Multi-capable: embedding + completion → not embedding-only.
        assert!(!is_embedding_only_cap(&multi_with_completion));

        let empty: Vec<String> = vec![];
        assert!(!is_embedding_only_cap(&empty));
    }

    #[test]
    fn default_url_is_localhost_11434() {
        let p = OllamaProvider::with_default_url();
        assert_eq!(p.base_url(), "http://localhost:11434");
        assert_eq!(p.info().id, "ollama-local");
        assert_eq!(p.info().kind, "ollama");
    }

    #[tokio::test]
    async fn list_models_returns_err_when_ollama_down() {
        // Порт 1 — гарантированно закрыт (privileged + bound by OS as invalid).
        let provider = OllamaProvider::new("http://127.0.0.1:1");
        let result = provider.list_models().await;
        assert!(result.is_err(), "expected Err when Ollama is down");
        let err = result.unwrap_err();
        assert!(
            err.to_lowercase().contains("unreachable") || err.to_lowercase().contains("ollama"),
            "unexpected error message: {err}"
        );
    }

    #[tokio::test]
    async fn list_models_filters_embedding_only() {
        use wiremock::matchers::{method, path};
        use wiremock::{Mock, MockServer, ResponseTemplate};

        let server = MockServer::start().await;

        // /api/tags returns 3 models: a chat, an embedding-only, and a multi-capable.
        Mock::given(method("GET"))
            .and(path("/api/tags"))
            .respond_with(ResponseTemplate::new(200).set_body_string(
                r#"{
                    "models": [
                        { "name": "llama3.1:8b", "details": { "family": "llama", "parameter_size": "8B" } },
                        { "name": "embeddinggemma:latest", "details": { "family": "embedding" } },
                        { "name": "qwen2.5:7b", "details": { "family": "qwen2" } }
                    ]
                }"#,
            ))
            .mount(&server)
            .await;

        // /api/show: dispatch on the JSON body's `name` field via a single
        // dynamic responder. (Wiremock picks the most recently mounted
        // matching mock, so a single dynamic mock is the only reliable
        // way to route by body content.)
        Mock::given(method("POST"))
            .and(path("/api/show"))
            .respond_with(|req: &wiremock::Request| {
                let body: serde_json::Value =
                    req.body_json().unwrap_or_else(|_| serde_json::json!({}));
                let name = body.get("name").and_then(|v| v.as_str()).unwrap_or("");
                let body = match name {
                    "llama3.1:8b" => {
                        r#"{
                        "capabilities": ["completion", "tools"],
                        "details": { "family": "llama", "parameter_size": "8B" }
                    }"#
                    }
                    "embeddinggemma:latest" => {
                        r#"{
                        "capabilities": ["embedding"]
                    }"#
                    }
                    "qwen2.5:7b" => {
                        r#"{
                        "capabilities": ["completion", "tools", "embedding"]
                    }"#
                    }
                    other => panic!("unexpected /api/show name: {other}"),
                };
                ResponseTemplate::new(200).set_body_string(body)
            })
            .mount(&server)
            .await;

        let provider = OllamaProvider::new(server.uri());
        let descriptors = provider.list_models().await.expect("list_models ok");

        // The Rust side surfaces all models, but tags embedding-only ones
        // so the front-end can hide them. The actual filtering happens
        // in AppHeader.tsx — see the `is_embedding_only` test below.
        let by_id: std::collections::HashMap<&str, &crate::providers::ModelDescriptor> =
            descriptors.iter().map(|d| (d.id.as_str(), d)).collect();

        assert_eq!(descriptors.len(), 3, "all models present");

        let llama = by_id["llama3.1:8b"];
        assert!(!llama.is_embedding_only, "llama3.1 is chat-capable");

        let emb = by_id["embeddinggemma:latest"];
        assert!(
            emb.is_embedding_only,
            "embeddinggemma must be flagged as embedding-only"
        );

        let qwen = by_id["qwen2.5:7b"];
        assert!(
            !qwen.is_embedding_only,
            "qwen2.5 with [completion, tools, embedding] is chat-capable"
        );
    }

    #[tokio::test]
    async fn list_models_skips_models_when_show_fails() {
        use wiremock::matchers::{method, path};
        use wiremock::{Mock, MockServer, ResponseTemplate};

        let server = MockServer::start().await;

        Mock::given(method("GET"))
            .and(path("/api/tags"))
            .respond_with(ResponseTemplate::new(200).set_body_string(
                r#"{
                    "models": [
                        { "name": "good:7b" },
                        { "name": "broken:7b" }
                    ]
                }"#,
            ))
            .mount(&server)
            .await;

        // /api/show: return 200 for `good:7b`, 500 for `broken:7b`.
        Mock::given(method("POST"))
            .and(path("/api/show"))
            .respond_with(|req: &wiremock::Request| {
                let body: serde_json::Value =
                    req.body_json().unwrap_or_else(|_| serde_json::json!({}));
                let name = body.get("name").and_then(|v| v.as_str()).unwrap_or("");
                match name {
                    "good:7b" => ResponseTemplate::new(200)
                        .set_body_string(r#"{"capabilities": ["completion"]}"#),
                    "broken:7b" => ResponseTemplate::new(500),
                    other => panic!("unexpected /api/show name: {other}"),
                }
            })
            .mount(&server)
            .await;

        let provider = OllamaProvider::new(server.uri());
        let descriptors = provider.list_models().await.expect("list_models ok");
        let ids: Vec<&str> = descriptors.iter().map(|d| d.id.as_str()).collect();
        assert_eq!(ids, vec!["good:7b"]);
    }

    // ---- Native /api/chat streaming: thinking + metrics ----

    use super::super::trait_def::{
        ChatEvent, ChatMessage, ChatMetrics, ChatRequest, ChatRole, ChatUsage,
    };
    use futures_util::StreamExt;
    use wiremock::matchers::{body_partial_json, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn chat_request() -> ChatRequest {
        ChatRequest {
            model: "gemma4:e2b".to_string(),
            messages: vec![ChatMessage {
                role: ChatRole::User,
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
    async fn stream_chat_emits_thinking_from_message_thinking_field() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/chat"))
            .respond_with(ResponseTemplate::new(200).set_body_string(
                "{\"model\":\"gemma4:e2b\",\"message\":{\"role\":\"assistant\",\"content\":\"Hello\",\"thinking\":\"Let me think...\"},\"done\":false}\n\
                 {\"model\":\"gemma4:e2b\",\"message\":{\"role\":\"assistant\",\"content\":\"\"},\"done\":true,\"total_duration\":1000000000,\"prompt_eval_count\":15,\"eval_count\":42,\"eval_duration\":1000000000}\n",
            ))
            .mount(&server)
            .await;

        let p = OllamaProvider::new(server.uri());
        let mut s = p.stream_chat(chat_request()).await.expect("stream ok");
        let mut deltas: Vec<String> = Vec::new();
        let mut thinkings: Vec<String> = Vec::new();
        let mut done_usage: Option<ChatUsage> = None;
        while let Some(ev) = s.next().await {
            match ev.expect("event") {
                ChatEvent::Delta { content } => deltas.push(content),
                ChatEvent::Thinking { content } => thinkings.push(content),
                ChatEvent::Done { usage, .. } => done_usage = Some(usage),
                _ => {}
            }
        }
        let delta: String = deltas.concat();
        let thinking: String = thinkings.concat();
        assert_eq!(delta, "Hello");
        assert_eq!(thinking, "Let me think...");
        let u = done_usage.expect("done event with usage");
        assert_eq!(u.prompt_tokens, 15);
        assert_eq!(u.completion_tokens, 42);
    }

    #[tokio::test]
    async fn stream_chat_metrics_from_done_event_compute_tps() {
        let server = MockServer::start().await;
        // eval_count=42, eval_duration=1_000_000_000 ns = 1.0 s
        // → tps = 42 / 1.0 = 42.0
        Mock::given(method("POST"))
            .and(path("/api/chat"))
            .respond_with(ResponseTemplate::new(200).set_body_string(
                "{\"model\":\"m\",\"message\":{\"content\":\"ok\"},\"done\":false}\n\
                 {\"model\":\"m\",\"message\":{\"content\":\"\"},\"done\":true,\"total_duration\":2000000000,\"prompt_eval_count\":5,\"eval_count\":42,\"eval_duration\":1000000000}\n",
            ))
            .mount(&server)
            .await;

        let p = OllamaProvider::new(server.uri());
        let mut s = p.stream_chat(chat_request()).await.expect("stream ok");
        let mut metrics: Option<ChatMetrics> = None;
        while let Some(ev) = s.next().await {
            if let Ok(ChatEvent::Metrics(m)) = ev {
                metrics = Some(m);
            }
        }
        let m = metrics.expect("Metrics event");
        assert_eq!(m.prompt_tokens, 5);
        assert_eq!(m.completion_tokens, 42);
        assert_eq!(m.total_duration_ms, 2000);
        // 1e9 ns = 1.0 s; tps = 42 / 1.0 ≈ 42.0
        assert!((m.tps - 42.0).abs() < 0.01, "tps was {}", m.tps);
    }

    #[tokio::test]
    async fn stream_chat_no_thinking_field_emits_no_thinking_event() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/chat"))
            .respond_with(ResponseTemplate::new(200).set_body_string(
                "{\"model\":\"llama3.1:8b\",\"message\":{\"role\":\"assistant\",\"content\":\"hi\"},\"done\":false}\n\
                 {\"model\":\"llama3.1:8b\",\"message\":{\"content\":\"\"},\"done\":true,\"total_duration\":500000000,\"prompt_eval_count\":3,\"eval_count\":1,\"eval_duration\":100000000}\n",
            ))
            .mount(&server)
            .await;

        let p = OllamaProvider::new(server.uri());
        let mut s = p.stream_chat(chat_request()).await.expect("stream ok");
        let mut thinkings = 0;
        while let Some(ev) = s.next().await {
            if let Ok(ChatEvent::Thinking { .. }) = ev {
                thinkings += 1;
            }
        }
        assert_eq!(thinkings, 0, "no thinking for non-reasoning models");
    }

    #[tokio::test]
    async fn stream_chat_request_body_includes_think_true() {
        let server = MockServer::start().await;
        // Match on `think: true` in the request body to confirm we
        // sent the field. If the provider omits `think`, the
        // body_partial_json match fails and we 404 the mock.
        Mock::given(method("POST"))
            .and(path("/api/chat"))
            .and(body_partial_json(serde_json::json!({ "think": true })))
            .respond_with(ResponseTemplate::new(200).set_body_string(
                "{\"model\":\"m\",\"message\":{\"content\":\"ok\"},\"done\":true,\"total_duration\":1000000000,\"eval_count\":1,\"eval_duration\":1000000000}\n",
            ))
            .expect(1)
            .mount(&server)
            .await;

        let p = OllamaProvider::new(server.uri());
        let mut s = p.stream_chat(chat_request()).await.expect("stream ok");
        while let Some(ev) = s.next().await {
            let _ = ev;
        }
        // If the mock didn't match the body_partial_json, it would
        // have returned 404 and stream_chat would have errored.
        // The `expect(1)` is enforced by wiremock at MockServer drop.
    }

    #[tokio::test]
    async fn stream_chat_preserves_cyrillic_in_content() {
        // Sanity check: with our new byte-buffer parser a complete
        // multibyte NDJSON frame (one chunk, no split) must round-trip
        // the Cyrillic characters without U+FFFD replacement.
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/chat"))
            .respond_with(ResponseTemplate::new(200).set_body_string(
                // 'Привет, мир!' (Russian "Hello, world!") embedded raw.
                "{\"model\":\"m\",\"message\":{\"content\":\"Привет, мир!\"},\"done\":false}\n\
                 {\"model\":\"m\",\"message\":{\"content\":\"\"},\"done\":true,\"total_duration\":1000000000,\"eval_count\":1,\"eval_duration\":1000000000}\n",
            ))
            .mount(&server)
            .await;

        let p = OllamaProvider::new(server.uri());
        let mut s = p.stream_chat(chat_request()).await.expect("stream ok");
        let mut deltas: Vec<String> = Vec::new();
        while let Some(ev) = s.next().await {
            if let Ok(ChatEvent::Delta { content }) = ev {
                deltas.push(content);
            }
        }
        assert_eq!(deltas.concat(), "Привет, мир!");
        assert!(
            !deltas.concat().contains('\u{FFFD}'),
            "no replacement chars"
        );
    }

    /// End-to-end test for HIGH-1: a multibyte UTF-8 character split
    /// across two HTTP body chunks must be reassembled correctly. We
    /// stand up a raw `TcpListener` and write the body in two
    /// separate `write` calls so reqwest sees a real chunk
    /// boundary mid-character.
    ///
    /// 'П' is U+041F → UTF-8 bytes `0xD0 0x9F`. We split right
    /// after the leading `0xD0` so the second chunk starts with
    /// `0x9F`.
    #[tokio::test]
    async fn stream_chat_preserves_multibyte_utf8_across_chunks() {
        use tokio::io::AsyncWriteExt;
        use tokio::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let local_addr = listener.local_addr().expect("local_addr");
        let base_url = format!("http://{}", local_addr);

        // Full NDJSON body: a single `done: true` frame with a delta
        // containing the Cyrillic 'П'. The JSON encoder writes the
        // literal UTF-8 bytes for non-ASCII chars, so the on-wire
        // payload includes 0xD0 0x9F rather than \u041F.
        let body_full: &[u8] =
            b"{\"model\":\"m\",\"message\":{\"content\":\"\xd0\x9f\"},\"done\":true,\"total_duration\":1000000000,\"eval_count\":1,\"eval_duration\":1000000000}\n";
        // Split right after the first 0xD0 byte.
        let split_at = body_full
            .iter()
            .position(|b| *b == 0xD0)
            .expect("Cyrillic byte 0xD0 must be present");
        let body1: Vec<u8> = body_full[..=split_at].to_vec();
        let body2: Vec<u8> = body_full[split_at + 1..].to_vec();
        assert_eq!(body1.last().copied(), Some(0xD0));
        assert_eq!(body2.first().copied(), Some(0x9F));

        let body_len = body_full.len();
        // Serve the request on a background task: accept a single
        // connection, write the headers + body in two flushes, then
        // close.
        tokio::spawn(async move {
            if let Ok((mut sock, _)) = listener.accept().await {
                use tokio::io::AsyncReadExt;
                let mut buf = [0u8; 4096];
                let _ = sock.read(&mut buf).await;

                let headers = format!(
                    "HTTP/1.1 200 OK\r\n\
                     Content-Type: application/x-ndjson\r\n\
                     Content-Length: {body_len}\r\n\
                     Connection: close\r\n\
                     \r\n"
                );
                let _ = sock.write_all(headers.as_bytes()).await;
                let _ = sock.flush().await;
                let _ = sock.write_all(&body1).await;
                let _ = sock.flush().await;
                // Force a TCP segment boundary by yielding to the
                // runtime between writes.
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
                let _ = sock.write_all(&body2).await;
                let _ = sock.flush().await;
                let _ = sock.shutdown().await;
            }
        });

        let p = OllamaProvider::new(base_url);
        let mut s = p.stream_chat(chat_request()).await.expect("stream ok");
        let mut deltas: Vec<String> = Vec::new();
        while let Some(ev) = s.next().await {
            if let ChatEvent::Delta { content } = ev.expect("event") {
                deltas.push(content);
            }
        }
        let joined: String = deltas.concat();
        assert_eq!(joined, "П", "split multibyte must reassemble");
        assert!(
            !joined.contains('\u{FFFD}'),
            "no U+FFFD replacement from split multibyte"
        );
    }

    // ---- T3: tool-calling wire format ----

    /// When the caller passes `tools: Some(vec![...])` the request
    /// body must include the `tools` array. Empty / `None` is dropped
    /// (Ollama returns 400 on an empty `tools` array, so we must
    /// not send it when no tools are registered).
    #[tokio::test]
    async fn stream_chat_request_body_includes_tools_when_set() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/chat"))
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
                "{\"model\":\"m\",\"message\":{\"content\":\"ok\"},\"done\":true,\"total_duration\":1000000000,\"eval_count\":1,\"eval_duration\":1000000000}\n",
            ))
            .expect(1)
            .mount(&server)
            .await;

        let p = OllamaProvider::new(server.uri());
        let mut req = chat_request();
        req.tools = Some(vec![serde_json::json!({
            "type": "function",
            "function": {
                "name": "read_file",
                "description": "Read a file"
            }
        })]);
        let mut s = p.stream_chat(req).await.expect("stream ok");
        while let Some(ev) = s.next().await {
            let _ = ev;
        }
        // The mock's `expect(1)` enforces the request was matched.
    }

    /// When `tools` is `None` (or an empty vec) the request must NOT
    /// include a `tools` key. Ollama rejects empty arrays.
    #[tokio::test]
    async fn stream_chat_request_body_omits_tools_when_none() {
        use std::sync::Arc;
        use tokio::sync::Mutex;
        let server = MockServer::start().await;
        // Capture the raw body and assert no `tools` key was sent.
        let captured: Arc<Mutex<Option<serde_json::Value>>> = Arc::new(Mutex::new(None));
        let cap_clone = captured.clone();
        Mock::given(method("POST"))
            .and(path("/api/chat"))
            .respond_with(move |req: &wiremock::Request| {
                let body: serde_json::Value = req
                    .body_json()
                    .unwrap_or_else(|_| serde_json::json!({}));
                let body_clone = body.clone();
                // Store the body in a blocking-friendly way for the
                // test to read. (The mock runs on the tokio runtime.)
                let cap = cap_clone.clone();
                tokio::spawn(async move {
                    *cap.lock().await = Some(body_clone);
                });
                ResponseTemplate::new(200).set_body_string(
                    "{\"model\":\"m\",\"message\":{\"content\":\"ok\"},\"done\":true,\"total_duration\":1000000000,\"eval_count\":1,\"eval_duration\":1000000000}\n",
                )
            })
            .mount(&server)
            .await;

        let p = OllamaProvider::new(server.uri());
        let mut req = chat_request();
        req.tools = None; // explicitly None
        let mut s = p.stream_chat(req).await.expect("stream ok");
        while let Some(ev) = s.next().await {
            let _ = ev;
        }
        // Give the mock's spawn a moment to run.
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        let body = captured.lock().await.clone();
        let body = body.expect("mock must have captured the body");
        assert!(
            body.get("tools").is_none(),
            "tools key must be absent when None, got body: {body}"
        );
    }

    // ---- T3: tool-call wire format ----

    /// When the native /api/chat stream carries
    /// `message.tool_calls`, the provider must parse them and emit
    /// a `ChatEvent::ToolCall` for each. Ollama's `arguments` is
    /// usually a structured object (not a string) — we accept both
    /// shapes for back-compat.
    #[tokio::test]
    async fn stream_chat_parses_message_tool_calls() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/chat"))
            .respond_with(ResponseTemplate::new(200).set_body_string(
                "{\"model\":\"qwen2.5:7b\",\"message\":{\"role\":\"assistant\",\"content\":\"\",\"tool_calls\":[{\"function\":{\"name\":\"list_directory\",\"arguments\":{\"path\":\"/tmp\"}}}]},\"done\":false}\n\
                 {\"model\":\"qwen2.5:7b\",\"message\":{\"role\":\"assistant\",\"content\":\"\"},\"done\":true,\"total_duration\":1000000000,\"eval_count\":1,\"eval_duration\":1000000000}\n",
            ))
            .mount(&server)
            .await;

        let p = OllamaProvider::new(server.uri());
        let mut s = p.stream_chat(chat_request()).await.expect("stream ok");
        let mut tool_calls: Vec<(String, String, serde_json::Value)> = Vec::new();
        while let Some(ev) = s.next().await {
            if let Ok(ChatEvent::ToolCall { id, name, args }) = ev {
                tool_calls.push((id, name, args));
            }
        }
        assert_eq!(tool_calls.len(), 1, "expected exactly one tool call");
        let (id, name, args) = &tool_calls[0];
        assert!(
            id.starts_with("call_"),
            "synthesised id must use the 'call_' prefix, got {id}"
        );
        assert_eq!(name, "list_directory");
        assert_eq!(*args, serde_json::json!({"path": "/tmp"}));
    }

    /// When Ollama stringises `arguments` (older builds, some
    /// OpenAI-compat proxies) the provider must still parse the
    /// payload and emit a `ChatEvent::ToolCall` with a structured
    /// `Value`. We accept both shapes via `serde_json::Value`.
    #[tokio::test]
    async fn stream_chat_parses_message_tool_calls_with_stringified_arguments() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/chat"))
            .respond_with(ResponseTemplate::new(200).set_body_string(
                "{\"model\":\"qwen2.5:7b\",\"message\":{\"role\":\"assistant\",\"content\":\"\",\"tool_calls\":[{\"function\":{\"name\":\"read_file\",\"arguments\":\"{\\\"path\\\":\\\"/etc/hosts\\\"}\"}}]},\"done\":false}\n\
                 {\"model\":\"qwen2.5:7b\",\"message\":{\"role\":\"assistant\",\"content\":\"\"},\"done\":true,\"total_duration\":1000000000,\"eval_count\":1,\"eval_duration\":1000000000}\n",
            ))
            .mount(&server)
            .await;

        let p = OllamaProvider::new(server.uri());
        let mut s = p.stream_chat(chat_request()).await.expect("stream ok");
        let mut tool_calls: Vec<(String, String, serde_json::Value)> = Vec::new();
        while let Some(ev) = s.next().await {
            if let Ok(ChatEvent::ToolCall { id, name, args }) = ev {
                tool_calls.push((id, name, args));
            }
        }
        assert_eq!(tool_calls.len(), 1);
        assert_eq!(tool_calls[0].1, "read_file");
        assert_eq!(tool_calls[0].2, serde_json::json!({"path": "/etc/hosts"}));
    }
}
