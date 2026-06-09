use super::client::Transport;
use super::types::{JsonRpcError, JsonRpcResponse};
use crate::error::{AppError, Result};
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, Command};
use tokio::sync::{oneshot, Mutex};

/// Maximum stderr lines kept in the rolling buffer. MCP servers
/// rarely write to stderr, but if they do (startup banner, crash
/// trace) we want a few lines around the failure for diagnostics.
const STDERR_BUFFER_CAP: usize = 100;

/// Default per-call timeout for `recv_for`. Most MCP `tools/call`
/// responses arrive in well under a second; long-running tools can
/// be supported later via a per-call timeout parameter.
const DEFAULT_RECV_TIMEOUT_SECS: u64 = 30;

/// MCP stdio transport. Spawns the server as a subprocess and
/// exchanges JSON-RPC messages over its stdin/stdout. Stderr is
/// drained into a bounded rolling buffer (best-effort logging —
/// MCP servers rarely write to stderr, but if they do we want to
/// surface it on errors).
pub struct StdioTransport {
    /// Child process — kept alive while the transport is alive.
    /// `kill_on_drop(true)` ensures the subprocess is reaped even
    /// if we forget to call `close()` explicitly.
    child: Arc<Mutex<Option<Child>>>,
    /// stdin writer — half of the pipe. We hold one here; dropping
    /// it closes the write end (subprocess sees EOF on stdin).
    stdin: Arc<Mutex<Option<ChildStdin>>>,
    /// Pending response senders, keyed by JSON-RPC id.
    pending: Arc<Mutex<HashMap<u64, oneshot::Sender<JsonRpcResponse>>>>,
    /// Stderr buffer (read by the stderr drainer).
    stderr_buffer: Arc<Mutex<Vec<String>>>,
    /// Handle to the background stdout reader task. We hold it
    /// (not abort it) so the task is dropped only when this struct
    /// is dropped — which closes the read side of stdout and lets
    /// the subprocess exit cleanly.
    _reader_handle: tokio::task::JoinHandle<()>,
}

