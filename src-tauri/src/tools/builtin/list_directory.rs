use crate::error::{AppError, Result};
use crate::tools::tool::{Tool, ToolDescriptor, ToolResult};
use async_trait::async_trait;
use serde_json::{json, Value};
use std::path::PathBuf;

pub struct ListDirectoryTool;

impl Default for ListDirectoryTool {
    fn default() -> Self {
        Self::new()
    }
}

impl ListDirectoryTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl Tool for ListDirectoryTool {
    fn descriptor(&self) -> ToolDescriptor {
        ToolDescriptor::new(
            "list_directory",
            "List directory",
            "List the contents of a directory. Returns up to 1000 entries with name, type, and size.",
            json!({
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "Absolute path to the directory to list."
                    },
                    "include_hidden": {
                        "type": "boolean",
                        "description": "Whether to include hidden files (those starting with '.'). Default false."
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
        let include_hidden = args
            .get("include_hidden")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let path = PathBuf::from(path_str);
        if !path.exists() {
            return Ok(ToolResult::err(format!(
                "path not found: {}",
                path.display()
            )));
        }
        if !path.is_dir() {
            return Ok(ToolResult::err(format!(
                "not a directory: {}",
                path.display()
            )));
        }
        let mut entries = Vec::new();
        let mut dir = tokio::fs::read_dir(&path).await.map_err(AppError::from)?;
        while let Some(entry) = dir.next_entry().await.map_err(AppError::from)? {
            if entries.len() >= 1000 {
                break;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            if !include_hidden && name.starts_with('.') {
                continue;
            }
            let metadata = entry.metadata().await.ok();
            let entry_type = if metadata.as_ref().map(|m| m.is_dir()).unwrap_or(false) {
                "dir"
            } else if metadata.as_ref().map(|m| m.is_file()).unwrap_or(false) {
                "file"
            } else {
                "other"
            };
            let size = metadata.as_ref().map(|m| m.len()).unwrap_or(0);
            entries.push(json!({
                "name": name,
                "type": entry_type,
                "size": size
            }));
        }
        // Sort: dirs first, then alpha
        entries.sort_by(|a, b| {
            let ta = a.get("type").and_then(|v| v.as_str()).unwrap_or("");
            let tb = b.get("type").and_then(|v| v.as_str()).unwrap_or("");
            (ta, a.get("name").and_then(|v| v.as_str()).unwrap_or(""))
                .cmp(&(tb, b.get("name").and_then(|v| v.as_str()).unwrap_or("")))
        });
        Ok(ToolResult::ok(json!({
            "path": path.display().to_string(),
            "count": entries.len(),
            "truncated": entries.len() >= 1000,
            "entries": entries
        })))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[tokio::test]
    async fn list_directory_success() {
        let dir = tempdir().unwrap();
        tokio::fs::write(dir.path().join("a.txt"), "x")
            .await
            .unwrap();
        tokio::fs::create_dir(dir.path().join("sub")).await.unwrap();
        let tool = ListDirectoryTool::new();
        let res = tool
            .execute(json!({"path": dir.path().display().to_string()}))
            .await
            .unwrap();
        assert!(!res.is_error);
        let entries = res
            .content
            .get("entries")
            .and_then(|v| v.as_array())
            .unwrap();
        let names: Vec<&str> = entries
            .iter()
            .map(|e| e.get("name").and_then(|v| v.as_str()).unwrap())
            .collect();
        // dir "sub" should come before "a.txt"
        assert_eq!(names, vec!["sub", "a.txt"]);
    }

    #[tokio::test]
    async fn list_directory_not_a_dir() {
        let dir = tempdir().unwrap();
        let p = dir.path().join("f.txt");
        tokio::fs::write(&p, "x").await.unwrap();
        let tool = ListDirectoryTool::new();
        let res = tool
            .execute(json!({"path": p.display().to_string()}))
            .await
            .unwrap();
        assert!(res.is_error);
        assert!(res.content.as_str().unwrap().contains("not a directory"));
    }

    #[tokio::test]
    async fn list_directory_hides_hidden_by_default() {
        let dir = tempdir().unwrap();
        tokio::fs::write(dir.path().join("visible.txt"), "x")
            .await
            .unwrap();
        tokio::fs::write(dir.path().join(".hidden"), "x")
            .await
            .unwrap();
        let tool = ListDirectoryTool::new();
        let res = tool
            .execute(json!({"path": dir.path().display().to_string()}))
            .await
            .unwrap();
        assert!(!res.is_error);
        let entries = res
            .content
            .get("entries")
            .and_then(|v| v.as_array())
            .unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(
            entries[0].get("name").and_then(|v| v.as_str()),
            Some("visible.txt")
        );
    }
}
