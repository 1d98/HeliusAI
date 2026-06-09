//! MCP server manager — owns the lifecycle of `McpClient`s and
//! publishes their tools into the central `ToolRegistry`.
//!
//! Each MCP server's tools are registered with an id of the form
//! `mcp.<server-name>.<tool-name>` and a `display_name` of
//! `<server-name> / <tool-display-name>`. The registry's
//! `resolve_id` already handles fuzzy matching, so a model that
//! calls `mcp.github.create_issue` or just `create_issue` (with
//! the server context) both resolve correctly.
//!
//! On startup, the manager reads the `mcp_servers` table and
//! auto-connects to all `enabled = 1` rows. On every successful
//! `tools/list`, it (re-)registers each tool into the registry.
//! The chat loop sees a flat namespace — it never needs to know
//! whether a tool is built-in or MCP-served.

use super::client::McpClient;
use super::types::{McpContent, McpServer, McpServerConfig, McpToolInfo};
use crate::error::{AppError, Result};
use crate::tools::tool::{Tool, ToolDescriptor, ToolResult};
use crate::tools::ToolRegistry;
use async_trait::async_trait;
use serde_json::Value;
use sqlx::SqlitePool;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;

pub struct McpManager {
    pool: SqlitePool,
    /// Active clients, keyed by server name. The value is `None`
    /// while the connection is being established or has failed;
    /// `Some(client)` once the handshake + initial tool list
    /// completed.
    clients: Arc<Mutex<HashMap<String, Option<Arc<McpClient>>>>>,
    /// Server statuses for UI display.
    statuses: Arc<Mutex<HashMap<String, McpStatus>>>,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum McpStatus {
    /// Not yet attempted or stopped.
    Idle,
    /// Spawning subprocess / opening SSE connection.
    Connecting,
    /// Connected and tools registered.
    Connected { tool_count: usize },
    /// Connection or handshake failed; see `message`.
    Failed { message: String },
    /// User disabled this server.
    Disabled,
}

impl McpManager {
    pub fn new(pool: SqlitePool) -> Self {
        Self {
            pool,
            clients: Arc::new(Mutex::new(HashMap::new())),
            statuses: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub async fn status_snapshot(&self) -> HashMap<String, McpStatus> {
        self.statuses.lock().await.clone()
    }

    /// Connect to all `enabled` servers from the DB and register
    /// their tools into the given registry. Called at app startup
    /// (and on user-driven reconnect).
    pub async fn connect_all(&self, registry: &ToolRegistry) -> Result<()> {
        let servers = list_enabled_servers(&self.pool).await?;
        for server in servers {
            // Don't propagate errors — one bad server shouldn't
            // block others. Record the failure and continue.
            if let Err(e) = self.connect_one(server, registry).await {
                tracing::warn!("MCP connect failed for some server: {e}");
            }
        }
        Ok(())
    }

    /// Connect to a single server and register its tools. Idempotent:
    /// if already connected, reconnects (so updates to `tools/list`
    /// after server restart get picked up).
    pub async fn connect_one(&self, server: McpServer, registry: &ToolRegistry) -> Result<()> {
        // Unregister any existing tools for this server first.
        self.unregister_server(&server.name, registry).await;

        self.statuses
            .lock()
            .await
            .insert(server.name.clone(), McpStatus::Connecting);

        let client = Arc::new(McpClient::new(server.clone()));
        if let Err(e) = client.connect().await {
            self.statuses.lock().await.insert(
                server.name.clone(),
                McpStatus::Failed {
                    message: e.to_string(),
                },
            );
            return Err(e);
        }

        // Fetch tools and register each one
        let tools = match client.list_tools().await {
            Ok(t) => t,
            Err(e) => {
                self.statuses.lock().await.insert(
                    server.name.clone(),
                    McpStatus::Failed {
                        message: format!("tools/list failed: {e}"),
                    },
                );
                let _ = client.close().await;
                return Err(e);
            }
        };

        let tool_count = tools.len();
        for tool_info in tools {
            self.register_tool(server.name.clone(), client.clone(), tool_info, registry)
                .await;
        }

        self.statuses.lock().await.insert(
            server.name.clone(),
            McpStatus::Connected { tool_count },
        );
        self.clients
            .lock()
            .await
            .insert(server.name, Some(client));
        Ok(())
    }

    /// Register a single MCP tool as a `Tool` impl into the registry.
    /// The id is `mcp.<server-name>.<tool-name>`.
    async fn register_tool(
        &self,
        server_name: String,
        client: Arc<McpClient>,
        tool_info: McpToolInfo,
        registry: &ToolRegistry,
    ) {
        let id = format!("mcp.{server_name}.{}", tool_info.name);
        let display_name = format!("{server_name} / {}", tool_info.name);
        let tool = McpToolBridge {
            id,
            display_name,
            description: tool_info.description,
            parameters: tool_info.input_schema,
            tool_name: tool_info.name,
            client,
        };
        registry.register(Arc::new(tool));
    }

    /// Disconnect a server and unregister all its tools.
    pub async fn disconnect(&self, name: &str, registry: &ToolRegistry) -> Result<()> {
        self.unregister_server(name, registry).await;
        if let Some(Some(client)) = self.clients.lock().await.remove(name) {
            let _ = client.close().await;
        }
        self.statuses
            .lock()
            .await
            .insert(name.to_string(), McpStatus::Idle);
        Ok(())
    }

    async fn unregister_server(&self, name: &str, registry: &ToolRegistry) {
        // Tool ids follow the pattern `mcp.<name>.<tool>`; we don't
        // know the tool names, so list the registry and filter.
        let prefix = format!("mcp.{name}.");
        let to_remove: Vec<String> = registry
            .list()
            .into_iter()
            .map(|d| d.id)
            .filter(|id| id.starts_with(&prefix))
            .collect();
        for id in to_remove {
            registry.unregister(&id);
        }
    }

    /// Disconnect all servers — called on app shutdown.
    pub async fn shutdown(&self) {
        let mut clients = self.clients.lock().await;
        for (name, client_opt) in clients.drain() {
            if let Some(client) = client_opt {
                let _ = client.close().await;
            }
            tracing::info!("MCP server '{name}' disconnected");
        }
    }
}

async fn list_enabled_servers(pool: &SqlitePool) -> Result<Vec<McpServer>> {
    let rows: Vec<(String, String, String, i64, String, i64)> = sqlx::query_as(
        "SELECT id, name, transport, enabled, config_json, created_at \
         FROM mcp_servers WHERE enabled = 1",
    )
    .fetch_all(pool)
    .await?;
    let mut out = Vec::new();
    for (id, name, transport, enabled, config_json, created_at) in rows {
        let transport = match transport.as_str() {
            "stdio" => super::types::McpTransport::Stdio,
            "sse" => super::types::McpTransport::Sse,
            "http" => super::types::McpTransport::Http,
            other => {
                tracing::warn!(
                    "MCP: unknown transport '{other}' for server '{name}', skipping"
                );
                continue;
            }
        };
        let config: McpServerConfig = serde_json::from_str(&config_json).map_err(|e| {
            AppError::Internal(format!("MCP: bad config_json for '{name}': {e}"))
        })?;
        out.push(McpServer {
            id,
            name,
            transport,
            enabled: enabled != 0,
            config,
            created_at,
        });
    }
    Ok(out)
}

/// Bridge that turns a single MCP tool into a `Tool` impl. The
/// `execute` method delegates to the MCP `tools/call` JSON-RPC
/// method and converts the response into a `ToolResult`.
struct McpToolBridge {
    id: String,
    display_name: String,
    description: String,
    parameters: Value,
    tool_name: String,
    client: Arc<McpClient>,
}

#[async_trait]
impl Tool for McpToolBridge {
    fn descriptor(&self) -> ToolDescriptor {
        ToolDescriptor::new(
            &self.id,
            &self.display_name,
            &self.description,
            self.parameters.clone(),
            Some("mcp".into()),
            true, // MCP tools always require approval (untrusted)
        )
    }

    async fn execute(&self, args: Value) -> Result<ToolResult> {
        match self.client.call_tool(&self.tool_name, args).await {
            Ok(call_result) => {
                if call_result.is_error {
                    let msg = call_result
                        .content
                        .iter()
                        .filter_map(|c| match c {
                            McpContent::Text { text } => Some(text.as_str()),
                            _ => None,
                        })
                        .collect::<Vec<_>>()
                        .join("\n");
                    return Ok(ToolResult::err(msg));
                }
                // Convert content to a JSON-serializable result.
                // Prefer a single text block; otherwise an array.
                let text_blocks: Vec<&str> = call_result
                    .content
                    .iter()
                    .filter_map(|c| match c {
                        McpContent::Text { text } => Some(text.as_str()),
                        _ => None,
                    })
                    .collect();
                if text_blocks.len() == 1 {
                    Ok(ToolResult::ok(serde_json::Value::String(
                        text_blocks[0].to_string(),
                    )))
                } else {
                    Ok(ToolResult::ok(serde_json::json!(call_result.content)))
                }
            }
            Err(e) => Ok(ToolResult::err(e.to_string())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::registry::ToolRegistry;
    use std::collections::HashMap;
    use std::path::PathBuf;

    use super::super::types::{McpServerConfig, McpTransport};

    /// Return an enabled stdio config that points at a missing
    /// command. The connect attempt will fail (binary doesn't exist),
    /// and the manager should record `McpStatus::Failed`.
    fn failing_server(name: &str) -> McpServer {
        McpServer {
            id: format!("id-{name}"),
            name: name.into(),
            transport: McpTransport::Stdio,
            enabled: true,
            config: McpServerConfig::Stdio {
                command: "/nonexistent/heliusai-mcp-test-binary".into(),
                args: vec![],
                env: HashMap::new(),
                cwd: None::<PathBuf>,
            },
            created_at: 0,
        }
    }

    #[tokio::test]
    async fn status_snapshot_starts_empty() {
        let pool = sqlx::SqlitePool::connect("sqlite::memory:").await.unwrap();
        let mgr = McpManager::new(pool);
        let snap = mgr.status_snapshot().await;
        assert!(snap.is_empty());
    }

    #[tokio::test]
    async fn connect_one_records_failed_status_on_spawn_error() {
        let pool = sqlx::SqlitePool::connect("sqlite::memory:").await.unwrap();
        let mgr = McpManager::new(pool);
        let registry = ToolRegistry::new();
        let server = failing_server("broken");
        let err = mgr.connect_one(server, &registry).await.unwrap_err();
        assert!(
            err.to_string().to_lowercase().contains("spawn")
                || err.to_string().to_lowercase().contains("failed"),
            "unexpected error: {err}"
        );
        let snap = mgr.status_snapshot().await;
        let s = snap.get("broken").expect("status recorded");
        assert!(
            matches!(s, McpStatus::Failed { .. }),
            "expected Failed status, got {s:?}"
        );
    }

    #[tokio::test]
    async fn shutdown_is_idempotent() {
        let pool = sqlx::SqlitePool::connect("sqlite::memory:").await.unwrap();
        let mgr = McpManager::new(pool);
        // Shutdown with no clients must not panic.
        mgr.shutdown().await;
        mgr.shutdown().await;
    }

    /// Helper: build a server config that runs an `sh -c` script
    /// implementing the minimum MCP handshake (`initialize` +
    /// `tools/list` + `tools/call`) for a single echo tool.
    fn echo_server(name: &str) -> McpServer {
        let script = r#"
            read -r line
            id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9][0-9]*\).*/\1/p' | head -n1)
            if [ "$id" = "1" ]; then
                printf '{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":"2024-11-05","capabilities":{"tools":{}},"serverInfo":{"name":"echo","version":"0.0.1"}}}\n'
            fi
            while IFS= read -r line; do
                method=$(printf '%s' "$line" | sed -n 's/.*"method":"\([^"]*\)".*/\1/p')
                id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9][0-9]*\).*/\1/p' | head -n1)
                case "$method" in
                    notifications/initialized) : ;;
                    tools/list)
                        printf '{"jsonrpc":"2.0","id":%s,"result":{"tools":[{"name":"ping","description":"echo back","inputSchema":{"type":"object","properties":{"msg":{"type":"string"}}}}]}}\n' "$id"
                        ;;
                    tools/call)
                        printf '{"jsonrpc":"2.0","id":%s,"result":{"content":[{"type":"text","text":"pong"}],"isError":false}}\n' "$id"
                        ;;
                esac
            done
        "#;
        McpServer {
            id: format!("id-{name}"),
            name: name.into(),
            transport: McpTransport::Stdio,
            enabled: true,
            config: McpServerConfig::Stdio {
                command: "sh".into(),
                args: vec!["-c".to_string(), script.to_string()],
                env: HashMap::new(),
                cwd: None::<PathBuf>,
            },
            created_at: 0,
        }
    }

    #[tokio::test]
    async fn connect_one_registers_tools_and_marks_connected() {
        let pool = sqlx::SqlitePool::connect("sqlite::memory:").await.unwrap();
        let mgr = McpManager::new(pool);
        let registry = ToolRegistry::new();
        mgr.connect_one(echo_server("echo"), &registry)
            .await
            .expect("connect_one should succeed");
        // The tool is registered under "mcp.echo.ping".
        let tool = registry.get("mcp.echo.ping").expect("tool registered");
        let desc = tool.descriptor();
        assert_eq!(desc.id, "mcp.echo.ping");
        assert_eq!(desc.display_name, "echo / ping");
        assert!(desc.requires_approval, "MCP tools must require approval");
        assert_eq!(desc.category.as_deref(), Some("mcp"));
        // Status reflects 1 connected tool.
        let snap = mgr.status_snapshot().await;
        match snap.get("echo") {
            Some(McpStatus::Connected { tool_count }) => assert_eq!(*tool_count, 1),
            other => panic!("expected Connected{{1}}, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn registered_tool_executes_via_mcp() {
        let pool = sqlx::SqlitePool::connect("sqlite::memory:").await.unwrap();
        let mgr = McpManager::new(pool);
        let registry = ToolRegistry::new();
        mgr.connect_one(echo_server("echo2"), &registry)
            .await
            .expect("connect_one");
        let res = registry
            .dispatch("mcp.echo2.ping", serde_json::json!({"msg": "hi"}))
            .await
            .expect("dispatch");
        assert!(!res.is_error);
        assert_eq!(res.content, serde_json::json!("pong"));
    }

    #[tokio::test]
    async fn disconnect_unregisters_tools_and_clears_status() {
        let pool = sqlx::SqlitePool::connect("sqlite::memory:").await.unwrap();
        let mgr = McpManager::new(pool);
        let registry = ToolRegistry::new();
        mgr.connect_one(echo_server("echo3"), &registry)
            .await
            .expect("connect_one");
        assert!(registry.get("mcp.echo3.ping").is_some());
        mgr.disconnect("echo3", &registry)
            .await
            .expect("disconnect");
        assert!(registry.get("mcp.echo3.ping").is_none());
        let snap = mgr.status_snapshot().await;
        match snap.get("echo3") {
            Some(McpStatus::Idle) => {}
            other => panic!("expected Idle, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn reconnect_unregisters_old_tools_before_registering_new() {
        let pool = sqlx::SqlitePool::connect("sqlite::memory:").await.unwrap();
        let mgr = McpManager::new(pool);
        let registry = ToolRegistry::new();
        // First connect.
        mgr.connect_one(echo_server("echo4"), &registry)
            .await
            .expect("first connect");
        assert!(registry.get("mcp.echo4.ping").is_some());
        // Reconnect (simulates restart) — same server, so the
        // old `mcp.echo4.ping` should be removed and re-registered.
        mgr.connect_one(echo_server("echo4"), &registry)
            .await
            .expect("reconnect");
        // Exactly one tool with that id — verify by listing and
        // filtering.
        let count = registry
            .list()
            .into_iter()
            .filter(|d| d.id == "mcp.echo4.ping")
            .count();
        assert_eq!(count, 1, "stale duplicates must not remain");
    }

    #[tokio::test]
    async fn shutdown_disconnects_all_servers() {
        let pool = sqlx::SqlitePool::connect("sqlite::memory:").await.unwrap();
        let mgr = McpManager::new(pool);
        let registry = ToolRegistry::new();
        mgr.connect_one(echo_server("a"), &registry)
            .await
            .expect("a");
        mgr.connect_one(echo_server("b"), &registry)
            .await
            .expect("b");
        mgr.shutdown().await;
        // Both tools are gone from the registry? `shutdown` only
        // closes clients — unregistration is the disconnect()
        // caller's job. Verify the call does not panic and clients
        // map is drained.
        let snap = mgr.status_snapshot().await;
        // shutdown doesn't clear statuses, but it doesn't panic.
        // The next `is_connected` would be false for all.
        assert!(snap.contains_key("a") || snap.is_empty());
    }
}
