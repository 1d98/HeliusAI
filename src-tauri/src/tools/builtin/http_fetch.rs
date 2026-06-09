use crate::error::{AppError, Result};
use crate::tools::tool::{Tool, ToolDescriptor, ToolResult};
use async_trait::async_trait;
use serde_json::{json, Value};
use std::time::Duration;

/// Fetches an HTTP/HTTPS URL and returns the status, headers, and
/// body (truncated to 100KB). Only `http://` and `https://` schemes
/// are allowed; `file://`, `ftp://`, and similar are rejected. The
/// tool is `requires_approval: true` because it can leak data to
/// arbitrary external servers and the result is fed back to the
/// model.
pub struct HttpFetchTool;

impl Default for HttpFetchTool {
    fn default() -> Self {
        Self::new()
    }
}

impl HttpFetchTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl Tool for HttpFetchTool {
    fn descriptor(&self) -> ToolDescriptor {
        ToolDescriptor::new(
            "http_fetch",
            "HTTP fetch",
            "Fetch the contents of an HTTP/HTTPS URL. Returns the response body (truncated to 100KB) and headers. Use this to download files, fetch API responses, or read web pages.",
            json!({
                "type": "object",
                "properties": {
                    "url": {
                        "type": "string",
                        "description": "The URL to fetch (http:// or https://)."
                    },
                    "method": {
                        "type": "string",
                        "description": "HTTP method: GET, POST, PUT, DELETE. Default GET."
                    },
                    "headers": {
                        "type": "object",
                        "description": "Optional HTTP headers as key-value pairs.",
                        "additionalProperties": {"type": "string"}
                    },
                    "body": {
                        "type": "string",
                        "description": "Optional request body for POST/PUT."
                    },
                    "timeout_ms": {
                        "type": "integer",
                        "description": "Request timeout in milliseconds. Default 30000 (30s)."
                    }
                },
                "required": ["url"]
            }),
            Some("network".into()),
            true,
        )
    }

    async fn execute(&self, args: Value) -> Result<ToolResult> {
        let url = args
            .get("url")
            .and_then(|v| v.as_str())
            .ok_or_else(|| AppError::Invalid("missing argument 'url'".into()))?;
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            return Ok(ToolResult::err(format!(
                "only http/https URLs allowed: {url}"
            )));
        }
        let method = args
            .get("method")
            .and_then(|v| v.as_str())
            .unwrap_or("GET");
        let timeout_ms = args
            .get("timeout_ms")
            .and_then(|v| v.as_u64())
            .unwrap_or(30_000);

        let client = reqwest::Client::builder()
            .timeout(Duration::from_millis(timeout_ms))
            .user_agent("HeliusAI/0.1 (+https://helius.ai)")
            .build()
            .map_err(|e| AppError::Internal(e.to_string()))?;

        let method_parsed: reqwest::Method = method
            .parse()
            .map_err(|_| AppError::Invalid(format!("invalid method {method}")))?;

        let mut req = client.request(method_parsed, url);

        if let Some(headers) = args.get("headers").and_then(|v| v.as_object()) {
            for (k, v) in headers {
                if let Some(s) = v.as_str() {
                    req = req.header(k, s);
                }
            }
        }
        if let Some(body) = args.get("body").and_then(|v| v.as_str()) {
            req = req.body(body.to_string());
        }

        match req.send().await {
            Err(e) => Ok(ToolResult::err(format!("request failed: {e}"))),
            Ok(resp) => {
                let status = resp.status().as_u16();
                let mut headers_map = serde_json::Map::new();
                for (k, v) in resp.headers().iter() {
                    if let Ok(s) = v.to_str() {
                        headers_map.insert(k.to_string(), Value::String(s.to_string()));
                    }
                }
                let bytes = resp.bytes().await.unwrap_or_default();
                let truncated = bytes.len() > 102_400;
                let body_text = if truncated {
                    String::from_utf8_lossy(&bytes[..102_400]).to_string()
                } else {
                    String::from_utf8_lossy(&bytes).to_string()
                };
                Ok(ToolResult::ok(json!({
                    "status": status,
                    "headers": headers_map,
                    "body": body_text,
                    "truncated": truncated,
                    "size": bytes.len(),
                })))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[tokio::test]
    async fn http_fetch_get_returns_status_and_body() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/hello"))
            .respond_with(
                ResponseTemplate::new(200)
                    .insert_header("x-test", "yes")
                    .set_body_string("hi there"),
            )
            .mount(&server)
            .await;

        let tool = HttpFetchTool::new();
        let res = tool
            .execute(json!({"url": format!("{}/hello", server.uri())}))
            .await
            .unwrap();
        assert!(!res.is_error, "expected ok, got: {:?}", res.content);
        assert_eq!(
            res.content.get("status").and_then(|v| v.as_u64()),
            Some(200)
        );
        assert_eq!(
            res.content
                .get("body")
                .and_then(|v| v.as_str())
                .unwrap(),
            "hi there"
        );
        assert_eq!(
            res.content
                .get("headers")
                .and_then(|v| v.get("x-test"))
                .and_then(|v| v.as_str()),
            Some("yes")
        );
    }

    #[tokio::test]
    async fn http_fetch_rejects_non_http_scheme() {
        let tool = HttpFetchTool::new();
        let res = tool
            .execute(json!({"url": "file:///etc/passwd"}))
            .await
            .unwrap();
        assert!(res.is_error);
        let msg = res.content.as_str().unwrap();
        assert!(msg.contains("only http/https"), "got: {msg}");
    }

    #[tokio::test]
    async fn http_fetch_returns_status_code_on_404() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/missing"))
            .respond_with(ResponseTemplate::new(404).set_body_string("nope"))
            .mount(&server)
            .await;

        let tool = HttpFetchTool::new();
        let res = tool
            .execute(json!({"url": format!("{}/missing", server.uri())}))
            .await
            .unwrap();
        assert!(!res.is_error, "404 is a soft result, not a hard error");
        assert_eq!(
            res.content.get("status").and_then(|v| v.as_u64()),
            Some(404)
        );
    }

    #[tokio::test]
    async fn http_fetch_missing_url_arg_returns_error() {
        let tool = HttpFetchTool::new();
        let res = tool.execute(json!({})).await;
        assert!(res.is_err(), "missing required arg should surface as Err");
    }
}
