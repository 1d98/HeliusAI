use super::sse::SseTransport;
use super::stdio::StdioTransport;
use super::types::{
    JsonRpcRequest, JsonRpcResponse, McpCallResult, McpServer, McpServerConfig, McpToolInfo,
};
use crate::error::{AppError, Result};
use std::sync::Arc;
use tokio::sync::Mutex;

const PROTOCOL_VERSION: &str = "2024-11-05";
const CLIENT_NAME: &str = "HeliusAI";
const CLIENT_VERSION: &str = "0.1";

/// Owns a transport (stdio today, sse/http in T2) and exposes the
/// three MCP calls HeliusAI cares about: `initialize`, `tools/list`,
/// `tools/call`. The transport is hidden behind a small enum so the
/// rest of the codebase can use the same API regardless of how the
/// server is connected.
pub struct McpClient {
    server: McpServer,
    state: Arc<Mutex<ClientState>>,
}

enum ClientState {
    Disconnected,
    Connected {
        transport: Box<dyn Transport + Send + Sync>,
        next_id: u64,
        server_info: Option<serde_json::Value>,
    },
}

#[async_trait::async_trait]
pub trait Transport: Send + Sync {
    /// Write one JSON-RPC message (newline-terminated) to the server.
    async fn send(&self, msg: &str) -> Result<()>;

    /// Read one JSON-RPC response. Blocks until the response with
    /// the matching `id` is available. The transport must filter
    /// by `id` and only return the matching response.
    async fn recv_for(&self, id: u64) -> Result<JsonRpcResponse>;

    /// Close the transport. Best-effort: drop the subprocess stdin
    /// so it sees EOF, wait briefly for graceful exit, then force
    /// kill if still running.
    async fn close(&self) -> Result<()>;
}

impl McpClient {
    pub fn new(server: McpServer) -> Self {
        Self {
            server,
            state: Arc::new(Mutex::new(ClientState::Disconnected)),
        }
    }

    pub fn server_name(&self) -> &str {
        &self.server.name
    }

    pub fn server(&self) -> &McpServer {
        &self.server
    }

    /// Open the transport and run the MCP `initialize` handshake.
    pub async fn connect(&self) -> Result<()> {
        let transport: Box<dyn Transport + Send + Sync> = match &self.server.config {
            McpServerConfig::Stdio {
                command,
                args,
                env,
                cwd,
            } => Box::new(
                StdioTransport::spawn(command, args, env.clone(), cwd.clone()).await?,
            ),
            McpServerConfig::Sse { url, headers } => {
                Box::new(SseTransport::connect(url, headers.clone()).await?)
            }
            McpServerConfig::Http { .. } => {
                return Err(AppError::Internal(
                    "MCP plain HTTP transport is deprecated; use SSE or stdio".into(),
                ));
            }
        };
        Self::handshake_after_connect(transport, self.state.clone()).await
    }

    /// Run the MCP `initialize` + `notifications/initialized`
    /// handshake over an already-opened transport, then write the
    /// connected state. Shared between stdio and SSE paths.
    async fn handshake_after_connect(
        transport: Box<dyn Transport + Send + Sync>,
        state: Arc<Mutex<ClientState>>,
    ) -> Result<()> {
        // Send initialize
        let init_req = JsonRpcRequest {
            jsonrpc: "2.0".into(),
            id: 1,
            method: "initialize".into(),
            params: Some(serde_json::json!({
                "protocolVersion": PROTOCOL_VERSION,
                "capabilities": {},
                "clientInfo": { "name": CLIENT_NAME, "version": CLIENT_VERSION }
            })),
        };
        transport
            .send(&serde_json::to_string(&init_req)?)
            .await?;
        let init_resp = transport.recv_for(1).await?;
        if let Some(err) = init_resp.error {
            return Err(AppError::Internal(format!(
                "MCP initialize failed: {} (code {})",
                err.message, err.code
            )));
        }

        // Send notifications/initialized (no response expected). The
        // transport treats id=0 as fire-and-forget; we wrap the
        // notification in a JsonRpcRequest for symmetry with the
        // spec's `method`/`params` shape.
        let notif = JsonRpcRequest {
            jsonrpc: "2.0".into(),
            id: 0, // notifications use id=0 by convention
            method: "notifications/initialized".into(),
            params: None,
        };
        transport
            .send(&serde_json::to_string(&notif)?)
            .await?;

        // Extract server info from result if present
        let server_info = init_resp.result.clone();

        *state.lock().await = ClientState::Connected {
            transport,
            next_id: 2,
            server_info,
        };
        Ok(())
    }