impl StdioTransport {
    pub async fn spawn(
        command: &str,
        args: &[String],
        env: std::collections::HashMap<String, String>,
        cwd: Option<PathBuf>,
    ) -> Result<Self> {
        let mut cmd = Command::new(command);
        cmd.args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        for (k, v) in &env {
            cmd.env(k, v);
        }
        if let Some(dir) = cwd {
            cmd.current_dir(dir);
        }
        let mut child = cmd.spawn().map_err(|e| {
            AppError::Internal(format!(
                "failed to spawn MCP server `{command}`: {e}"
            ))
        })?;
        let stdin = child.stdin.take().ok_or_else(|| {
            AppError::Internal("MCP subprocess stdin not piped".into())
        })?;
        let stdout = child.stdout.take().ok_or_else(|| {
            AppError::Internal("MCP subprocess stdout not piped".into())
        })?;
        let stderr = child.stderr.take().ok_or_else(|| {
            AppError::Internal("MCP subprocess stderr not piped".into())
        })?;

        let pending: Arc<Mutex<HashMap<u64, oneshot::Sender<JsonRpcResponse>>>> =
            Arc::new(Mutex::new(HashMap::new()));
        let stderr_buffer: Arc<Mutex<Vec<String>>> =
            Arc::new(Mutex::new(Vec::new()));

        // Spawn the stdout reader: reads line-delimited JSON, parses
        // each as JsonRpcResponse, and routes to the pending
        // oneshot by id.
        let pending_for_reader = pending.clone();
        let stderr_buffer_for_reader = stderr_buffer.clone();
        let reader_handle = tokio::spawn(async move {
            let mut reader = BufReader::new(stdout);
            let mut line = String::new();
            loop {
                line.clear();
                match reader.read_line(&mut line).await {
                    Ok(0) => break, // EOF
                    Ok(_) => {
                        let trimmed = line.trim();
                        if trimmed.is_empty() {
                            continue;
                        }
                        // Some servers send notifications interleaved
                        // with responses. Notifications have no `id`
                        // and no `result` — we ignore them for now
                        // (could route to a notif channel later).
                        match serde_json::from_str::<JsonRpcResponse>(trimmed) {
                            Ok(resp) => {
                                let mut map = pending_for_reader.lock().await;
                                if let Some(tx) = map.remove(&resp.id) {
                                    let _ = tx.send(resp);
                                }
                                // If id == 0 (notification) — silently drop.
                            }
                            Err(e) => {
                                tracing::warn!(
                                    "MCP subprocess sent non-JSON-RPC line: {e}: {trimmed}"
                                );
                            }
                        }
                    }
                    Err(e) => {
                        tracing::warn!("MCP stdout read error: {e}");
                        break;
                    }
                }
            }
            // Close any still-pending senders with an error so their
            // recv_for() doesn't hang forever.
            let mut map = pending_for_reader.lock().await;
            for (_, tx) in map.drain() {
                let _ = tx.send(JsonRpcResponse {
                    jsonrpc: "2.0".into(),
                    id: 0,
                    result: None,
                    error: Some(JsonRpcError {
                        code: -32000,
                        message: "MCP subprocess closed stdout".into(),
                        data: None,
                    }),
                });
            }
            drop(map);
            // Annotate stderr so the next caller sees a clear signal.
            let mut buf = stderr_buffer_for_reader.lock().await;
            if buf.len() >= STDERR_BUFFER_CAP {
                buf.remove(0);
            }
            buf.push("<stdout EOF>".into());
        });

        // Spawn the stderr drainer: reads line by line into the
        // shared buffer. Keeps memory bounded.
        let stderr_buf_for_drainer = stderr_buffer.clone();
        tokio::spawn(async move {
            let mut reader = BufReader::new(stderr);
            let mut line = String::new();
            loop {
                line.clear();
                match reader.read_line(&mut line).await {
                    Ok(0) => break,
                    Ok(_) => {
                        let trimmed = line.trim().to_string();
                        if !trimmed.is_empty() {
                            let mut buf = stderr_buf_for_drainer.lock().await;
                            if buf.len() >= STDERR_BUFFER_CAP {
                                buf.remove(0);
                            }
                            buf.push(trimmed);
                        }
                    }
                    Err(_) => break,
                }
            }
        });

        Ok(Self {
            child: Arc::new(Mutex::new(Some(child))),
            stdin: Arc::new(Mutex::new(Some(stdin))),
            pending,
            stderr_buffer,
            _reader_handle: reader_handle,
        })
    }

    /// Return a snapshot of stderr output (for diagnostics / error
    /// messages). Lines are appended in arrival order, oldest first.
    pub async fn stderr_snapshot(&self) -> Vec<String> {
        self.stderr_buffer.lock().await.clone()
    }

    /// Build a short diagnostic string from the most recent stderr
    /// lines (newest last).
    async fn recent_stderr(&self, lines: usize) -> String {
        let snap = self.stderr_snapshot().await;
        snap.iter()
            .rev()
            .take(lines)
            .cloned()
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join("\n")
    }
}

#[async_trait::async_trait]
impl Transport for StdioTransport {
    async fn send(&self, msg: &str) -> Result<()> {
        let mut stdin_guard = self.stdin.lock().await;
        let stdin = stdin_guard.as_mut().ok_or_else(|| {
            AppError::Internal("MCP stdin already closed".into())
        })?;
        stdin
            .write_all(msg.as_bytes())
            .await
            .map_err(|e| AppError::Internal(format!("MCP stdin write: {e}")))?;
        stdin
            .write_all(b"\n")
            .await
            .map_err(|e| AppError::Internal(format!("MCP stdin write newline: {e}")))?;
        stdin
            .flush()
            .await
            .map_err(|e| AppError::Internal(format!("MCP stdin flush: {e}")))?;
        Ok(())
    }

