use crate::error::{AppError, Result};
use crate::tools::tool::{Tool, ToolDescriptor, ToolResult};
use async_trait::async_trait;
use serde_json::{json, Value};
use std::process::Stdio;
use tokio::process::Command;

/// Runs a shell command via `bash -c`, captures stdout/stderr/exit
/// code, and applies a hard timeout. Default timeout is 10s. The
/// command runs in the user's `$HOME` by default, with no TTY and
/// no stdin. This tool is marked `requires_approval: true` because
/// arbitrary command execution is dangerous.
pub struct ShellTool;

impl Default for ShellTool {
    fn default() -> Self {
        Self::new()
    }
}

impl ShellTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl Tool for ShellTool {
    fn descriptor(&self) -> ToolDescriptor {
        ToolDescriptor::new(
            "shell",
            "Run shell command",
            "Execute a shell command and return stdout, stderr, and exit code. Commands run in a non-interactive shell with no TTY. Use this to find files, inspect system state, or run utilities. Avoid commands that require user input or take more than the configured timeout.",
            json!({
                "type": "object",
                "properties": {
                    "command": {
                        "type": "string",
                        "description": "The shell command to execute (e.g. 'ls -la /tmp' or 'find ~ -name \"*.gguf\"')."
                    },
                    "cwd": {
                        "type": "string",
                        "description": "Working directory for the command. Defaults to $HOME."
                    },
                    "timeout_ms": {
                        "type": "integer",
                        "description": "Maximum execution time in milliseconds. Default 10000 (10s)."
                    }
                },
                "required": ["command"]
            }),
            Some("system".into()),
            true,
        )
    }

    async fn execute(&self, args: Value) -> Result<ToolResult> {
        let command = args
            .get("command")
            .and_then(|v| v.as_str())
            .ok_or_else(|| AppError::Invalid("missing argument 'command'".into()))?;
        let cwd = args
            .get("cwd")
            .and_then(|v| v.as_str())
            .map(std::path::PathBuf::from)
            .or_else(dirs::home_dir);
        let timeout_ms = args
            .get("timeout_ms")
            .and_then(|v| v.as_u64())
            .unwrap_or(10_000);

        let mut cmd = Command::new("bash");
        cmd.arg("-c").arg(command);
        if let Some(dir) = cwd {
            cmd.current_dir(dir);
        }
        cmd.stdout(Stdio::piped());
        cmd.stderr(Stdio::piped());
        cmd.stdin(Stdio::null());

        let result = tokio::time::timeout(
            std::time::Duration::from_millis(timeout_ms),
            cmd.output(),
        )
        .await;

        match result {
            Err(_) => Ok(ToolResult::err(format!(
                "command timed out after {timeout_ms}ms"
            ))),
            Ok(Err(e)) => Ok(ToolResult::err(format!("spawn failed: {e}"))),
            Ok(out) => {
                let out = out.map_err(|e| AppError::Internal(e.to_string()))?;
                let stdout = String::from_utf8_lossy(&out.stdout).to_string();
                let stderr = String::from_utf8_lossy(&out.stderr).to_string();
                let truncated = stdout.len() > 50_000;
                let final_stdout = if truncated {
                    format!("{}\n\n[output truncated at 50KB]", &stdout[..50_000])
                } else {
                    stdout
                };
                Ok(ToolResult::ok(json!({
                    "exit_code": out.status.code().unwrap_or(-1),
                    "stdout": final_stdout,
                    "stderr": stderr,
                    "truncated": truncated,
                })))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn shell_success_returns_stdout_and_exit_code() {
        let tool = ShellTool::new();
        let res = tool
            .execute(json!({"command": "echo hello"}))
            .await
            .unwrap();
        assert!(!res.is_error, "expected ok, got error: {:?}", res.content);
        assert_eq!(
            res.content.get("exit_code").and_then(|v| v.as_i64()),
            Some(0)
        );
        let stdout = res
            .content
            .get("stdout")
            .and_then(|v| v.as_str())
            .unwrap();
        assert!(stdout.contains("hello"), "got: {stdout}");
    }

    #[tokio::test]
    async fn shell_propagates_non_zero_exit_code() {
        let tool = ShellTool::new();
        let res = tool.execute(json!({"command": "exit 42"})).await.unwrap();
        assert!(!res.is_error, "non-zero exit is a soft result, not an error");
        assert_eq!(
            res.content.get("exit_code").and_then(|v| v.as_i64()),
            Some(42)
        );
    }

    #[tokio::test]
    async fn shell_timeout_returns_error_result() {
        let tool = ShellTool::new();
        let res = tool
            .execute(json!({"command": "sleep 5", "timeout_ms": 100}))
            .await
            .unwrap();
        assert!(res.is_error);
        let msg = res.content.as_str().unwrap();
        assert!(msg.contains("timed out"), "got: {msg}");
    }

    #[tokio::test]
    async fn shell_respects_cwd() {
        let dir = tempfile::tempdir().unwrap();
        let pwd_dir = dir.path().canonicalize().unwrap();
        let tool = ShellTool::new();
        let res = tool
            .execute(json!({"command": "pwd", "cwd": pwd_dir.display().to_string()}))
            .await
            .unwrap();
        assert!(!res.is_error);
        let stdout = res
            .content
            .get("stdout")
            .and_then(|v| v.as_str())
            .unwrap()
            .trim()
            .to_string();
        // `pwd -P` would canonicalise symlinks; on macOS /tmp is a
        // symlink to /private/tmp, so compare canonical form.
        let expected = pwd_dir.display().to_string();
        let got_canon = std::path::PathBuf::from(&stdout).canonicalize().ok();
        let exp_canon = std::path::PathBuf::from(&expected).canonicalize().ok();
        if let (Some(g), Some(e)) = (got_canon, exp_canon) {
            assert_eq!(g, e, "stdout={stdout} expected={expected}");
        } else {
            assert_eq!(stdout, expected, "stdout={stdout} expected={expected}");
        }
    }

    #[tokio::test]
    async fn shell_missing_command_arg_returns_error() {
        let tool = ShellTool::new();
        let res = tool.execute(json!({})).await;
        assert!(res.is_err(), "missing required arg should surface as Err");
    }
}
