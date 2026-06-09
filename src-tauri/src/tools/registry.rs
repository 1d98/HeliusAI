use super::tool::{Tool, ToolDescriptor, ToolResult};
use crate::error::{AppError, Result};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

/// Holds the set of tools available to the chat loop. Thread-safe
/// via internal `RwLock` so MCP servers can register/unregister
/// tools at runtime without a `&mut self` borrow.
pub struct ToolRegistry {
    tools: RwLock<HashMap<String, Arc<dyn Tool>>>,
}

impl ToolRegistry {
    pub fn new() -> Self {
        Self {
            tools: RwLock::new(HashMap::new()),
        }
    }

    pub fn register(&self, tool: Arc<dyn Tool>) {
        let id = tool.descriptor().id.clone();
        let mut map = self.tools.write().expect("tool registry poisoned");
        map.insert(id, tool);
    }

    pub fn unregister(&self, id: &str) -> bool {
        let mut map = self.tools.write().expect("tool registry poisoned");
        map.remove(id).is_some()
    }

    pub fn get(&self, id: &str) -> Option<Arc<dyn Tool>> {
        let map = self.tools.read().expect("tool registry poisoned");
        map.get(id).cloned()
    }

    pub fn list(&self) -> Vec<ToolDescriptor> {
        let map = self.tools.read().expect("tool registry poisoned");
        map.values().map(|t| t.descriptor()).collect()
    }

    /// Validate `args` against the tool's JSON Schema, then execute.
    /// Validation is a minimal implementation (we check types for
    /// required fields and basic types). Replace with a real schema
    /// validator if you need rich constraints.
    ///
    /// Accepts the tool's canonical `id` (`"list_directory"`) or any
    /// fuzzy variant the model might emit (`"List directory"`,
    /// `"LIST-DIRECTORY"`, `"list directory"`, …) — see
    /// [`ToolRegistry::resolve_id`].
    pub async fn dispatch(&self, id_or_name: &str, args: Value) -> Result<ToolResult> {
        let canonical_id = self
            .resolve_id(id_or_name)
            .ok_or_else(|| AppError::NotFound(format!("tool '{id_or_name}' is not registered")))?;
        let tool = self
            .get(&canonical_id)
            .expect("just resolved; tool must exist");
        validate_args(&args, &tool.descriptor().parameters)?;
        tool.execute(args).await
    }

    /// Resolve a model-supplied tool name to the canonical id
    /// registered in the registry. The match order is:
    /// 1. Exact id match (`name == "list_directory"`).
    /// 2. Normalised match against every registered id and
    ///    descriptor name — trim, lower-case, then drop spaces,
    ///    `-`, and `_`. `"List directory"`, `"LIST-DIRECTORY"`,
    ///    and `"list directory"` all collapse to `"listdirectory"`
    ///    and resolve to the registered `list_directory` tool.
    ///
    /// Returns `None` when no tool matches. Callers should surface
    /// the missing tool to the model as a soft-fail tool result so
    /// it can recover (e.g. try a different tool) rather than
    /// silently dropping the call.
    pub fn resolve_id(&self, name_or_id: &str) -> Option<String> {
        {
            let map = self.tools.read().expect("tool registry poisoned");
            if map.contains_key(name_or_id) {
                return Some(name_or_id.to_string());
            }
        }
        let needle = normalize_name(name_or_id);
        let map = self.tools.read().expect("tool registry poisoned");
        for (id, tool) in map.iter() {
            if normalize_name(id) == needle {
                return Some(id.clone());
            }
            if normalize_name(&tool.descriptor().name) == needle {
                return Some(id.clone());
            }
        }
        None
    }
}

/// Canonicalise a tool name for fuzzy comparison: trim surrounding
/// whitespace, lower-case, then drop the three separator characters
/// models tend to swap (` `, `-`, `_`). `"  List_Directory  "` and
/// `"LIST-DIRECTORY"` both normalise to `"listdirectory"`.
fn normalize_name(s: &str) -> String {
    s.trim().to_lowercase().replace([' ', '-', '_'], "")
}

impl Default for ToolRegistry {
    fn default() -> Self {
        Self::new()
    }
}

fn validate_args(args: &Value, schema: &Value) -> Result<()> {
    let obj = args
        .as_object()
        .ok_or_else(|| AppError::Invalid("tool args must be a JSON object".into()))?;
    let props = schema.get("properties").and_then(|p| p.as_object());
    let required: Vec<&str> = schema
        .get("required")
        .and_then(|r| r.as_array())
        .map(|a| a.iter().filter_map(|v| v.as_str()).collect())
        .unwrap_or_default();
    for key in required {
        if !obj.contains_key(key) {
            return Err(AppError::Invalid(format!(
                "missing required argument '{key}'"
            )));
        }
    }
    if let Some(props) = props {
        for (k, v) in obj {
            if let Some(prop_schema) = props.get(k) {
                check_type(v, prop_schema)
                    .map_err(|e| AppError::Invalid(format!("argument '{k}': {e}")))?;
            }
        }
    }
    Ok(())
}

