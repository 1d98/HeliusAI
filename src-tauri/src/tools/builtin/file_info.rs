use crate::error::{AppError, Result};
use crate::tools::tool::{Tool, ToolDescriptor, ToolResult};
use async_trait::async_trait;
use serde_json::{json, Value};
use std::path::PathBuf;

/// Returns metadata about a path: whether it is a file, directory,
/// or symlink; its size, mtime, ctime, and (on Unix) permissions.
/// Does not read the file contents — use `read_file` for that.
pub struct FileInfoTool;

impl Default for FileInfoTool {
    fn default() -> Self {
        Self::new()
    }
}

impl FileInfoTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl Tool for FileInfoTool {
    fn descriptor(&self) -> ToolDescriptor {
        ToolDescriptor::new(
            "file_info",
            "File info",
            "Get detailed metadata about a file or directory: size, modified time, permissions, type. Does not read the file contents.",
            json!({
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "Absolute path to the file or directory."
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
        if !path.exists() {
            return Ok(ToolResult::err(format!(
                "path not found: {}",
                path.display()
            )));
        }
        let metadata = tokio::fs::metadata(&path).await.map_err(AppError::from)?;
        let file_type = if metadata.is_dir() {
            "directory"
        } else if metadata.is_file() {
            "file"
        } else if metadata.is_symlink() {
            "symlink"
        } else {
            "other"
        };
        let modified = metadata
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64);
        let created = metadata
            .created()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64);
        #[cfg(unix)]
        let perms = {
            use std::os::unix::fs::PermissionsExt;
            format!("{:o}", metadata.permissions().mode() & 0o777)
        };
        #[cfg(not(unix))]
        let perms = String::new();
        Ok(ToolResult::ok(json!({
            "path": path.display().to_string(),
            "type": file_type,
            "size_bytes": metadata.len(),
            "modified_unix": modified,
            "created_unix": created,
            "permissions_octal": perms,
            "readonly": metadata.permissions().readonly(),
        })))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[tokio::test]
    async fn file_info_existing_file_returns_metadata() {
        let dir = tempdir().unwrap();
        let p = dir.path().join("data.txt");
        tokio::fs::write(&p, "hello").await.unwrap();
        let tool = FileInfoTool::new();
        let res = tool
            .execute(json!({"path": p.display().to_string()}))
            .await
            .unwrap();
        assert!(!res.is_error, "expected ok, got: {:?}", res.content);
        assert_eq!(
            res.content.get("type").and_then(|v| v.as_str()),
            Some("file")
        );
        assert_eq!(
            res.content.get("size_bytes").and_then(|v| v.as_u64()),
            Some(5)
        );
        assert!(
            res.content
                .get("modified_unix")
                .and_then(|v| v.as_i64())
                .unwrap()
                > 0
        );
    }

    #[tokio::test]
    async fn file_info_directory_reports_type_directory() {
        let dir = tempdir().unwrap();
        let tool = FileInfoTool::new();
        let res = tool
            .execute(json!({"path": dir.path().display().to_string()}))
            .await
            .unwrap();
        assert!(!res.is_error);
        assert_eq!(
            res.content.get("type").and_then(|v| v.as_str()),
            Some("directory")
        );
    }

    #[tokio::test]
    async fn file_info_missing_path_returns_error_result() {
        let tool = FileInfoTool::new();
        let res = tool
            .execute(json!({"path": "/this/path/should/not/exist/xyz123"}))
            .await
            .unwrap();
        assert!(res.is_error);
        assert!(res.content.as_str().unwrap().contains("not found"));
    }
}
