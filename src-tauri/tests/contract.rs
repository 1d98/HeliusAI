//! End-to-end integration tests that exercise the Tauri command
//! surface used by the front-end.
//!
//! The point of these tests is to catch *contract drift* — i.e. the
//! front-end (TypeScript) and back-end (Rust) talking past each
//! other because a field was renamed on one side but not the other.
//! They mirror the test approach the existing per-module unit tests
//! can't take: they import the public types from the actual
//! `heliusai_lib` crate and assert the JSON shape the front-end
//! will see over the Tauri IPC boundary.
//!
//! The front-end types are pinned in
//! `src/features/chat/useChat.ts` and `src/features/sessions/api.ts`.
//! Whenever a test here is updated, the matching TS interface MUST
//! be updated at the same time (and vice-versa).

use heliusai_lib::commands::chat::{
    DoneEvent, ErrorEvent, LoadingEvent, MetricsEvent, ThinkingEvent, TokenEvent,
    ToolApprovalRequestEvent, ToolCallEvent, ToolResultEvent,
};
use heliusai_lib::events::{
    CHAT_DONE, CHAT_ERROR, CHAT_LOADING, CHAT_METRICS, CHAT_THINKING, CHAT_TOKEN,
    CHAT_TOOL_APPROVAL_REQUEST, CHAT_TOOL_CALL, CHAT_TOOL_RESULT,
};
use heliusai_lib::providers::ChatMetrics;
use heliusai_lib::storage::sessions::{ChatMessage, ChatRole, ToolCall};
use serde_json::{json, Value};

fn assert_field(json: &Value, key: &str, expected: &Value) {
    let got = json
        .get(key)
        .unwrap_or_else(|| panic!("payload missing required key `{key}`: {json}"));
    assert_eq!(
        got, expected,
        "field `{key}` mismatch: expected {expected}, got {got}"
    );
}

// ===== Tauri event name constants =====
//
// The front-end listens on these via `listen('chat://token', ...)`.
// If the constant moves (e.g. typo or a rename), every chat pane
// silently stops updating. Pinning the string in a test means
// drift fails here, not in production.

#[test]
fn chat_event_names_are_stable() {
    // If any of these changes, the corresponding `listen('chat://…')`
    // call in `src/features/chat/useChat.ts` MUST be updated at the
    // same time. The test exists to make a refactor that breaks
    // the contract impossible to merge.
    assert_eq!(CHAT_TOKEN, "chat://token");
    assert_eq!(CHAT_THINKING, "chat://thinking");
    assert_eq!(CHAT_METRICS, "chat://metrics");
    assert_eq!(CHAT_DONE, "chat://done");
    assert_eq!(CHAT_ERROR, "chat://error");
    assert_eq!(CHAT_LOADING, "chat://loading");
    assert_eq!(CHAT_TOOL_CALL, "chat://tool_call");
    assert_eq!(CHAT_TOOL_RESULT, "chat://tool_result");
    assert_eq!(CHAT_TOOL_APPROVAL_REQUEST, "chat://tool_approval_request");
}

// ===== TokenEvent =====
//
// Front-end `useChat.ts::TokenPayload`:
//   { session_id, content, tool_call? }

#[test]
fn token_event_serde_matches_ts_contract() {
    let event = TokenEvent {
        session_id: "s1".into(),
        content: "hello".into(),
        tool_call: None,
    };
    let v = serde_json::to_value(&event).unwrap();
    assert_field(&v, "session_id", &json!("s1"));
    assert_field(&v, "content", &json!("hello"));
    // `tool_call` is `Option<ToolCallPartial>` and serialised
    // only when present (`Option` + `Serialize` doesn't skip None
    // by default — but `ToolCallPartial` is always present as a
    // value, so we expect the field to exist; whether it's null
    // is fine for the front-end which uses an `?.` chain).
    assert!(v.get("tool_call").is_some(), "tool_call key must exist");
}

#[test]
fn token_event_with_tool_call_carries_canonical_fields() {
    let event = TokenEvent {
        session_id: "s1".into(),
        content: String::new(),
        tool_call: Some(heliusai_lib::commands::chat::ToolCallPartial {
            id: "call_1".into(),
            name: "read_file".into(),
            args: json!({ "path": "/tmp" }),
        }),
    };
    let v = serde_json::to_value(&event).unwrap();
    let tc = v.get("tool_call").expect("tool_call present");
    assert_field(tc, "id", &json!("call_1"));
    assert_field(tc, "name", &json!("read_file"));
    assert_field(tc, "args", &json!({ "path": "/tmp" }));
}

// ===== ThinkingEvent =====
//
// Front-end `useChat.ts::ThinkingPayload`:
//   { session_id, content }

