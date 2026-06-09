use crate::error::{AppError, Result};
use crate::tools::tool::{Tool, ToolDescriptor, ToolResult};
use async_trait::async_trait;
use regex::Regex;
use serde_json::{json, Value};
use std::path::PathBuf;

pub struct SearchFilesTool;

impl Default for SearchFilesTool {
    fn default() -> Self {
        Self::new()
    }
}

impl SearchFilesTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl Tool for SearchFilesTool {
    fn descriptor(&self) -> ToolDescriptor {
        ToolDescriptor::new(
            "search_files",
            "Search files",
            "Search for files by name (glob) or search inside text files for a regex pattern. Returns matching file paths, with line numbers and matched lines for content searches.",
            json!({
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "Absolute path of the directory to search in."
                    },
                    "pattern": {
                        "type": "string",
                        "description": "If 'mode' is 'name', this is a substring (case-insensitive). If 'mode' is 'content', this is a regex pattern."
                    },
                    "mode": {
                        "type": "string",
                        "description": "'name' to match against file names, or 'content' to search file contents. Default 'name'."
                    },
                    "max_results": {
                        "type": "integer",
                        "description": "Maximum number of results to return. Default 50."
                    }
                },
                "required": ["path", "pattern"]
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
            .get("pattern")
            .and_then(|v| v.as_str())
            .ok_or_else(|| AppError::Invalid("missing argument 'pattern'".into()))?;
        let mode = args.get("mode").and_then(|v| v.as_str()).unwrap_or("name");
        let max_results = args
            .get("max_results")
            .and_then(|v| v.as_u64())
            .unwrap_or(50) as usize;
        let path = PathBuf::from(path_str);
        if !path.is_dir() {
            return Ok(ToolResult::err(format!(
                "not a directory: {}",
                path.display()
            )));
        }
        let mut results = Vec::new();
        let pat_lower = pattern.to_lowercase();
        let regex = if mode == "content" {
            match Regex::new(pattern) {
                Ok(re) => Some(re),
                Err(e) => {
                    return Ok(ToolResult::err(format!("invalid regex: {e}")));
                }
            }
        } else {
            None
        };
        let mut stack = vec![path.clone()];
        while let Some(dir) = stack.pop() {
            if results.len() >= max_results {
                break;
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
                let entry_path = entry.path();
                let metadata = entry.metadata().await.ok();
                let is_dir = metadata.as_ref().map(|m| m.is_dir()).unwrap_or(false);
                if is_dir {
                    // Skip hidden and common heavy dirs
                    if !name.starts_with('.')
                        && !["node_modules", ".git", "target", "dist", "build"]
                            .contains(&name.as_str())
                    {
                        stack.push(entry_path);
                    }
                    continue;
                }
                match mode {
                    "name" => {
                        if name.to_lowercase().contains(&pat_lower) {
                            results.push(json!({
                                "path": entry_path.display().to_string(),
                                "name": name
                            }));
                        }
                    }
                    "content" => {
                        if let Some(re) = &regex {
                            if let Ok(content) = tokio::fs::read_to_string(&entry_path).await {
                                let mut matches = Vec::new();
                                for (line_no, line) in content.lines().enumerate() {
                                    if re.is_match(line) {
                                        matches.push(json!({
                                            "line": line_no + 1,
                                            "text": line.chars().take(500).collect::<String>()
                                        }));
                                        if matches.len() >= 5 {
                                            break;
                                        }
                                    }
                                }
                                if !matches.is_empty() {
                                    results.push(json!({
                                        "path": entry_path.display().to_string(),
                                        "name": name,
                                        "matches": matches
                                    }));
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        Ok(ToolResult::ok(json!({
            "path": path.display().to_string(),
            "mode": mode,
            "count": results.len(),
            "truncated": results.len() >= max_results,
            "results": results
        })))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[tokio::test]
    async fn search_files_name_match() {
        let dir = tempdir().unwrap();
        tokio::fs::write(dir.path().join("apple.txt"), "x")
            .await
            .unwrap();
        tokio::fs::write(dir.path().join("banana.txt"), "x")
            .await
            .unwrap();
        let tool = SearchFilesTool::new();
        let res = tool
            .execute(json!({
                "path": dir.path().display().to_string(),
                "pattern": "apple"
            }))
            .await
            .unwrap();
        assert!(!res.is_error);
        let results = res
            .content
            .get("results")
            .and_then(|v| v.as_array())
            .unwrap();
        assert_eq!(results.len(), 1);
        assert!(results[0]
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap()
            .contains("apple"));
    }

    #[tokio::test]
    async fn search_files_content_match() {
        let dir = tempdir().unwrap();
        tokio::fs::write(
            dir.path().join("a.txt"),
            "hello world\nfoo bar\nhello again",
        )
        .await
        .unwrap();
        let tool = SearchFilesTool::new();
        let res = tool
            .execute(json!({
                "path": dir.path().display().to_string(),
                "pattern": "^hello",
                "mode": "content"
            }))
            .await
            .unwrap();
        assert!(!res.is_error);
        let results = res
            .content
            .get("results")
            .and_then(|v| v.as_array())
            .unwrap();
        assert_eq!(results.len(), 1);
        let matches = results[0]
            .get("matches")
            .and_then(|v| v.as_array())
            .unwrap();
        assert_eq!(matches.len(), 2);
        assert_eq!(matches[0].get("line").and_then(|v| v.as_u64()), Some(1));
    }

    #[tokio::test]
    async fn search_files_invalid_regex_returns_error() {
        let dir = tempdir().unwrap();
        let tool = SearchFilesTool::new();
        let res = tool
            .execute(json!({
                "path": dir.path().display().to_string(),
                "pattern": "[unclosed",
                "mode": "content"
            }))
            .await
            .unwrap();
        assert!(res.is_error);
        assert!(res.content.as_str().unwrap().contains("invalid regex"));
    }
}