    pub async fn list_tools(&self) -> Result<Vec<McpToolInfo>> {
        let mut state = self.state.lock().await;
        let ClientState::Connected {
            transport,
            next_id,
            ..
        } = &mut *state
        else {
            return Err(AppError::Internal("MCP client not connected".into()));
        };
        let id = *next_id;
        *next_id += 1;

        let req = JsonRpcRequest {
            jsonrpc: "2.0".into(),
            id,
            method: "tools/list".into(),
            params: Some(serde_json::json!({})),
        };
        transport
            .send(&serde_json::to_string(&req)?)
            .await?;
        let resp = transport.recv_for(id).await?;
        if let Some(err) = resp.error {
            return Err(AppError::Internal(format!(
                "MCP tools/list failed: {} (code {})",
                err.message, err.code
            )));
        }
        let result = resp.result.ok_or_else(|| {
            AppError::Internal("MCP tools/list missing result".into())
        })?;
        let tools: Vec<McpToolInfo> = serde_json::from_value(
            result
                .get("tools")
                .cloned()
                .unwrap_or(serde_json::json!([])),
        )?;
        Ok(tools)
    }

    pub async fn call_tool(
        &self,
        name: &str,
        arguments: serde_json::Value,
    ) -> Result<McpCallResult> {
        let mut state = self.state.lock().await;
        let ClientState::Connected {
            transport,
            next_id,
            ..
        } = &mut *state
        else {
            return Err(AppError::Internal("MCP client not connected".into()));
        };
        let id = *next_id;
        *next_id += 1;

        let req = JsonRpcRequest {
            jsonrpc: "2.0".into(),
            id,
            method: "tools/call".into(),
            params: Some(serde_json::json!({
                "name": name,
                "arguments": arguments,
            })),
        };
        transport
            .send(&serde_json::to_string(&req)?)
            .await?;
        let resp = transport.recv_for(id).await?;
        if let Some(err) = resp.error {
            return Err(AppError::Internal(format!(
                "MCP tools/call '{name}' failed: {} (code {})",
                err.message, err.code
            )));
        }
        let result = resp.result.ok_or_else(|| {
            AppError::Internal("MCP tools/call missing result".into())
        })?;
        let call_result: McpCallResult = serde_json::from_value(result)?;
        Ok(call_result)
    }

    pub async fn close(&self) -> Result<()> {
        let mut state = self.state.lock().await;
        if let ClientState::Connected { transport, .. } = &mut *state {
            let _ = transport.close().await;
        }
        *state = ClientState::Disconnected;
        Ok(())
    }

    pub async fn is_connected(&self) -> bool {
        matches!(*self.state.lock().await, ClientState::Connected { .. })
    }

