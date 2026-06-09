use crate::error::Result;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// OpenAI-compatible tool descriptor. The `parameters` field is a
/// JSON Schema object the model uses to decide what arguments to
/// pass. We send this to the provider as part of the chat request
/// (see `providers::trait_def::ChatRequest::tools`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolDescriptor {
    /// Stable id (e.g. "read_file", "shell", "mcp.github.create_issue").
    /// This is the machine-readable name the model should use to
    /// call the tool; the registry stores tools under this key.
    pub id: String,
    /// Machine-readable name sent to the provider on the wire
    /// (`tools[i].function.name`). For built-in tools this is
    /// identical to `id`; for MCP / future tools that want a
    /// different display name we keep `id` and `name` in sync so
    /// the model's calls land on the registered key. The
    /// `ToolRegistry::resolve_id` helper also accepts fuzzy
    /// variants of this field for model hallucination tolerance.
    pub name: String,
    /// Human-readable label for the UI ("List directory"). Shown
    /// in the tools list and the approval dialog. Optional; when
    /// unset, the UI falls back to `name`.
    #[serde(default)]
    pub display_name: String,
    /// One-sentence description that the model sees when deciding
    /// whether to call the tool. Be concise but specific.
    pub description: String,
    /// JSON Schema object describing the tool's parameters.
    pub parameters: Value,
    /// Optional hint for grouping in the UI ("filesystem", "network", ...).
    #[serde(default)]
    pub category: Option<String>,
    /// True for tools that perform a side effect the user must
    /// approve each time (shell, write_file, http_fetch). The UI
    /// uses this flag to show the permission dialog even when the
    /// default scope is "always".
    #[serde(default)]
    pub requires_approval: bool,
}

impl ToolDescriptor {
    /// Construct a descriptor where `id` and the machine-readable
    /// `name` are kept in sync (the model always sees the canonical
    /// id) and `display_name` carries the human-friendly label.
    pub fn new(
        id: impl Into<String>,
        display_name: impl Into<String>,
        description: impl Into<String>,
        parameters: Value,
        category: Option<String>,
        requires_approval: bool,
    ) -> Self {
        let name = id.into();
        Self {
            id: name.clone(),
            name,
            display_name: display_name.into(),
            description: description.into(),
            parameters,
            category,
            requires_approval,
        }
    }
}

/// The result of executing a tool. `content` is a JSON-serializable
/// structure (a string, an object with multiple fields, etc.) the
/// model sees as the `tool` role message in the next turn.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolResult {
    /// JSON-serializable payload. The chat layer wraps this into
    /// `{ "tool_call_id": ..., "content": <serialized> }` for the
    /// provider's `tool` role message.
    pub content: Value,
    /// If true, the model is told the call failed; the provider may
    /// retry or report the error to the user. Set this instead of
    /// returning an `Err` from `execute` when you want a soft
    /// failure (file not found, etc.) the model can recover from.
    #[serde(default)]
    pub is_error: bool,
}

impl ToolResult {
    pub fn ok(content: impl Into<Value>) -> Self {
        Self {
            content: content.into(),
            is_error: false,
        }
    }

    pub fn err(message: impl Into<String>) -> Self {
        Self {
            content: Value::String(message.into()),
            is_error: true,
        }
    }
}

#[async_trait::async_trait]
pub trait Tool: Send + Sync {
    fn descriptor(&self) -> ToolDescriptor;

    /// Execute the tool with the given arguments. The `args` value
    /// has already been validated against `descriptor().parameters`
    /// by the registry (see `ToolRegistry::dispatch`).
    async fn execute(&self, args: Value) -> Result<ToolResult>;
}

/// Convert a `ToolDescriptor` to OpenAI's wire format that
/// llama-server and other OpenAI-compatible providers expect:
/// ```json
/// {
///   "type": "function",
///   "function": { "name", "description", "parameters" }
/// }
/// ```
/// The `category` and `requires_approval` fields are HeliusAI-
/// specific and are NOT sent to the provider.
pub fn to_openai_spec(d: &ToolDescriptor) -> serde_json::Value {
    serde_json::json!({
        "type": "function",
        "function": {
            "name": d.name,
            "description": d.description,
            "parameters": d.parameters,
        }
    })
}

/// Same as `to_openai_spec` but batched. Returns `None` if empty.
pub fn to_openai_specs(descs: &[ToolDescriptor]) -> Option<Vec<serde_json::Value>> {
    if descs.is_empty() {
        return None;
    }
    Some(descs.iter().map(to_openai_spec).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> ToolDescriptor {
        ToolDescriptor {
            id: "read_file".into(),
            name: "read_file".into(),
            display_name: "Read file".into(),
            description: "Read a file".into(),
            parameters: json!({
                "type": "object",
                "properties": {"path": {"type": "string"}},
                "required": ["path"]
            }),
            category: Some("filesystem".into()),
            requires_approval: true,
        }
    }

    #[test]
    fn openai_spec_has_function_wrapper() {
        let spec = to_openai_spec(&sample());
        assert_eq!(spec["type"], "function");
        assert_eq!(spec["function"]["name"], "read_file");
        assert_eq!(spec["function"]["description"], "Read a file");
        assert_eq!(spec["function"]["parameters"]["required"][0], "path");
    }

    #[test]
    fn openai_spec_omits_heliusai_fields() {
        let spec = to_openai_spec(&sample());
        assert!(spec.get("id").is_none());
        assert!(spec.get("category").is_none());
        assert!(spec.get("requires_approval").is_none());
    }

    #[test]
    fn openai_specs_empty_returns_none() {
        let specs = to_openai_specs(&[]);
        assert!(specs.is_none());
    }

    #[test]
    fn openai_specs_non_empty_returns_vec() {
        let specs = to_openai_specs(&[sample(), sample()]).unwrap();
        assert_eq!(specs.len(), 2);
    }
}
