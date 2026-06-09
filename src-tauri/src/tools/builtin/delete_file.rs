use crate::error::{AppError, Result};
use crate::tools::tool::{Tool, ToolDescriptor, ToolResult};
use async_trait::async_trait;
use serde_json::{json, Value};
use std::path::PathBuf;
use tokio::fs;

/// Delete a file or directory. By default refuses to delete
/// non-empty directories; pass `recursive: true` to delete them
/// anyway. Destructive and irreversible.
pub struct DeleteFileTool;

impl Default for DeleteFileTool {
    fn default() -> Self {
        Self::new()
    }
}

impl DeleteFileTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl Tool for DeleteFileTool {
    fn descriptor(&self) -> ToolDescriptor {
        ToolDescriptor::new(
            "delete_file",
            "Delete file",
            "Delete a file or directory. By default refuses to delete non-empty directories; set 'recursive: true' to delete them anyway. This is destructive and cannot be undone.",
            json!({
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "Absolute path of the file or directory to delete."
                    },
                    "recursive": {
                        "type": "boolean",
                        "description": "If true, delete directories and their contents recursively. Default false."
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
        let recursive = args
            .get("recursive")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let path = PathBuf::from(path_str);
        if !path.exists() {
            return Ok(ToolResult::err(format!(
                "path not found: {}",
                path.display()
            )));
        }
        let metadata = fs::metadata(&path).await.map_err(AppError::from)?;
        let is_dir = metadata.is_dir();
        if is_dir && !recursive {
            // Verify the directory is actually empty before refusing;
            // empty directories are safe to delete without `recursive`.
            let mut entries = fs::read_dir(&path).await.map_err(AppError::from)?;
            if entries
                .next_entry()
                .await
                .map_err(AppError::from)?
                .is_some()
            {
                return Ok(ToolResult::err(format!(
                    "refusing to delete non-empty directory without recursive: true: {}",
                    path.display()
                )));
            }
            fs::remove_dir(&path).await.map_err(AppError::from)?;
        } else if is_dir {
            fs::remove_dir_all(&path).await.map_err(AppError::from)?;
        } else {
            fs::remove_file(&path).await.map_err(AppError::from)?;
        }
        Ok(ToolResult::ok(json!({
            "path": path.display().to_string(),
            "deleted": true,
            "was_directory": is_dir,
        })))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[tokio::test]
    async fn delete_file_removes_file() {
        let dir = tempdir().unwrap();
        let p = dir.path().join("a.txt");
        tokio::fs::write(&p, "x").await.unwrap();
        let tool = DeleteFileTool::new();
        let res = tool
            .execute(json!({"path": p.display().to_string()}))
            .await
            .unwrap();
        assert!(!res.is_error);
        assert!(!p.exists());
        assert_eq!(
            res.content.get("was_directory").and_then(|v| v.as_bool()),
            Some(false)
        );
    }

    #[tokio::test]
    async fn delete_file_removes_empty_directory() {
        let dir = tempdir().unwrap();
        let p = dir.path().join("empty");
        tokio::fs::create_dir(&p).await.unwrap();
        let tool = DeleteFileTool::new();
        let res = tool
            .execute(json!({"path": p.display().to_string()}))
            .await
            .unwrap();
        assert!(!res.is_error);
        assert!(!p.exists());
    }

    #[tokio::test]
    async fn delete_file_refuses_nonempty_directory_without_recursive() {
        let dir = tempdir().unwrap();
        let p = dir.path().join("nonempty");
        tokio::fs::create_dir(&p).await.unwrap();
        tokio::fs::write(p.join("child.txt"), "x").await.unwrap();
        let tool = DeleteFileTool::new();
        let res = tool
            .execute(json!({"path": p.display().to_string()}))
            .await
            .unwrap();
        assert!(res.is_error);
        assert!(p.exists(), "directory must still exist after refusal");
    }

    #[tokio::test]
    async fn delete_file_recursive_removes_nonempty_directory() {
        let dir = tempdir().unwrap();
        let p = dir.path().join("nonempty");
        tokio::fs::create_dir(&p).await.unwrap();
        tokio::fs::write(p.join("child.txt"), "x").await.unwrap();
        let tool = DeleteFileTool::new();
        let res = tool
            .execute(json!({
                "path": p.display().to_string(),
                "recursive": true
            }))
            .await
            .unwrap();
        assert!(!res.is_error);
        assert!(!p.exists());
        assert_eq!(
            res.content.get("was_directory").and_then(|v| v.as_bool()),
            Some(true)
        );
    }

    #[tokio::test]
    async fn delete_file_missing_path_returns_error_result() {
        let dir = tempdir().unwrap();
        let p = dir.path().join("nope");
        let tool = DeleteFileTool::new();
        let res = tool
            .execute(json!({"path": p.display().to_string()}))
            .await
            .unwrap();
        assert!(res.is_error);
        let msg = res.content.as_str().unwrap();
        assert!(msg.contains("not found"), "got: {msg}");
    }

    #[tokio::test]
    async fn delete_file_missing_arg_returns_app_error() {
        let tool = DeleteFileTool::new();
        let res = tool.execute(json!({})).await;
        assert!(res.is_err());
    }
}
