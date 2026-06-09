use crate::error::{AppError, Result};
use crate::tools::tool::{Tool, ToolDescriptor, ToolResult};
use async_trait::async_trait;
use serde_json::{json, Value};
use std::path::PathBuf;
use tokio::io::AsyncWriteExt;

/// Writes text content to a file at `path`. Creates the file (and
/// any missing parent directories) when it does not exist; with
/// `append=true` opens in append mode, otherwise overwrites. The
/// tool is destructive and always requires approval.
pub struct WriteFileTool;

impl Default for WriteFileTool {
    fn default() -> Self {
        Self::new()
    }
}

impl WriteFileTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl Tool for WriteFileTool {
    fn descriptor(&self) -> ToolDescriptor {
        ToolDescriptor::new(
            "write_file",
            "Write file",
            "Write text content to a file. Creates the file if it doesn't exist, or overwrites if it does. Will create parent directories as needed. Use carefully — this is destructive.",
            json!({
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "Absolute path to the file to write."
                    },
                    "content": {
                        "type": "string",
                        "description": "The text content to write to the file."
                    },
                    "append": {
                        "type": "boolean",
                        "description": "If true, append to the file instead of overwriting. Default false."
                    }
                },
                "required": ["path", "content"]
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
        let content = args
            .get("content")
            .and_then(|v| v.as_str())
            .ok_or_else(|| AppError::Invalid("missing argument 'content'".into()))?;
        let append = args
            .get("append")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let path = PathBuf::from(path_str);

        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                tokio::fs::create_dir_all(parent)
                    .await
                    .map_err(AppError::from)?;
            }
        }

        let bytes = content.as_bytes();
        let prev_size = if append {
            tokio::fs::metadata(&path)
                .await
                .ok()
                .map(|m| m.len())
                .unwrap_or(0)
        } else {
            0
        };

        let action = if append {
            let mut file = tokio::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)
                .await
                .map_err(AppError::from)?;
            file.write_all(bytes).await.map_err(AppError::from)?;
            "appended"
        } else {
            tokio::fs::write(&path, bytes)
                .await
                .map_err(AppError::from)?;
            "written"
        };

        Ok(ToolResult::ok(json!({
            "path": path.display().to_string(),
            "action": action,
            "bytes_written": bytes.len(),
            "total_size": prev_size + bytes.len() as u64,
        })))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[tokio::test]
    async fn write_file_creates_new_file() {
        let dir = tempdir().unwrap();
        let p = dir.path().join("a.txt");
        let tool = WriteFileTool::new();
        let res = tool
            .execute(json!({
                "path": p.display().to_string(),
                "content": "hello"
            }))
            .await
            .unwrap();
        assert!(!res.is_error);
        assert_eq!(
            res.content.get("action").and_then(|v| v.as_str()),
            Some("written")
        );
        let on_disk = tokio::fs::read_to_string(&p).await.unwrap();
        assert_eq!(on_disk, "hello");
    }

    #[tokio::test]
    async fn write_file_creates_parent_directories() {
        let dir = tempdir().unwrap();
        let p = dir.path().join("nested").join("deeper").join("f.txt");
        let tool = WriteFileTool::new();
        let res = tool
            .execute(json!({
                "path": p.display().to_string(),
                "content": "deep"
            }))
            .await
            .unwrap();
        assert!(!res.is_error);
        assert!(p.exists());
    }

    #[tokio::test]
    async fn write_file_append_mode_preserves_existing_content() {
        let dir = tempdir().unwrap();
        let p = dir.path().join("log.txt");
        tokio::fs::write(&p, "first\n").await.unwrap();
        let tool = WriteFileTool::new();
        let res = tool
            .execute(json!({
                "path": p.display().to_string(),
                "content": "second\n",
                "append": true
            }))
            .await
            .unwrap();
        assert!(!res.is_error);
        assert_eq!(
            res.content.get("action").and_then(|v| v.as_str()),
            Some("appended")
        );
        let on_disk = tokio::fs::read_to_string(&p).await.unwrap();
        assert_eq!(on_disk, "first\nsecond\n");
    }

    #[tokio::test]
    async fn write_file_overwrite_replaces_content() {
        let dir = tempdir().unwrap();
        let p = dir.path().join("f.txt");
        tokio::fs::write(&p, "old").await.unwrap();
        let tool = WriteFileTool::new();
        tool.execute(json!({
            "path": p.display().to_string(),
            "content": "new"
        }))
        .await
        .unwrap();
        let on_disk = tokio::fs::read_to_string(&p).await.unwrap();
        assert_eq!(on_disk, "new");
    }

    #[tokio::test]
    async fn write_file_missing_path_returns_error() {
        let tool = WriteFileTool::new();
        let res = tool.execute(json!({"content": "x"})).await;
        assert!(res.is_err());
    }

    #[tokio::test]
    async fn write_file_missing_content_returns_error() {
        let tool = WriteFileTool::new();
        let res = tool.execute(json!({"path": "/tmp/x.txt"})).await;
        assert!(res.is_err());
    }
}
