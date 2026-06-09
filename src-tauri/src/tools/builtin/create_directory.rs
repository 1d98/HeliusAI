use crate::error::{AppError, Result};
use crate::tools::tool::{Tool, ToolDescriptor, ToolResult};
use async_trait::async_trait;
use serde_json::{json, Value};
use std::path::PathBuf;
use tokio::fs;

/// Create a new directory (recursively creates parent directories).
/// Returns the absolute path of the created directory. Idempotent —
/// if the directory already exists the tool returns success with
/// `created: false`.
pub struct CreateDirectoryTool;

impl Default for CreateDirectoryTool {
    fn default() -> Self {
        Self::new()
    }
}

impl CreateDirectoryTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl Tool for CreateDirectoryTool {
    fn descriptor(&self) -> ToolDescriptor {
        ToolDescriptor::new(
            "create_directory",
            "Create directory",
            "Create a new directory (recursively creates parent directories). Returns the absolute path of the created directory. No-op if the directory already exists.",
            json!({
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "Absolute path of the directory to create."
                    }
                },
                "required": ["path"]
            }),
            Some("filesystem".into()),
            true,
        )
    }

    async fn execute(&self, args: Value) -> Result<ToolResult> {
        let path_str = args
            .get("path")
            .and_then(|v| v.as_str())
            .ok_or_else(|| AppError::Invalid("missing argument 'path'".into()))?;
        let path = PathBuf::from(path_str);
        let created = !path.exists();
        fs::create_dir_all(&path).await.map_err(AppError::from)?;
        Ok(ToolResult::ok(json!({
            "path": path.display().to_string(),
            "created": created,
        })))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[tokio::test]
    async fn create_directory_success() {
        let dir = tempdir().unwrap();
        let p = dir.path().join("subdir");
        let tool = CreateDirectoryTool::new();
        let res = tool
            .execute(json!({"path": p.display().to_string()}))
            .await
            .unwrap();
        assert!(!res.is_error);
        assert_eq!(
            res.content.get("created").and_then(|v| v.as_bool()),
            Some(true)
        );
        assert!(p.exists() && p.is_dir());
    }

    #[tokio::test]
    async fn create_directory_creates_parents_mkdir_p() {
        let dir = tempdir().unwrap();
        let p = dir.path().join("a").join("b").join("c");
        let tool = CreateDirectoryTool::new();
        let res = tool
            .execute(json!({"path": p.display().to_string()}))
            .await
            .unwrap();
        assert!(!res.is_error);
        assert!(p.exists() && p.is_dir());
    }

    #[tokio::test]
    async fn create_directory_existing_path_is_noop() {
        let dir = tempdir().unwrap();
        let p = dir.path().join("already");
        tokio::fs::create_dir(&p).await.unwrap();
        let tool = CreateDirectoryTool::new();
        let res = tool
            .execute(json!({"path": p.display().to_string()}))
            .await
            .unwrap();
        assert!(!res.is_error);
        assert_eq!(
            res.content.get("created").and_then(|v| v.as_bool()),
            Some(false)
        );
    }

    #[tokio::test]
    async fn create_directory_missing_path_returns_error() {
        let tool = CreateDirectoryTool::new();
        let res = tool.execute(json!({})).await;
        assert!(res.is_err());
    }
}
