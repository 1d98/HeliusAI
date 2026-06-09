//! MCP HTTP+SSE transport — M5.T2.
//!
//! Implements the 2025-03-26 spec for HTTP+SSE transport:
//!
//! 1. Open `GET <base>/sse` — server returns a stream of SSE events.
//!    The first event is `event: endpoint` with `data: <relative-path>`
//!    giving us the URL to POST requests to.
//! 2. POST JSON-RPC requests to that endpoint URL.
//! 3. The server's responses (and notifications) flow back through
//!    the SSE stream — we read `event: message` events and route
//!    them by `id` to waiting `recv_for` callers.
//!
//! A background task reads the byte stream, parses SSE frames, and
//! forwards `message` events into a per-id oneshot channel. `send`
//! POSTs a request; `recv_for(id)` registers a pending oneshot and
//! races it against a 30-second timeout. `close` signals the reader
//! task to stop and lets the underlying HTTP connection drop.

use super::client::Transport;
use super::types::JsonRpcError;
use super::types::JsonRpcResponse;
use crate::error::{AppError, Result};
use async_trait::async_trait;
use futures_util::StreamExt;
use reqwest::Client;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, oneshot, Mutex};

/// Default per-call timeout for `recv_for`. Matches stdio transport
/// behaviour; long-running MCP tools can override later.
const DEFAULT_RECV_TIMEOUT_SECS: u64 = 30;

/// MCP HTTP+SSE transport. See module docs for the protocol.
pub struct SseTransport {
    /// Base URL we connected to (e.g. `http://localhost:8080`).
    #[allow(dead_code)]
    base_url: String,
    /// Endpoint URL extracted from the SSE handshake
    /// (e.g. `http://localhost:8080/messages?sessionId=xxx`).
    endpoint: Arc<Mutex<Option<String>>>,
    /// HTTP client (with cookie/session support).
    client: Client,
    /// Custom headers to send on every POST (e.g. `Authorization`).
    headers: HashMap<String, String>,
    /// Pending response senders, keyed by JSON-RPC id. `recv_for`
    /// registers here BEFORE its id appears on the wire; the
    /// reader delivers the response by removing the entry and
    /// sending on the oneshot.
    pending: Arc<Mutex<HashMap<u64, oneshot::Sender<JsonRpcResponse>>>>,
    /// Late-arriving responses: when the reader sees a message
    /// event for an id with no pending entry, the response is
    /// stored here. `recv_for` checks this buffer first and
    /// drains the entry it needs. This is necessary because a
    /// wiremock/static SSE body can deliver the full response
    /// set before the call site has called `recv_for`.
    responses: Arc<Mutex<HashMap<u64, JsonRpcResponse>>>,
    /// Channel to signal the reader task to stop.
    close_tx: mpsc::Sender<()>,
    /// Background reader task handle (kept alive while transport is).
    _reader_handle: tokio::task::JoinHandle<()>,
}

/// One parsed SSE event, ready for the consumer.
struct SseEvent {
    event: String,
    data: String,
}