fn check_type(value: &Value, schema: &Value) -> std::result::Result<(), String> {
    let expected = schema.get("type").and_then(|t| t.as_str()).unwrap_or("");
    let ok = match expected {
        "string" => value.is_string(),
        "number" | "integer" => value.is_number(),
        "boolean" => value.is_boolean(),
        "array" => value.is_array(),
        "object" => value.is_object(),
        "null" => value.is_null(),
        _ => true, // unknown type -> no check
    };
    if !ok {
        return Err(format!("expected {expected}, got {}", type_name(value)));
    }
    Ok(())
}

fn type_name(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::tool::{Tool, ToolDescriptor, ToolResult};
    use async_trait::async_trait;
    use serde_json::json;
    use std::sync::Arc;

    struct EchoTool;

    #[async_trait]
    impl Tool for EchoTool {
        fn descriptor(&self) -> ToolDescriptor {
            ToolDescriptor {
                id: "echo".into(),
                name: "echo".into(),
                display_name: "Echo".into(),
                description: "Echoes input".into(),
                parameters: json!({
                    "type": "object",
                    "properties": { "text": {"type": "string"} },
                    "required": ["text"]
                }),
                category: None,
                requires_approval: false,
            }
        }
        async fn execute(&self, args: serde_json::Value) -> crate::error::Result<ToolResult> {
            Ok(ToolResult::ok(args))
        }
    }

    #[tokio::test]
    async fn registry_register_get_list() {
        let r = ToolRegistry::new();
        r.register(Arc::new(EchoTool));
        assert!(r.get("echo").is_some());
        assert_eq!(r.list().len(), 1);
    }

    #[tokio::test]
    async fn registry_dispatch_validates_required_args() {
        let r = ToolRegistry::new();
        r.register(Arc::new(EchoTool));
        let result = r.dispatch("echo", json!({})).await;
        assert!(result.is_err(), "missing required arg should fail");
    }

    #[tokio::test]
    async fn registry_dispatch_validates_types() {
        let r = ToolRegistry::new();
        r.register(Arc::new(EchoTool));
        let result = r.dispatch("echo", json!({"text": 123})).await;
        assert!(result.is_err(), "wrong type should fail");
    }

    #[tokio::test]
    async fn registry_dispatch_executes_with_valid_args() {
        let r = ToolRegistry::new();
        r.register(Arc::new(EchoTool));
        let result = r.dispatch("echo", json!({"text": "hello"})).await.unwrap();
        assert!(!result.is_error);
        assert_eq!(result.content, json!({"text": "hello"}));
    }

    #[tokio::test]
    async fn registry_unregister_removes_tool() {
        let r = ToolRegistry::new();
        r.register(Arc::new(EchoTool));
        assert!(r.unregister("echo"));
        assert!(r.get("echo").is_none());
        assert!(!r.unregister("echo"));
    }

    #[tokio::test]
    async fn registry_dispatch_unknown_tool_fails() {
        let r = ToolRegistry::new();
        let result = r.dispatch("nope", json!({})).await;
        assert!(result.is_err());
    }

    struct DisplayNameTool;

    #[async_trait]
    impl Tool for DisplayNameTool {
        fn descriptor(&self) -> ToolDescriptor {
            ToolDescriptor {
                id: "list_directory".into(),
                name: "list_directory".into(),
                display_name: "List directory".into(),
                description: "List a directory".into(),
                parameters: json!({
                    "type": "object",
                    "properties": { "path": {"type": "string"} },
                    "required": ["path"]
                }),
                category: None,
                requires_approval: true,
            }
        }
        async fn execute(&self, args: serde_json::Value) -> crate::error::Result<ToolResult> {
            Ok(ToolResult::ok(args))
        }
    }

    #[test]
    fn resolve_id_finds_by_exact_id() {
        let r = ToolRegistry::new();
        r.register(Arc::new(DisplayNameTool));
        assert_eq!(
            r.resolve_id("list_directory").as_deref(),
            Some("list_directory")
        );
    }

    #[test]
    fn resolve_id_finds_by_normalized_name() {
        let r = ToolRegistry::new();
        r.register(Arc::new(DisplayNameTool));
        for variant in [
            "List directory",
            "LIST-DIRECTORY",
            "list directory",
            "List_Directory",
            "  LIST directory  ",
        ] {
            assert_eq!(
                r.resolve_id(variant).as_deref(),
                Some("list_directory"),
                "variant {variant:?} must resolve to list_directory"
            );
        }
    }

    #[test]
    fn resolve_id_returns_none_for_unknown() {
        let r = ToolRegistry::new();
        r.register(Arc::new(DisplayNameTool));
        assert!(r.resolve_id("not a tool").is_none());
        assert!(r.resolve_id("").is_none());
    }

    #[tokio::test]
    async fn dispatch_uses_resolve_id() {
        // Model emits the display name with a space; dispatch
        // must still find the tool and execute.
        let r = ToolRegistry::new();
        r.register(Arc::new(DisplayNameTool));
        let result = r
            .dispatch("List directory", json!({"path": "/tmp"}))
            .await
            .unwrap();
        assert!(!result.is_error);
        assert_eq!(result.content, json!({"path": "/tmp"}));
    }
}
