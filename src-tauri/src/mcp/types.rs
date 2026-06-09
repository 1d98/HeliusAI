use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

/// One row from the `mcp_servers` table, plus a parsed `config_json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpServer {
    pub id: String,
    pub name: String,
    pub transport: McpTransport,
    pub enabled: bool,
    pub config: McpServerConfig,
    pub created_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum McpTransport {
    Stdio,
    Sse,
    Http,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum McpServerConfig {
    Stdio {
        /// Command to spawn (e.g. "npx"). The first element of `args`
        /// is the script to run (e.g. "-y" / "@modelcontextprotocol/server-filesystem").
        command: String,
        args: Vec<String>,
        /// Optional env vars to add to the subprocess. PATH etc are inherited.
        env: HashMap<String, String>,
        /// Working directory.
        cwd: Option<PathBuf>,
    },
    Sse {
        url: String,
        headers: HashMap<String, String>,
    },
    Http {
        url: String,
        headers: HashMap<String, String>,
    },
}

impl Default for McpServerConfig {
    fn default() -> Self {
        McpServerConfig::Stdio {
            command: String::new(),
            args: vec![],
            env: HashMap::new(),
            cwd: None,
        }
    }
}

/// Information about a single tool exposed by an MCP server.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpToolInfo {
    pub name: String,
    pub description: String,
    #[serde(rename = "inputSchema")]
    pub input_schema: serde_json::Value,
}

/// The result of an MCP `tools/call`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpCallResult {
    pub content: Vec<McpContent>,
    #[serde(default)]
    pub is_error: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum McpContent {
    Text {
        text: String,
    },
    Image {
        data: String,
        #[serde(rename = "mimeType")]
        mime_type: String,
    },
    Resource {
        uri: String,
        text: Option<String>,
    },
}

/// JSON-RPC 2.0 envelope.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JsonRpcRequest {
    pub jsonrpc: String,
    pub id: u64,
    pub method: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub params: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JsonRpcResponse {
    pub jsonrpc: String,
    pub id: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<JsonRpcError>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JsonRpcError {
    pub code: i32,
    pub message: String,
    #[serde(default)]
    pub data: Option<serde_json::Value>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn jsonrpc_request_serializes_correctly() {
        let req = JsonRpcRequest {
            jsonrpc: "2.0".into(),
            id: 1,
            method: "initialize".into(),
            params: Some(serde_json::json!({"protocolVersion": "2024-11-05"})),
        };
        let s = serde_json::to_string(&req).unwrap();
        let v: Value = serde_json::from_str(&s).unwrap();
        assert_eq!(v["jsonrpc"], "2.0");
        assert_eq!(v["id"], 1);
        assert_eq!(v["method"], "initialize");
        assert_eq!(v["params"]["protocolVersion"], "2024-11-05");
    }

    #[test]
    fn jsonrpc_request_omits_none_params() {
        let req = JsonRpcRequest {
            jsonrpc: "2.0".into(),
            id: 0,
            method: "notifications/initialized".into(),
            params: None,
        };
        let s = serde_json::to_string(&req).unwrap();
        assert!(!s.contains("params"), "params must be omitted: {s}");
    }

    #[test]
    fn jsonrpc_response_with_error_deserializes() {
        let s = r#"{"jsonrpc":"2.0","id":5,"error":{"code":-32601,"message":"Method not found"}}"#;
        let r: JsonRpcResponse = serde_json::from_str(s).unwrap();
        assert_eq!(r.id, 5);
        let err = r.error.unwrap();
        assert_eq!(err.code, -32601);
        assert_eq!(err.message, "Method not found");
    }

    #[test]
    fn jsonrpc_response_with_result_deserializes() {
        let s = r#"{"jsonrpc":"2.0","id":3,"result":{"ok":true}}"#;
        let r: JsonRpcResponse = serde_json::from_str(s).unwrap();
        assert_eq!(r.id, 3);
        assert!(r.error.is_none());
        assert_eq!(r.result.unwrap()["ok"], true);
    }

    #[test]
    fn mcp_call_result_parses_text_content() {
        let s = r#"{"content":[{"type":"text","text":"hello world"}],"isError":false}"#;
        let r: McpCallResult = serde_json::from_str(s).unwrap();
        assert!(!r.is_error);
        assert_eq!(r.content.len(), 1);
        match &r.content[0] {
            McpContent::Text { text } => assert_eq!(text, "hello world"),
            _ => panic!("wrong variant"),
        }
    }

    #[test]
    fn mcp_call_result_parses_image_content() {
        let s = r#"{"content":[{"type":"image","data":"aGVsbG8=","mimeType":"image/png"}],"isError":false}"#;
        let r: McpCallResult = serde_json::from_str(s).unwrap();
        match &r.content[0] {
            McpContent::Image { data, mime_type } => {
                assert_eq!(data, "aGVsbG8=");
                assert_eq!(mime_type, "image/png");
            }
            _ => panic!("wrong variant"),
        }
    }

    #[test]
    fn mcp_server_config_stdio_roundtrip() {
        let cfg = McpServerConfig::Stdio {
            command: "npx".into(),
            args: vec!["-y".into(), "@mcp/server".into()],
            env: HashMap::from([("KEY".into(), "VALUE".into())]),
            cwd: Some(PathBuf::from("/tmp")),
        };
        let s = serde_json::to_string(&cfg).unwrap();
        let back: McpServerConfig = serde_json::from_str(&s).unwrap();
        match back {
            McpServerConfig::Stdio {
                command, args, cwd, ..
            } => {
                assert_eq!(command, "npx");
                assert_eq!(args, vec!["-y", "@mcp/server"]);
                assert_eq!(cwd, Some(PathBuf::from("/tmp")));
            }
            _ => panic!("wrong variant"),
        }
    }

    #[test]
    fn mcp_transport_serializes_lowercase() {
        assert_eq!(
            serde_json::to_string(&McpTransport::Stdio).unwrap(),
            "\"stdio\""
        );
        assert_eq!(
            serde_json::to_string(&McpTransport::Sse).unwrap(),
            "\"sse\""
        );
        assert_eq!(
            serde_json::to_string(&McpTransport::Http).unwrap(),
            "\"http\""
        );
    }
}