    async fn recv_for(&self, id: u64) -> Result<JsonRpcResponse> {
        // Notifications (id=0) are fire-and-forget — we never wait for them.
        if id == 0 {
            return Err(AppError::Internal(
                "recv_for(0) called — notifications don't get a response".into(),
            ));
        }
        let (tx, rx) = oneshot::channel();
        {
            let mut map = self.pending.lock().await;
            map.insert(id, tx);
        }
        // Race the response against a 30-second timeout. Most MCP
        // tools finish in <1s; long-running ones can override via
        // per-call timeout in the call site.
        let resp = match tokio::time::timeout(
            std::time::Duration::from_secs(DEFAULT_RECV_TIMEOUT_SECS),
            rx,
        )
        .await
        {
            Ok(Ok(r)) => r,
            Ok(Err(_closed)) => {
                return Err(AppError::Internal("MCP oneshot channel closed".into()));
            }
            Err(_timeout) => {
                // Best-effort: capture stderr for diagnostics. We
                // must not hold the pending lock here (the
                // reader might want it) — the timeout already
                // removed nothing; we just leave the entry and the
                // reader's drain on EOF will resolve it. To avoid
                // a slow leak we drop the entry now.
                {
                    let mut map = self.pending.lock().await;
                    map.remove(&id);
                }
                let snippet = self.recent_stderr(5).await;
                return Err(AppError::Internal(format!(
                    "MCP response timeout after {DEFAULT_RECV_TIMEOUT_SECS}s (id={id}). Last stderr:\n{snippet}"
                )));
            }
        };
        Ok(resp)
    }

    async fn close(&self) -> Result<()> {
        // Drop stdin (closes write end) so subprocess sees EOF.
        let mut stdin_guard = self.stdin.lock().await;
        *stdin_guard = None;
        drop(stdin_guard);
        // Wait up to 5s for graceful exit, then kill.
        let mut child_guard = self.child.lock().await;
        if let Some(mut child) = child_guard.take() {
            let _ = tokio::time::timeout(
                std::time::Duration::from_secs(5),
                child.wait(),
            )
            .await;
            // Force-kill if still alive.
            let _ = child.start_kill();
            let _ = child.wait().await;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    /// Build a transport running a tiny shell that echoes each line
    /// back as a JSON-RPC response with the same `id` it parsed out
    /// of the request. Useful for round-trip tests.
    async fn spawn_echo() -> Result<StdioTransport> {
        // The MCP initialize handshake in the spec sends
        // `notifications/initialized` after the server replies; that
        // notification has id=0 and we don't want a response. The
        // shell helper just parses id and echoes back; if id is
        // missing/zero it stays silent, which matches our
        // notification semantics.
        let script = r#"
            while IFS= read -r line; do
                id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9][0-9]*\).*/\1/p' | head -n1)
                if [ -n "$id" ] && [ "$id" != "0" ]; then
                    printf '{"jsonrpc":"2.0","id":%s,"result":{"echoed":true}}\n' "$id"
                fi
            done
        "#;
        StdioTransport::spawn(
            "sh",
            &["-c".to_string(), script.to_string()],
            HashMap::new(),
            None,
        )
        .await
    }