impl SseTransport {
    /// Connect to an MCP server over HTTP+SSE. `headers` are sent on
    /// the initial `GET /sse` and on every `POST <endpoint>`.
    pub async fn connect(
        base_url: &str,
        headers: HashMap<String, String>,
    ) -> Result<Self> {
        let client = Client::builder()
            .user_agent("HeliusAI/0.1")
            .build()
            .map_err(|e| AppError::Internal(format!("SSE client build: {e}")))?;

        // Step 1: Open the SSE stream
        let sse_url = format!("{}/sse", base_url.trim_end_matches('/'));
        let mut sse_req = client.get(&sse_url);
        for (k, v) in &headers {
            sse_req = sse_req.header(k, v);
        }
        sse_req = sse_req.header("Accept", "text/event-stream");
        let resp = sse_req
            .send()
            .await
            .map_err(|e| AppError::Internal(format!("SSE GET {sse_url} failed: {e}")))?;
        if !resp.status().is_success() {
            return Err(AppError::Internal(format!(
                "SSE GET {} returned {}",
                sse_url,
                resp.status()
            )));
        }

        // Step 2: Read events from the stream. The first event MUST
        // be the endpoint announcement. Subsequent `message` events
        // are routed to the pending oneshot map by id; if no
        // pending entry exists yet (the response arrived before
        // the caller invoked `recv_for`), the response is buffered
        // in `responses` and `recv_for` will pick it up.
        let (event_tx, mut event_rx) = mpsc::channel::<SseEvent>(32);
        let pending: Arc<Mutex<HashMap<u64, oneshot::Sender<JsonRpcResponse>>>> =
            Arc::new(Mutex::new(HashMap::new()));
        let responses: Arc<Mutex<HashMap<u64, JsonRpcResponse>>> =
            Arc::new(Mutex::new(HashMap::new()));
        let (close_tx, mut close_rx) = mpsc::channel::<()>(1);

        // Spawn the byte-stream reader: reads raw bytes, parses
        // SSE frames, and dispatches each event. `endpoint` events
        // are forwarded to `event_tx` so the handshake code can
        // pick up the POST URL. `message` events are routed to the
        // pending oneshot (or buffered in `responses` for late
        // `recv_for` calls).
        let pending_for_reader = pending.clone();
        let responses_for_reader = responses.clone();
        let reader_handle = tokio::spawn(async move {
            let mut stream = resp.bytes_stream();
            let mut current_event = String::new();
            let mut current_data: Vec<String> = Vec::new();
            let mut buffer = String::new();

            loop {
                tokio::select! {
                    _ = close_rx.recv() => break,
                    chunk = stream.next() => {
                        let Some(chunk) = chunk else { break }; // EOF
                        let chunk = match chunk {
                            Ok(c) => c,
                            Err(e) => {
                                tracing::warn!("SSE read error: {e}");
                                break;
                            }
                        };
                        // Append to a line buffer so we can split on
                        // \n across chunk boundaries. Some servers
                        // may split one SSE event across two TCP
                        // reads.
                        buffer.push_str(&String::from_utf8_lossy(&chunk));
                        while let Some(idx) = buffer.find('\n') {
                            let line: String =
                                buffer.drain(..=idx).collect();
                            // Strip the trailing newline and any
                            // carriage return so line-level checks
                            // (empty / starts_with) work as expected.
                            let line = line
                                .trim_end_matches('\n')
                                .trim_end_matches('\r');
                            if line.is_empty() {
                                // Dispatch current event
                                if let Some(event_name) =
                                    current_event.strip_prefix("event: ")
                                {
                                    let event_name = event_name.to_string();
                                    let data = current_data.join("\n");
                                    if !data.is_empty() {
                                        if event_name == "message" {
                                            // Route JSON-RPC response to
                                            // the pending oneshot, or
                                            // buffer it for late
                                            // retrieval.
                                            match serde_json::from_str::<
                                                JsonRpcResponse,
                                            >(
                                                &data
                                            ) {
                                                Ok(resp) => {
                                                    let id = resp.id;
                                                    let mut map =
                                                        pending_for_reader
                                                            .lock()
                                                            .await;
                                                    if let Some(tx) =
                                                        map.remove(&id)
                                                    {
                                                        let _ = tx.send(resp);
                                                    } else {
                                                        drop(map);
                                                        responses_for_reader
                                                            .lock()
                                                            .await
                                                            .insert(id, resp);
                                                    }
                                                }
                                                Err(e) => {
                                                    tracing::warn!(
                                                        "SSE: failed to parse message: {e}: {data}"
                                                    );
                                                }
                                            }
                                        } else {
                                            // Other events (e.g.
                                            // `endpoint`) go through
                                            // the mpsc for the
                                            // handshake code to
                                            // consume.
                                            let _ = event_tx
                                                .send(SseEvent {
                                                    event: event_name,
                                                    data,
                                                })
                                                .await;
                                        }
                                    }
                                }
                                current_event.clear();
                                current_data.clear();
                            } else if let Some(name) =
                                line.strip_prefix("event: ")
                            {
                                current_event = format!("event: {name}");
                            } else if let Some(data) =
                                line.strip_prefix("data: ")
                            {
                                current_data.push(data.to_string());
                            }
                            // Ignore other SSE fields (id:, retry:, comments)
                        }
                    }
                }
            }

            // Close all pending senders on EOF
            let mut map = pending_for_reader.lock().await;
            for (_, tx) in map.drain() {
                let _ = tx.send(JsonRpcResponse {
                    jsonrpc: "2.0".into(),
                    id: 0,
                    result: None,
                    error: Some(JsonRpcError {
                        code: -32000,
                        message: "SSE stream closed".into(),
                        data: None,
                    }),
                });
            }
        });

        // Step 3: Read the first event — should be `endpoint`
        let first_event = event_rx.recv().await.ok_or_else(|| {
            AppError::Internal(
                "SSE stream closed before sending endpoint event".into(),
            )
        })?;
        if first_event.event != "endpoint" {
            return Err(AppError::Internal(format!(
                "expected first SSE event 'endpoint', got '{}'",
                first_event.event
            )));
        }
        let endpoint_path = first_event.data.trim().to_string();
        // Endpoint is a relative path (e.g. "/messages?sessionId=xxx").
        // Resolve it against the base URL.
        let endpoint_url = if endpoint_path.starts_with("http://")
            || endpoint_path.starts_with("https://")
        {
            endpoint_path
        } else {
            let base = base_url.trim_end_matches('/');
            let path = if endpoint_path.starts_with('/') {
                endpoint_path
            } else {
                format!("/{endpoint_path}")
            };
            format!("{base}{path}")
        };

        Ok(Self {
            base_url: base_url.to_string(),
            endpoint: Arc::new(Mutex::new(Some(endpoint_url))),
            client,
            headers,
            pending,
            responses,
            close_tx,
            _reader_handle: reader_handle,
        })
    }
}

