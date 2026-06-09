use crate::error::{AppError, Result};
use crate::tools::tool::{Tool, ToolDescriptor, ToolResult};
use async_trait::async_trait;
use serde_json::{json, Value};
use std::path::PathBuf;

/// Recursively finds files whose name (case-insensitive substring
/// match) contains `name_pattern`. Skips hidden directories and
/// common heavy build dirs (`node_modules`, `.git`, `target`,
/// `dist`, `build`). Returns up to `max_results` matches.
pub struct FindFilesTool;

impl Default for FindFilesTool {
    fn default() -> Self {
        Self::new()
    }
}

impl FindFilesTool {
    pub fn new() -> Self {
        Self
    }
}

const SKIP_DIRS: &[&str] = &["node_modules", ".git", "target", "dist", "build"];

#[async_trait]
impl Tool for FindFilesTool {
    fn descriptor(&self) -> ToolDescriptor {
        ToolDescriptor::new(
            "find_files",
            "Find files",
            "Recursively find files matching a name pattern. Returns up to max_results matching file paths. Use this when you need to find files anywhere under a directory tree.",
            json!({
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "Absolute path of the root directory to search from."
                    },
                    "name_pattern": {
                        "type": "string",
                        "description": "Substring (case-insensitive) to match against file names. E.g. '.gguf', 'model', 'README'."
                    },
                    "max_depth": {
                        "type": "integer",
                        "description": "Maximum directory depth to recurse. Default 10."
                    },
                    "max_results": {
                        "type": "integer",
                        "description": "Maximum number of results to return. Default 100."
                    }
                },
                "required": ["path", "name_pattern"]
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
        let pattern = args
            .get("name_pattern")
            .and_then(|v| v.as_str())
            .ok_or_else(|| AppError::Invalid("missing argument 'name_pattern'".into()))?;
        let max_depth = args.get("max_depth").and_then(|v| v.as_u64()).unwrap_or(10) as usize;
        let max_results = args
            .get("max_results")
            .and_then(|v| v.as_u64())
            .unwrap_or(100) as usize;
        let root = PathBuf::from(path_str);
        if !root.is_dir() {
            return Ok(ToolResult::err(format!(
                "not a directory: {}",
                root.display()
            )));
        }
        let needle = pattern.to_lowercase();
        let mut results = Vec::new();
        let mut stack: Vec<(PathBuf, usize)> = vec![(root.clone(), 0)];
        while let Some((dir, depth)) = stack.pop() {
            if depth > max_depth || results.len() >= max_results {
                continue;
            }
            let mut entries = match tokio::fs::read_dir(&dir).await {
                Ok(e) => e,
                Err(_) => continue,
            };
            while let Some(entry) = entries.next_entry().await.map_err(AppError::from)? {
                if results.len() >= max_results {
                    break;
                }
                let name = entry.file_name().to_string_lossy().to_string();
                let path = entry.path();
                if name.starts_with('.') || SKIP_DIRS.contains(&name.as_str()) {
                    continue;
                }
                if name.to_lowercase().contains(&needle) {
                    results.push(json!({
                        "path": path.display().to_string(),
                        "name": name,
                    }));
                }
                if let Ok(meta) = entry.metadata().await {
                    if meta.is_dir() {
                        stack.push((path, depth + 1));
                    }
                }
            }
        }
        Ok(ToolResult::ok(json!({
            "root": root.display().to_string(),
            "pattern": pattern,
            "count": results.len(),
            "truncated": results.len() >= max_results,
            "results": results,
        })))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[tokio::test]
    async fn find_files_finds_matching_names() {
        let dir = tempdir().unwrap();
        tokio::fs::write(dir.path().join("alpha.txt"), "x")
            .await
            .unwrap();
        tokio::fs::write(dir.path().join("beta.txt"), "x")
            .await
            .unwrap();
        tokio::fs::create_dir(dir.path().join("sub")).await.unwrap();
        tokio::fs::write(dir.path().join("sub/alpha-2.txt"), "x")
            .await
            .unwrap();
        let tool = FindFilesTool::new();
        let res = tool
            .execute(json!({
                "path": dir.path().display().to_string(),
                "name_pattern": "alpha"
            }))
            .await
            .unwrap();
        assert!(!res.is_error);
        let results = res
            .content
            .get("results")
            .and_then(|v| v.as_array())
            .unwrap();
        assert_eq!(results.len(), 2);
    }

    #[tokio::test]
    async fn find_files_skips_node_modules_and_git() {
        let dir = tempdir().unwrap();
        tokio::fs::create_dir(dir.path().join("node_modules"))
            .await
            .unwrap();
        tokio::fs::write(dir.path().join("node_modules/big.txt"), "x")
            .await
            .unwrap();
        tokio::fs::create_dir(dir.path().join(".git"))
            .await
            .unwrap();
        tokio::fs::write(dir.path().join(".git/config"), "x")
            .await
            .unwrap();
        tokio::fs::write(dir.path().join("visible.txt"), "x")
            .await
            .unwrap();
        let tool = FindFilesTool::new();
        let res = tool
            .execute(json!({
                "path": dir.path().display().to_string(),
                "name_pattern": "txt"
            }))
            .await
            .unwrap();
        let results = res
            .content
            .get("results")
            .and_then(|v| v.as_array())
            .unwrap();
        let names: Vec<&str> = results
            .iter()
            .map(|r| r.get("name").and_then(|v| v.as_str()).unwrap())
            .collect();
        assert_eq!(names, vec!["visible.txt"]);
    }

    #[tokio::test]
    async fn find_files_respects_max_results() {
        let dir = tempdir().unwrap();
        for i in 0..5 {
            tokio::fs::write(dir.path().join(format!("match{i}.txt")), "x")
                .await
                .unwrap();
        }
        let tool = FindFilesTool::new();
        let res = tool
            .execute(json!({
                "path": dir.path().display().to_string(),
                "name_pattern": "match",
                "max_results": 2
            }))
            .await
            .unwrap();
        assert!(!res.is_error);
        let results = res
            .content
            .get("results")
            .and_then(|v| v.as_array())
            .unwrap();
        assert_eq!(results.len(), 2);
        assert_eq!(
            res.content.get("truncated").and_then(|v| v.as_bool()),
            Some(true)
        );
    }

    #[tokio::test]
    async fn find_files_non_directory_root_errors() {
        let dir = tempdir().unwrap();
        let p = dir.path().join("file.txt");
        tokio::fs::write(&p, "x").await.unwrap();
        let tool = FindFilesTool::new();
        let res = tool
            .execute(json!({"path": p.display().to_string(), "name_pattern": "x"}))
            .await
            .unwrap();
        assert!(res.is_error);
        assert!(res.content.as_str().unwrap().contains("not a directory"));
    }
}