#[test]
fn thinking_event_serde_matches_ts_contract() {
    let event = ThinkingEvent {
        session_id: "s1".into(),
        content: "reasoning…".into(),
    };
    let v = serde_json::to_value(&event).unwrap();
    assert_field(&v, "session_id", &json!("s1"));
    assert_field(&v, "content", &json!("reasoning…"));
}

// ===== MetricsEvent =====
//
// Front-end `useChat.ts::MetricsPayload`:
//   { session_id, metrics: ChatMetrics }

#[test]
fn metrics_event_serde_matches_ts_contract() {
    let event = MetricsEvent {
        session_id: "s1".into(),
        metrics: ChatMetrics {
            prompt_tokens: 10,
            completion_tokens: 20,
            total_duration_ms: 1000,
            first_token_ms: Some(100),
            tps: 20.0,
        },
    };
    let v = serde_json::to_value(&event).unwrap();
    assert_field(&v, "session_id", &json!("s1"));
    let m = v.get("metrics").expect("metrics object present");
    assert_field(m, "prompt_tokens", &json!(10));
    assert_field(m, "completion_tokens", &json!(20));
    assert_field(m, "total_duration_ms", &json!(1000));
    assert_field(m, "first_token_ms", &json!(100));
    assert_field(m, "tps", &json!(20.0));
}

// ===== DoneEvent =====
//
// Front-end `useChat.ts::DonePayload`:
//   { session_id, usage: ChatUsage, finish_reason, message: ChatMessage }

#[test]
fn done_event_serde_matches_ts_contract() {
    let event = DoneEvent {
        session_id: "s1".into(),
        usage: heliusai_lib::commands::chat::ChatUsage {
            prompt_tokens: 5,
            completion_tokens: 7,
            total_tokens: 12,
        },
        finish_reason: "stop".into(),
        message: ChatMessage {
            id: "a1".into(),
            role: ChatRole::Assistant,
            content: "answer".into(),
            created_at: 1,
            thinking: Some("r".into()),
            metrics: None,
            tool_calls: None,
            tool_call_id: None,
            name: None,
            is_error: None,
        },
    };
    let v = serde_json::to_value(&event).unwrap();
    assert_field(&v, "session_id", &json!("s1"));
    assert_field(&v, "finish_reason", &json!("stop"));
    let usage = v.get("usage").expect("usage object present");
    assert_field(usage, "prompt_tokens", &json!(5));
    assert_field(usage, "completion_tokens", &json!(7));
    assert_field(usage, "total_tokens", &json!(12));
    let message = v.get("message").expect("message object present");
    assert_field(message, "id", &json!("a1"));
    assert_field(message, "role", &json!("assistant"));
    assert_field(message, "content", &json!("answer"));
    assert_field(message, "created_at", &json!(1));
    assert_field(message, "thinking", &json!("r"));
}

// ===== ErrorEvent =====

#[test]
fn error_event_serde_matches_ts_contract() {
    let event = ErrorEvent {
        session_id: "s1".into(),
        message: "boom".into(),
    };
    let v = serde_json::to_value(&event).unwrap();
    assert_field(&v, "session_id", &json!("s1"));
    assert_field(&v, "message", &json!("boom"));
}

// ===== LoadingEvent =====
//
// Front-end `useChat.ts::LoadingPayload`:
//   { session_id, state: 'starting' | 'started' | 'complete' }

#[test]
fn loading_event_serde_matches_ts_contract() {
    for state in ["starting", "started", "complete"] {
        let event = LoadingEvent {
            session_id: "s1".into(),
            state: state.into(),
        };
        let v = serde_json::to_value(&event).unwrap();
        assert_field(&v, "session_id", &json!("s1"));
        assert_field(&v, "state", &json!(state));
    }
}

// ===== ToolCallEvent =====
//
// Front-end `useChat.ts::ToolCallPayload`:
//   { session_id, id, name, args }

#[test]
fn tool_call_event_serde_matches_ts_contract() {
    let event = ToolCallEvent {
        session_id: "s1".into(),
        id: "call_1".into(),
        name: "read_file".into(),
        args: json!({ "path": "/x" }),
    };
    let v = serde_json::to_value(&event).unwrap();
    assert_field(&v, "session_id", &json!("s1"));
    assert_field(&v, "id", &json!("call_1"));
    assert_field(&v, "name", &json!("read_file"));
    assert_field(&v, "args", &json!({ "path": "/x" }));
}

// ===== ToolResultEvent =====
//
// Front-end `useChat.ts::ToolResultPayload`:
//   { session_id, tool_call_id, name, content, is_error }

