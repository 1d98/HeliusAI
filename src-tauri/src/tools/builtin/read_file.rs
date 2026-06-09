use crate::error::{AppError, Result};
use crate::tools::tool::{Tool, ToolDescriptor, ToolResult};
use async_trait::async_trait;
use serde_json::{json, Value};
use std::path::PathBuf;

/// Reads a UTF-8 text file (or the first N bytes of any file).
/// Path must exist. Binary detection: rejects files that contain
/// NUL bytes in the first 8 KB. Default max bytes: 1 MB.
pub struct ReadFileTool;

impl Default for ReadFileTool {
    fn default() -> Self {
        Self::new()
    }
}

impl ReadFileTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl Tool for ReadFileTool {
    fn descriptor(&self) -> ToolDescriptor {
        ToolDescriptor::new(
            "read_file",
            "Read file",
            "Read the contents of a UTF-8 text file. Returns the file content as a string. Binary files are rejected.",
            json!({
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "Absolute path to the file to read."
                    },
                    "max_bytes": {
                        "type": "integer",
                        "description": "Maximum number of bytes to read. Default 1,048,576 (1 MB)."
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
        let max_bytes = args
            .get("max_bytes")
            .and_then(|v| v.as_u64())
            .unwrap_or(1_048_576);
        let path = PathBuf::from(path_str);
        if !path.exists() {
            return Ok(ToolResult::err(format!(
                "file not found: {}",
                path.display()
            )));
        }
        if !path.is_file() {
            return Ok(ToolResult::err(format!(
                "not a regular file: {}",
                path.display()
            )));
        }
        let bytes = tokio::fs::read(&path).await.map_err(AppError::from)?;
        // Binary detection
        let probe = &bytes[..bytes.len().min(8192)];
        if probe.contains(&0u8) {
            return Ok(ToolResult::err(format!(
                "refusing to read binary file: {} ({} bytes)",
                path.display(),
                bytes.len()
            )));
        }
        let len = bytes.len() as u64;
        let truncated = len > max_bytes;
        let slice = if truncated {
            &bytes[..max_bytes as usize]
        } else {
            &bytes[..]
        };
        let content = String::from_utf8_lossy(slice).to_string();
        Ok(ToolResult::ok(json!({
            "path": path.display().to_string(),
            "bytes": len,
            "truncated": truncated,
            "content": content
        })))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[tokio::test]
    async fn read_file_success_utf8() {
        let dir = tempdir().unwrap();
        let p = dir.path().join("hello.txt");
        tokio::fs::write(&p, "hello world").await.unwrap();
        let tool = ReadFileTool::new();
        let res = tool
            .execute(json!({"path": p.display().to_string()}))
            .await
            .unwrap();
        assert!(!res.is_error);
        let content = res.content.get("content").and_then(|v| v.as_str()).unwrap();
        assert_eq!(content, "hello world");
        assert_eq!(
            res.content.get("truncated").and_then(|v| v.as_bool()),
            Some(false)
        );
    }

    #[tokio::test]
    async fn read_file_rejects_binary() {
        let dir = tempdir().unwrap();
        let p = dir.path().join("blob.bin");
        let mut data = vec![b'a', b'b', b'c'];
        data.push(0u8);
        data.extend_from_slice(b"more");
        tokio::fs::write(&p, &data).await.unwrap();
        let tool = ReadFileTool::new();
        let res = tool
            .execute(json!({"path": p.display().to_string()}))
            .await
            .unwrap();
        assert!(res.is_error);
        let msg = res.content.as_str().unwrap();
        assert!(msg.contains("binary"), "got: {msg}");
    }

    #[tokio::test]
    async fn read_file_truncates_large_file() {
        let dir = tempdir().unwrap();
        let p = dir.path().join("big.txt");
        let big = "x".repeat(2_000_000);
        tokio::fs::write(&p, &big).await.unwrap();
        let tool = ReadFileTool::new();
        let res = tool
            .execute(json!({
                "path": p.display().to_string(),
                "max_bytes": 1024
            }))
            .await
            .unwrap();
        assert!(!res.is_error);
        assert_eq!(
            res.content.get("truncated").and_then(|v| v.as_bool()),
            Some(true)
        );
        let content = res.content.get("content").and_then(|v| v.as_str()).unwrap();
        assert_eq!(content.len(), 1024);
    }
}