#[async_trait]
impl Transport for SseTransport {
    async fn send(&self, msg: &str) -> Result<()> {
        let endpoint = self
            .endpoint
            .lock()
            .await
            .clone()
            .ok_or_else(|| AppError::Internal("SSE endpoint not set".into()))?;
        let mut req = self
            .client
            .post(&endpoint)
            .header("Content-Type", "application/json")
            .header("Accept", "application/json, text/event-stream");
        for (k, v) in &self.headers {
            req = req.header(k, v);
        }
        let resp = req
            .body(msg.to_string())
            .send()
            .await
            .map_err(|e| AppError::Internal(format!("SSE POST {endpoint} failed: {e}")))?;
        // Per spec, POST returns 202 Accepted; errors come back as 4xx/5xx
        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(AppError::Internal(format!(
                "SSE POST {endpoint} returned {status}: {body}"
            )));
        }
        Ok(())
    }

    async fn recv_for(&self, id: u64) -> Result<JsonRpcResponse> {
        if id == 0 {
            return Err(AppError::Internal(
                "recv_for(0) called — notifications don't get a response".into(),
            ));
        }
        // If the response already arrived (server pushed it before
        // we got here), return it from the buffer.
        if let Some(resp) = self.responses.lock().await.remove(&id) {
            return Ok(resp);
        }
        let (tx, rx) = oneshot::channel();
        {
            let mut map = self.pending.lock().await;
            // Re-check the buffer: a response could have arrived
            // between the lock release above and this lock acquire.
            if let Some(resp) = self.responses.lock().await.remove(&id) {
                return Ok(resp);
            }
            map.insert(id, tx);
        }
        let resp = tokio::time::timeout(Duration::from_secs(DEFAULT_RECV_TIMEOUT_SECS), rx)
            .await
            .map_err(|_| {
                AppError::Internal(format!(
                    "MCP SSE response timeout after {DEFAULT_RECV_TIMEOUT_SECS}s (id={id})"
                ))
            })?
            .map_err(|_| AppError::Internal("MCP SSE oneshot closed".into()))?;
        Ok(resp)
    }

    async fn close(&self) -> Result<()> {
        // Signal the reader task to stop. We best-effort `send` —
        // the channel may already be closed if the reader has
        // exited, which is fine.
        let _ = self.close_tx.send(()).await;
        // No HTTP close handshake in MCP spec — disconnect by
        // dropping the reader task (the close_tx signal triggers
        // the break in its loop, after which the JoinHandle is
        // dropped along with this struct).
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    /// SSE response with an `endpoint` event followed by a JSON-RPC
    /// response for id=1 (initialize result). Mirrors what a real
    /// MCP HTTP+SSE server sends during the handshake.
    const HANDSHAKE_BODY: &str = "event: endpoint\n\
                                  data: /messages?sessionId=test123\n\
                                  \n\
                                  event: message\n\
                                  data: {\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"protocolVersion\":\"2024-11-05\"}}\n\
                                  \n";

    #[tokio::test]
    async fn sse_handshake_parses_endpoint_event() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/sse"))
            .respond_with(
                ResponseTemplate::new(200)
                    .insert_header("Content-Type", "text/event-stream")
                    .insert_header("Cache-Control", "no-cache")
                    .set_body_string(HANDSHAKE_BODY),
            )
            .mount(&server)
            .await;

        let transport =
            SseTransport::connect(&server.uri(), HashMap::new())
                .await
                .expect("connect");
        let endpoint = transport.endpoint.lock().await.clone().unwrap();
        assert!(
            endpoint.contains("sessionId=test123"),
            "endpoint should contain session id: {endpoint}"
        );
    }

    #[tokio::test]
    async fn sse_send_posts_to_endpoint_url() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/sse"))
            .respond_with(
                ResponseTemplate::new(200)
                    .insert_header("Content-Type", "text/event-stream")
                    .set_body_string(HANDSHAKE_BODY),
            )
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/messages"))
            .respond_with(ResponseTemplate::new(202))
            .expect(1)
            .mount(&server)
            .await;

        let transport =
            SseTransport::connect(&server.uri(), HashMap::new())
                .await
                .expect("connect");
        transport
            .send(r#"{"jsonrpc":"2.0","id":1,"method":"initialize"}"#)
            .await
            .expect("send");
    }

    #[tokio::test]
    async fn sse_send_forwards_custom_headers() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/sse"))
            .respond_with(
                ResponseTemplate::new(200)
                    .insert_header("Content-Type", "text/event-stream")
                    .set_body_string(HANDSHAKE_BODY),
            )
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/messages"))
            .and(wiremock::matchers::header(
                "Authorization",
                "Bearer test-token",
            ))
            .respond_with(ResponseTemplate::new(202))
            .expect(1)
            .mount(&server)
            .await;

        let mut headers = HashMap::new();
        headers.insert("Authorization".into(), "Bearer test-token".into());
        let transport = SseTransport::connect(&server.uri(), headers)
            .await
            .expect("connect");
        transport
            .send(r#"{"jsonrpc":"2.0","id":1,"method":"initialize"}"#)
            .await
            .expect("send");
    }

    #[tokio::test]
    async fn sse_recv_for_routes_response_by_id() {
        // Server returns an endpoint event, then two `message`
        // events with different ids. The forwarder must route each
        // to the right `recv_for` caller.
        let body = "event: endpoint\n\
                    data: /messages?sessionId=abc\n\
                    \n\
                    event: message\n\
                    data: {\"jsonrpc\":\"2.0\",\"id\":42,\"result\":{\"echo\":\"two\"}}\n\
                    \n\
                    event: message\n\
                    data: {\"jsonrpc\":\"2.0\",\"id\":7,\"result\":{\"echo\":\"one\"}}\n\
                    \n";
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/sse"))
            .respond_with(
                ResponseTemplate::new(200)
                    .insert_header("Content-Type", "text/event-stream")
                    .set_body_string(body),
            )
            .mount(&server)
            .await;

        let transport =
            SseTransport::connect(&server.uri(), HashMap::new())
                .await
                .expect("connect");

        // Request id=42 first; even though id=7's message arrives
        // first in the stream, recv_for(42) must wait for the
        // id=42 message.
        let r42 = transport.recv_for(42).await.expect("recv_for 42");
        assert_eq!(r42.id, 42);
        assert_eq!(r42.result.unwrap()["echo"], "two");

        let r7 = transport.recv_for(7).await.expect("recv_for 7");
        assert_eq!(r7.id, 7);
        assert_eq!(r7.result.unwrap()["echo"], "one");
    }

    #[tokio::test]
    async fn sse_recv_for_zero_rejects() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/sse"))
            .respond_with(
                ResponseTemplate::new(200)
                    .insert_header("Content-Type", "text/event-stream")
                    .set_body_string(HANDSHAKE_BODY),
            )
            .mount(&server)
            .await;
        let transport =
            SseTransport::connect(&server.uri(), HashMap::new())
                .await
                .expect("connect");
        let err = transport.recv_for(0).await.unwrap_err();
        assert!(err.to_string().contains("notifications"));
    }

    #[tokio::test]
    async fn sse_get_failure_errors_on_connect() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/sse"))
            .respond_with(ResponseTemplate::new(503))
            .mount(&server)
            .await;
        let res = SseTransport::connect(&server.uri(), HashMap::new()).await;
        match res {
            Ok(_) => panic!("expected error on 503, got Ok"),
            Err(e) => assert!(
                e.to_string().contains("503"),
                "expected 503 in error: {e}"
            ),
        }
    }

    #[tokio::test]
    async fn sse_missing_endpoint_event_errors() {
        let server = MockServer::start().await;
        let body = "event: message\n\
                    data: {\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{}}\n\
                    \n";
        Mock::given(method("GET"))
            .and(path("/sse"))
            .respond_with(
                ResponseTemplate::new(200)
                    .insert_header("Content-Type", "text/event-stream")
                    .set_body_string(body),
            )
            .mount(&server)
            .await;
        let res = SseTransport::connect(&server.uri(), HashMap::new()).await;
        match res {
            Ok(_) => panic!("expected error, got Ok"),
            Err(e) => assert!(
                e.to_string().contains("endpoint"),
                "expected endpoint-related error: {e}"
            ),
        }
    }
}
