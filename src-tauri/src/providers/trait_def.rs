use async_trait::async_trait;
use futures_util::Stream;
use serde::{Deserialize, Serialize};
use std::pin::Pin;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChatRole {
    System,
    User,
    Assistant,
    Tool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: ChatRole,
    pub content: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
    /// OpenAI-style tool calls attached to an assistant message.
    /// Required for the provider to receive the model's previous
    /// `tool_calls` decision on subsequent turns of the tool-calling
    /// loop. Serialized only when present so providers that don't
    /// expect the field (some older OpenAI-compat shims) keep
    /// working.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub tool_calls: Option<Vec<ProviderToolCall>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderToolCall {
    pub id: String,
    #[serde(rename = "type", default = "default_tool_type")]
    pub kind: String,
    pub function: ProviderToolCallFunction,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderToolCallFunction {
    pub name: String,
    /// OpenAI convention: arguments arrive as a *string* (possibly a
    /// partial JSON fragment during streaming), not a structured
    /// object. The chat command serialises the structured `Value` to
    /// a string when copying into the provider request.
    pub arguments: String,
}

fn default_tool_type() -> String {
    "function".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatRequest {
    pub model: String,
    pub messages: Vec<ChatMessage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_tokens: Option<u32>,
    /// Optional context length override sent to providers that accept
    /// it (Ollama `num_ctx`). Default is `None` for back-compat.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context_length: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stream: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tools: Option<Vec<serde_json::Value>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_choice: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default)]
pub struct ChatUsage {
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
    pub total_tokens: u32,
}

/// Streaming metrics attached to the final `ChatEvent::Metrics` event.
///
/// Times are in milliseconds. `first_token_ms` is `None` when no content
/// chunk was observed (e.g. the model produced only reasoning and no
/// visible content). `tps` is computed from time-to-first-token → end-of-stream,
/// i.e. it does NOT include the TTFT itself.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default)]
pub struct ChatMetrics {
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
    pub total_duration_ms: u64,
    pub first_token_ms: Option<u64>,
    /// Tokens per second over the post-TTFT window.
    /// `0.0` if there is no completion token count or no post-TTFT window.
    pub tps: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ModelCapabilities {
    pub tools: bool,
    pub vision: bool,
    pub json_mode: bool,
    pub parallel_tool_calls: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelDescriptor {
    pub id: String,
    pub display_name: String,
    pub capabilities: ModelCapabilities,
    pub context_length: Option<u32>,
    /// True when the model only supports embedding (no chat/completion).
    /// Used by the front-end to hide embedding-only models from the chat picker.
    /// `false` when the provider does not report per-model capabilities.
    #[serde(default)]
    pub is_embedding_only: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderInfo {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub models: Vec<ModelDescriptor>,
    pub capabilities: ModelCapabilities,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ChatEvent {
    Delta {
        content: String,
    },
    /// Reasoning / thinking content emitted by models that support it
    /// (Qwen3, DeepSeek R1, Gemma 4, etc.). Comes from a separate
    /// `message.thinking` field (Ollama native) or is extracted from
    /// `<think>...</think>` tags inside the content (llama.cpp).
    /// Emitted in parallel with `Delta` events.
    Thinking {
        content: String,
    },
    /// Final metrics payload, emitted on the LAST chunk (right before
    /// `Done`). Optional — providers that don't report token counts
    /// (older llama.cpp builds) will not emit this variant at all.
    Metrics(ChatMetrics),
    ToolCall {
        id: String,
        name: String,
        args: serde_json::Value,
    },
    /// Provider has accepted the request and is starting to process
    /// it (post-handshake, post-warmup). Emitted exactly once,
    /// BEFORE the first `Delta` / `Thinking` event, so the front-end
    /// can flip the loading indicator from "Loading model…" to
    /// "Model is thinking…" / "Generating". Providers that can't
    /// tell model-load from generation may emit this as the very
    /// first frame they observe on the stream.
    Started,
    Done {
        usage: ChatUsage,
        finish_reason: String,
    },
    Error {
        message: String,
    },
}

pub type ChatStream = Pin<Box<dyn Stream<Item = Result<ChatEvent, String>> + Send>>;

#[async_trait]
pub trait Provider: Send + Sync {
    fn info(&self) -> &ProviderInfo;
    async fn list_models(&self) -> Result<Vec<ModelDescriptor>, String>;
    async fn stream_chat(&self, req: ChatRequest) -> Result<ChatStream, String>;
    fn capabilities(&self) -> ModelCapabilities {
        self.info().capabilities
    }
}