#[test]
fn tool_result_event_serde_matches_ts_contract() {
    let event = ToolResultEvent {
        session_id: "s1".into(),
        tool_call_id: "call_1".into(),
        name: "read_file".into(),
        content: json!("file contents"),
        is_error: false,
    };
    let v = serde_json::to_value(&event).unwrap();
    assert_field(&v, "session_id", &json!("s1"));
    assert_field(&v, "tool_call_id", &json!("call_1"));
    assert_field(&v, "name", &json!("read_file"));
    assert_field(&v, "content", &json!("file contents"));
    assert_field(&v, "is_error", &json!(false));
}

// ===== ToolApprovalRequestEvent =====
//
// Front-end `useToolApproval.ts::ApprovalRequestPayload`:
//   { session_id, request_id, tool_call_id, tool_id,
//     display_name?, args }

#[test]
fn tool_approval_request_event_serde_matches_ts_contract() {
    let event = ToolApprovalRequestEvent {
        session_id: "s1".into(),
        request_id: "r1".into(),
        tool_call_id: "tc-1".into(),
        tool_id: "read_file".into(),
        display_name: "Read file".into(),
        args: json!({ "path": "/x" }),
    };
    let v = serde_json::to_value(&event).unwrap();
    assert_field(&v, "session_id", &json!("s1"));
    assert_field(&v, "request_id", &json!("r1"));
    assert_field(&v, "tool_call_id", &json!("tc-1"));
    assert_field(&v, "tool_id", &json!("read_file"));
    assert_field(&v, "display_name", &json!("Read file"));
    assert_field(&v, "args", &json!({ "path": "/x" }));
}

// ===== ChatMessage round-trip =====
//
// Front-end `src/features/sessions/api.ts::ChatMessage`:
//   { id, role, content, created_at,
//     tool_calls?, tool_call_id?, name?, is_error?,
//     thinking?, metrics? }

#[test]
fn chat_message_serde_matches_ts_contract() {
    let m = ChatMessage {
        id: "m1".into(),
        role: ChatRole::Assistant,
        content: "hi".into(),
        created_at: 100,
        thinking: None,
        metrics: None,
        tool_calls: None,
        tool_call_id: None,
        name: None,
        is_error: None,
    };
    let v = serde_json::to_value(&m).unwrap();
    assert_field(&v, "id", &json!("m1"));
    assert_field(&v, "role", &json!("assistant"));
    assert_field(&v, "content", &json!("hi"));
    assert_field(&v, "created_at", &json!(100));
}

#[test]
fn chat_message_with_tool_calls_serde_matches_ts_contract() {
    let m = ChatMessage {
        id: "a1".into(),
        role: ChatRole::Assistant,
        content: String::new(),
        created_at: 1,
        thinking: Some("reasoning".into()),
        metrics: Some(ChatMetrics {
            prompt_tokens: 5,
            completion_tokens: 3,
            total_duration_ms: 200,
            first_token_ms: Some(50),
            tps: 20.0,
        }),
        tool_calls: Some(vec![ToolCall {
            id: "c1".into(),
            name: "read_file".into(),
            args: json!({ "path": "/tmp" }),
        }]),
        tool_call_id: None,
        name: None,
        is_error: None,
    };
    let v = serde_json::to_value(&m).unwrap();
    let tcs = v
        .get("tool_calls")
        .and_then(|x| x.as_array())
        .expect("tool_calls must be an array");
    assert_eq!(tcs.len(), 1);
    assert_field(&tcs[0], "id", &json!("c1"));
    assert_field(&tcs[0], "name", &json!("read_file"));
    assert_field(&tcs[0], "args", &json!({ "path": "/tmp" }));
    assert_field(&v, "thinking", &json!("reasoning"));
    let metrics = v.get("metrics").expect("metrics object");
    assert_field(metrics, "prompt_tokens", &json!(5));
    assert_field(metrics, "completion_tokens", &json!(3));
}

#[test]
fn chat_message_optional_fields_absent_when_none() {
    // Optional fields are `#[serde(skip_serializing_if = "Option::is_none")]`
    // so the wire format matches the front-end's `field?:` interface
    // (a missing key, not `null`). This test pins that behaviour so
    // a refactor that drops the skip-serialise-if doesn't go unnoticed.
    let m = ChatMessage {
        id: "m1".into(),
        role: ChatRole::User,
        content: "hi".into(),
        created_at: 1,
        thinking: None,
        metrics: None,
        tool_calls: None,
        tool_call_id: None,
        name: None,
        is_error: None,
    };
    let v = serde_json::to_value(&m).unwrap();
    for skipped in [
        "thinking",
        "metrics",
        "tool_calls",
        "tool_call_id",
        "name",
        "is_error",
    ] {
        assert!(
            v.get(skipped).is_none(),
            "field `{skipped}` must be omitted from the wire format when None, got: {v}"
        );
    }
}
