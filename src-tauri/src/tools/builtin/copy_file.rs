use crate::error::{AppError, Result};
use crate::tools::tool::{Tool, ToolDescriptor, ToolResult};
use async_trait::async_trait;
use serde_json::{json, Value};
use std::path::PathBuf;
use tokio::fs;

/// Copy a single file to a new location. Copies contents + bytes;
/// the destination must not already exist. Directory copies are
/// not supported (use `shell` for `cp -r`).
pub struct CopyFileTool;

impl Default for CopyFileTool {
    fn default() -> Self {
        Self::new()
    }
}

impl CopyFileTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl Tool for CopyFileTool {
    fn descriptor(&self) -> ToolDescriptor {
        ToolDescriptor::new(
            "copy_file",
            "Copy file",
            "Copy a file to a new location. Copies contents and permissions. The destination must not already exist. For directories use the shell tool with 'cp -r'.",
            json!({
                "type": "object",
                "properties": {
                    "from": {
                        "type": "string",
                        "description": "Absolute path of the source file."
                    },
                    "to": {
                        "type": "string",
                        "description": "Absolute path of the destination file."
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
        let from_meta = fs::metadata(&from).await.map_err(AppError::from)?;
        if from_meta.is_dir() {
            return Ok(ToolResult::err(
                "copy_file only supports files. Use shell for directory copies.".to_string(),
            ));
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
        let bytes_copied = fs::copy(&from, &to).await.map_err(AppError::from)?;
        Ok(ToolResult::ok(json!({
            "from": from.display().to_string(),
            "to": to.display().to_string(),
            "bytes_copied": bytes_copied,
        })))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[tokio::test]
    async fn copy_file_success() {
        let dir = tempdir().unwrap();
        let src = dir.path().join("a.txt");
        let dst = dir.path().join("b.txt");
        tokio::fs::write(&src, "hello").await.unwrap();
        let tool = CopyFileTool::new();
        let res = tool
            .execute(json!({
                "from": src.display().to_string(),
                "to": dst.display().to_string()
            }))
            .await
            .unwrap();
        assert!(!res.is_error);
        assert_eq!(
            res.content.get("bytes_copied").and_then(|v| v.as_u64()),
            Some(5)
        );
        assert!(src.exists(), "source must remain after copy");
        assert!(dst.exists(), "destination must exist after copy");
        let on_disk = tokio::fs::read_to_string(&dst).await.unwrap();
        assert_eq!(on_disk, "hello");
    }

    #[tokio::test]
    async fn copy_file_creates_parent_dirs_for_destination() {
        let dir = tempdir().unwrap();
        let src = dir.path().join("a.txt");
        let dst = dir.path().join("nested").join("deeper").join("b.txt");
        tokio::fs::write(&src, "x").await.unwrap();
        let tool = CopyFileTool::new();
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
    async fn copy_file_rejects_directory_source() {
        let dir = tempdir().unwrap();
        let sub = dir.path().join("d");
        tokio::fs::create_dir(&sub).await.unwrap();
        let dst = dir.path().join("d_copy");
        let tool = CopyFileTool::new();
        let res = tool
            .execute(json!({
                "from": sub.display().to_string(),
                "to": dst.display().to_string()
            }))
            .await
            .unwrap();
        assert!(res.is_error);
        let msg = res.content.as_str().unwrap();
        assert!(msg.contains("directory"), "got: {msg}");
    }

    #[tokio::test]
    async fn copy_file_missing_source_returns_error_result() {
        let dir = tempdir().unwrap();
        let dst = dir.path().join("dst");
        let tool = CopyFileTool::new();
        let res = tool
            .execute(json!({
                "from": dir.path().join("nope").display().to_string(),
                "to": dst.display().to_string()
            }))
            .await
            .unwrap();
        assert!(res.is_error);
    }

    #[tokio::test]
    async fn copy_file_existing_destination_returns_error_result() {
        let dir = tempdir().unwrap();
        let src = dir.path().join("a.txt");
        let dst = dir.path().join("b.txt");
        tokio::fs::write(&src, "1").await.unwrap();
        tokio::fs::write(&dst, "2").await.unwrap();
        let tool = CopyFileTool::new();
        let res = tool
            .execute(json!({
                "from": src.display().to_string(),
                "to": dst.display().to_string()
            }))
            .await
            .unwrap();
        assert!(res.is_error);
    }

    #[tokio::test]
    async fn copy_file_missing_from_returns_app_error() {
        let tool = CopyFileTool::new();
        let res = tool.execute(json!({"to": "/tmp/x"})).await;
        assert!(res.is_err());
    }

    #[tokio::test]
    async fn copy_file_missing_to_returns_app_error() {
        let tool = CopyFileTool::new();
        let res = tool.execute(json!({"from": "/tmp/x"})).await;
        assert!(res.is_err());
    }
}
