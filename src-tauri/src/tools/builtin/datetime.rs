use crate::tools::tool::{Tool, ToolDescriptor, ToolResult};
use async_trait::async_trait;
use chrono::Utc;
use serde_json::json;

pub struct DatetimeTool;

impl Default for DatetimeTool {
    fn default() -> Self {
        Self::new()
    }
}

impl DatetimeTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl Tool for DatetimeTool {
    fn descriptor(&self) -> ToolDescriptor {
        ToolDescriptor::new(
            "datetime",
            "Datetime",
            "Returns the current UTC date and time in ISO 8601 format.",
            json!({
                "type": "object",
                "properties": {}
            }),
            Some("time".into()),
            false,
        )
    }

    async fn execute(&self, _args: serde_json::Value) -> crate::error::Result<ToolResult> {
        let now = Utc::now();
        Ok(ToolResult::ok(json!({
            "utc": now.to_rfc3339(),
            "timestamp": now.timestamp()
        })))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn datetime_returns_iso_timestamp() {
        let tool = DatetimeTool::new();
        let res = tool.execute(json!({})).await.unwrap();
        assert!(!res.is_error);
        let utc = res
            .content
            .get("utc")
            .and_then(|v| v.as_str())
            .expect("utc field");
        // RFC3339 / ISO 8601 with offset
        assert!(chrono::DateTime::parse_from_rfc3339(utc).is_ok());
        let ts = res
            .content
            .get("timestamp")
            .and_then(|v| v.as_i64())
            .expect("timestamp field");
        // Should be within a sane range of "now"
        let now = Utc::now().timestamp();
        assert!((now - ts).abs() < 5);
    }

    /// Regression: the chat command's `execute_tool_call` honours
    /// the descriptor's `requires_approval` flag — datetime is a
    /// pure, side-effect-free call that the user should not have
    /// to approve every turn. The flag must default to `false`
    /// here so the loop in `commands/chat.rs` short-circuits the
    /// approval dialog.
    #[test]
    fn datetime_descriptor_does_not_require_approval() {
        let tool = DatetimeTool::new();
        let d = tool.descriptor();
        assert_eq!(d.id, "datetime");
        assert!(
            !d.requires_approval,
            "datetime must opt out of the approval dialog"
        );
    }
}