    #[tokio::test]
    async fn stdio_transport_round_trip_request_response() {
        let transport = spawn_echo().await.expect("spawn echo");
        let req = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 42,
            "method": "ping",
            "params": {}
        })
        .to_string();
        transport.send(&req).await.expect("send");
        let resp = transport
            .recv_for(42)
            .await
            .expect("recv_for should not timeout");
        assert_eq!(resp.id, 42);
        assert!(resp.error.is_none());
        assert_eq!(resp.result.unwrap()["echoed"], true);
        transport.close().await.expect("close");
    }

    #[tokio::test]
    async fn stdio_transport_routes_concurrent_ids() {
        let transport = spawn_echo().await.expect("spawn echo");
        // Pre-register both pending entries BEFORE the responses
        // arrive so the routing decision is by id (not arrival
        // order). This is the realistic case in the chat loop
        // where each `tools/call` registers a fresh pending id.
        let recv7 = transport.recv_for(7);
        let recv8 = transport.recv_for(8);
        // Now send both requests; the reader routes each to the
        // correct pending entry by id.
        let msg1 = serde_json::json!({"jsonrpc":"2.0","id":7,"method":"a","params":{}})
            .to_string();
        let msg2 = serde_json::json!({"jsonrpc":"2.0","id":8,"method":"b","params":{}})
            .to_string();
        transport.send(&msg1).await.expect("send 7");
        transport.send(&msg2).await.expect("send 8");
        let r7 = recv7.await.expect("recv 7");
        let r8 = recv8.await.expect("recv 8");
        assert_eq!(r7.id, 7);
        assert_eq!(r8.id, 8);
        assert!(r7.error.is_none());
        assert!(r8.error.is_none());
        transport.close().await.expect("close");
    }

    #[tokio::test]
    async fn stdio_transport_recv_for_zero_rejects() {
        let transport = spawn_echo().await.expect("spawn echo");
        let err = transport.recv_for(0).await.unwrap_err();
        assert!(
            err.to_string().contains("notifications"),
            "unexpected error: {err}"
        );
        transport.close().await.expect("close");
    }

    #[tokio::test]
    async fn stdio_transport_recv_for_missing_id_times_out() {
        // Echo never produces id=999, so we should hit the timeout.
        let transport = spawn_echo().await.expect("spawn echo");
        let start = Instant::now();
        // We override the default 30s wait by using a manual race
        // via tokio::time::timeout at the call site: the
        // implementation uses a 30s default, so we just check that
        // the call returns an Err and the stderr diagnostics are
        // included. To keep the test fast we just assert error
        // shape and let the 30s be the upper bound.
        let _ = tokio::time::timeout(
            Duration::from_secs(35),
            transport.recv_for(999),
        )
        .await
        .expect("transport.recv_for itself should finish within 35s")
        .unwrap_err();
        assert!(
            start.elapsed() < Duration::from_secs(35),
            "recv_for ran too long: {:?}",
            start.elapsed()
        );
        transport.close().await.expect("close");
    }

    #[tokio::test]
    async fn stdio_transport_spawn_missing_command_errors() {
        let res = StdioTransport::spawn(
            "/nonexistent/heliusai-mcp-binary-xyz",
            &[],
            HashMap::new(),
            None,
        )
        .await;
        assert!(res.is_err(), "spawning missing binary should fail");
    }

    #[tokio::test]
    async fn stdio_transport_close_kills_subprocess() {
        let transport = StdioTransport::spawn(
            "sleep",
            &["100".to_string()],
            HashMap::new(),
            None,
        )
        .await
        .expect("spawn sleep");
        let start = Instant::now();
        transport.close().await.expect("close");
        assert!(
            start.elapsed() < Duration::from_secs(6),
            "close took too long: {:?}",
            start.elapsed()
        );
    }

    #[tokio::test]
    async fn stdio_transport_drop_kills_subprocess() {
        // `kill_on_drop(true)` should make the child go away when
        // the transport is dropped. We verify by reaping the pid
        // ourselves.
        let pid = {
            let transport = StdioTransport::spawn(
                "sleep",
                &["100".to_string()],
                HashMap::new(),
                None,
            )
            .await
            .expect("spawn sleep");
            let guard = transport.child.lock().await;
            let child = guard.as_ref().expect("child present");
            child.id().expect("child has pid")
        };
        drop_guard_completes(pid).await;
    }

    /// After the transport is dropped, the child pid should no
    /// longer be alive. We poll with `kill -0` (signal 0) up to
    /// 5s.
    async fn drop_guard_completes(pid: u32) {
        let start = Instant::now();
        loop {
            // `kill -0` returns 0 if the pid exists, nonzero otherwise.
            // We use `sh -c "kill -0 $pid"` so the exit code is
            // captured in `$?` and we get a clear boolean via
            // success of the command.
            let alive = std::process::Command::new("sh")
                .arg("-c")
                .arg(format!("kill -0 {pid} 2>/dev/null"))
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if !alive {
                return;
            }
            if start.elapsed() > Duration::from_secs(5) {
                panic!("pid {pid} still alive 5s after transport drop");
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }
}
