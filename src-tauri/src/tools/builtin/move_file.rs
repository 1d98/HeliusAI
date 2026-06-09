use crate::error::{AppError, Result};
use crate::tools::tool::{Tool, ToolDescriptor, ToolResult};
use async_trait::async_trait;
use serde_json::{json, Value};
use std::path::PathBuf;
use tokio::fs;

/// Move or rename a file or directory. The destination must NOT
/// already exist — use `delete_file` first if needed. Missing
/// parent directories of the destination are created automatically.
pub struct MoveFileTool;

impl Default for MoveFileTool {
    fn default() -> Self {
        Self::new()
    }
}

impl MoveFileTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl Tool for MoveFileTool {
    fn descriptor(&self) -> ToolDescriptor {
        ToolDescriptor::new(
            "move_file",
            "Move / rename",
            "Move or rename a file or directory. The destination must not already exist (use delete_file first if needed). Creates missing parent directories of the destination.",
            json!({
                "type": "object",
                "properties": {
                    "from": {
                        "type": "string",
                        "description": "Absolute path of the source file or directory."
                    },
                    "to": {
                        "type": "string",
                        "description": "Absolute path of the destination."
                    }
                },
                "required": ["from", "to"]
            }),
            Some("filesystem".into()),
            true,
        )
    }

    async fn execute(&self, args: Value) -> Result<ToolResult> {
        let from_str = args
            .get("from")
            .and_then(|v| v.as_str())
            .ok_or_else(|| AppError::Invalid("missing argument 'from'".into()))?;
        let to_str = args
            .get("to")
            .and_then(|v| v.as_str())
            .ok_or_else(|| AppError::Invalid("missing argument 'to'".into()))?;
        let from = PathBuf::from(from_str);
        let to = PathBuf::from(to_str);
        if !from.exists() {
            return Ok(ToolResult::err(format!(
                "source not found: {}",
                from.display()
            )));
        }
        if to.exists() {
            return Ok(ToolResult::err(format!(
                "destination already exists: {}",
                to.display()
            )));
        }
        if let Some(parent) = to.parent() {
            if !parent.as_os_str().is_empty() && !parent.exists() {
                fs::create_dir_all(parent).await.map_err(AppError::from)?;
            }
        }
        fs::rename(&from, &to).await.map_err(AppError::from)?;
        Ok(ToolResult::ok(json!({
            "from": from.display().to_string(),
            "to": to.display().to_string(),
            "moved": true,
        })))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[tokio::test]
    async fn move_file_renames_within_same_directory() {
        let dir = tempdir().unwrap();
        let src = dir.path().join("a.txt");
        let dst = dir.path().join("b.txt");
        tokio::fs::write(&src, "x").await.unwrap();
        let tool = MoveFileTool::new();
        let res = tool
            .execute(json!({
                "from": src.display().to_string(),
                "to": dst.display().to_string()
            }))
            .await
            .unwrap();
        assert!(!res.is_error);
        assert!(!src.exists());
        assert!(dst.exists());
    }

    #[tokio::test]
    async fn move_file_creates_parent_dirs_for_destination() {
        let dir = tempdir().unwrap();
        let src = dir.path().join("a.txt");
        let dst = dir.path().join("nested").join("deeper").join("b.txt");
        tokio::fs::write(&src, "x").await.unwrap();
        let tool = MoveFileTool::new();
        let res = tool
            .execute(json!({
                "from": src.display().to_string(),
                "to": dst.display().to_string()
            }))
            .await
            .unwrap();
        assert!(!res.is_error);
        assert!(dst.exists());
    }

    #[tokio::test]
    async fn move_file_existing_destination_returns_error_result() {
        let dir = tempdir().unwrap();
        let src = dir.path().join("a.txt");
        let dst = dir.path().join("b.txt");
        tokio::fs::write(&src, "1").await.unwrap();
        tokio::fs::write(&dst, "2").await.unwrap();
        let tool = MoveFileTool::new();
        let res = tool
            .execute(json!({
                "from": src.display().to_string(),
                "to": dst.display().to_string()
            }))
            .await
            .unwrap();
        assert!(res.is_error);
        assert!(src.exists(), "source must remain on refusal");
        assert!(dst.exists(), "destination must remain on refusal");
    }

    #[tokio::test]
    async fn move_file_missing_source_returns_error_result() {
        let dir = tempdir().unwrap();
        let src = dir.path().join("nope");
        let dst = dir.path().join("dst");
        let tool = MoveFileTool::new();
        let res = tool
            .execute(json!({
                "from": src.display().to_string(),
                "to": dst.display().to_string()
            }))
            .await
            .unwrap();
        assert!(res.is_error);
        let msg = res.content.as_str().unwrap();
        assert!(msg.contains("source not found"), "got: {msg}");
    }

    #[tokio::test]
    async fn move_file_missing_from_returns_app_error() {
        let tool = MoveFileTool::new();
        let res = tool.execute(json!({"to": "/tmp/x"})).await;
        assert!(res.is_err());
    }

    #[tokio::test]
    async fn move_file_missing_to_returns_app_error() {
        let tool = MoveFileTool::new();
        let res = tool.execute(json!({"from": "/tmp/x"})).await;
        assert!(res.is_err());
    }
}