    pub async fn server_info(&self) -> Option<serde_json::Value> {
        match &*self.state.lock().await {
            ClientState::Connected { server_info, .. } => server_info.clone(),
            ClientState::Disconnected => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::types::McpTransport;
    use std::collections::HashMap;
    use std::path::PathBuf;

    fn echo_server(name: &str) -> McpServer {
        // Spawns `sh -c` that handles `initialize`, then echoes back
        // for tools/list (returns one tool) and tools/call.
        let script = r#"
            # Read the first line (initialize), reply with id=1, serverInfo.
            read -r line
            id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9][0-9]*\).*/\1/p' | head -n1)
            if [ "$id" = "1" ]; then
                printf '{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":"2024-11-05","capabilities":{"tools":{}},"serverInfo":{"name":"echo","version":"0.0.1"}}}\n'
            fi
            # Then loop: parse each request, reply appropriately.
            while IFS= read -r line; do
                method=$(printf '%s' "$line" | sed -n 's/.*"method":"\([^"]*\)".*/\1/p')
                id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9][0-9]*\).*/\1/p' | head -n1)
                case "$method" in
                    notifications/initialized)
                        : ;;
                    tools/list)
                        printf '{"jsonrpc":"2.0","id":%s,"result":{"tools":[{"name":"ping","description":"echo back","inputSchema":{"type":"object","properties":{"msg":{"type":"string"}}}}]}}\n' "$id"
                        ;;
                    tools/call)
                        printf '{"jsonrpc":"2.0","id":%s,"result":{"content":[{"type":"text","text":"pong"}],"isError":false}}\n' "$id"
                        ;;
                    *)
                        printf '{"jsonrpc":"2.0","id":%s,"error":{"code":-32601,"message":"Method not found"}}\n' "$id"
                        ;;
                esac
            done
        "#;
        McpServer {
            id: "test-1".into(),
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
    async fn mcp_client_connect_sends_initialize() {
        let server = echo_server("echo-test");
        let client = McpClient::new(server);
        client.connect().await.expect("connect");
        let info = client.server_info().await;
        let info = info.expect("server_info present after initialize");
        assert_eq!(info["serverInfo"]["name"], "echo");
        assert_eq!(info["protocolVersion"], "2024-11-05");
        client.close().await.expect("close");
    }

    #[tokio::test]
    async fn mcp_client_list_tools_returns_tools() {
        let server = echo_server("echo-tools");
        let client = McpClient::new(server);
        client.connect().await.expect("connect");
        let tools = client.list_tools().await.expect("list_tools");
        assert_eq!(tools.len(), 1);
        assert_eq!(tools[0].name, "ping");
        client.close().await.expect("close");
    }

    #[tokio::test]
    async fn mcp_client_call_tool_returns_text_content() {
        let server = echo_server("echo-call");
        let client = McpClient::new(server);
        client.connect().await.expect("connect");
        let res = client
            .call_tool("ping", serde_json::json!({"msg": "hi"}))
            .await
            .expect("call_tool");
        assert!(!res.is_error);
        assert_eq!(res.content.len(), 1);
        match &res.content[0] {
            super::super::types::McpContent::Text { text } => {
                assert_eq!(text, "pong")
            }
            _ => panic!("wrong content variant"),
        }
        client.close().await.expect("close");
    }

    #[tokio::test]
    async fn mcp_client_list_tools_without_connect_errors() {
        let server = echo_server("echo-noinit");
        let client = McpClient::new(server);
        let err = client.list_tools().await.unwrap_err();
        assert!(
            err.to_string().contains("not connected"),
            "unexpected error: {err}"
        );
    }

    #[tokio::test]
    async fn mcp_client_http_transport_is_rejected() {
        let server = McpServer {
            id: "test-http".into(),
            name: "http".into(),
            transport: McpTransport::Http,
            enabled: true,
            config: McpServerConfig::Http {
                url: "http://localhost:1".into(),
                headers: HashMap::new(),
            },
            created_at: 0,
        };
        let client = McpClient::new(server);
        let err = client.connect().await.unwrap_err();
        assert!(
            err.to_string().contains("deprecated"),
            "unexpected error: {err}"
        );
    }

    #[tokio::test]
    async fn mcp_client_sse_transport_handshakes_and_lists_tools() {
        use wiremock::matchers::{method, path};
        use wiremock::{Mock, MockServer, ResponseTemplate};

        // SSE body: endpoint announcement, initialize response
        // (id=1), then tools/list response (id=2). All on the
        // same long-lived stream.
        let sse_body = "event: endpoint\n\
                        data: /messages?sessionId=sse-handshake\n\
                        \n\
                        event: message\n\
                        data: {\"jsonrpc\":\"2.0\",\"id\":1,\"result\":\
                        {\"protocolVersion\":\"2024-11-05\",\
                        \"capabilities\":{\"tools\":{}},\
                        \"serverInfo\":{\"name\":\"sse-server\",\"version\":\"0.0.1\"}}}\n\
                        \n\
                        event: message\n\
                        data: {\"jsonrpc\":\"2.0\",\"id\":2,\"result\":\
                        {\"tools\":[{\"name\":\"hello\",\"description\":\"say hi\",\
                        \"inputSchema\":{\"type\":\"object\"}}]}}\n\
                        \n";
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/sse"))
            .respond_with(
                ResponseTemplate::new(200)
                    .insert_header("Content-Type", "text/event-stream")
                    .set_body_string(sse_body),
            )
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/messages"))
            .respond_with(ResponseTemplate::new(202))
            .expect(3)
            .mount(&server)
            .await;

        let mcp_server = McpServer {
            id: "test-sse".into(),
            name: "sse".into(),
            transport: McpTransport::Sse,
            enabled: true,
            config: McpServerConfig::Sse {
                url: server.uri(),
                headers: HashMap::new(),
            },
            created_at: 0,
        };
        let client = McpClient::new(mcp_server);
        client.connect().await.expect("connect over SSE");
        let info = client.server_info().await.expect("server_info");
        assert_eq!(info["serverInfo"]["name"], "sse-server");

        let tools = client.list_tools().await.expect("list_tools");
        assert_eq!(tools.len(), 1);
        assert_eq!(tools[0].name, "hello");
        client.close().await.expect("close");
    }

    #[tokio::test]
    async fn mcp_client_close_then_list_errors() {
        let server = echo_server("echo-close");
        let client = McpClient::new(server);
        client.connect().await.expect("connect");
        client.close().await.expect("close");
        let err = client.list_tools().await.unwrap_err();
        assert!(err.to_string().contains("not connected"));
    }
}
