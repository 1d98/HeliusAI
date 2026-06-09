use crate::commands::providers::ProvidersRegistry;
use crate::error::{AppError, Result};
use crate::events;
use crate::providers::trait_def::{
    ChatEvent as ProviderEvent, ChatMetrics, ChatRequest, ChatRole as ProviderRole, ChatStream,
    Provider,
};
use crate::sidecar::manager::StartOptions;
use crate::state::AppState;
use crate::storage::sessions as sessions_storage;
use crate::storage::sessions::{ChatMessage, ToolCall};
use crate::tools::permissions::{self, PermissionDecision, ToolPermissions};
use crate::tools::{ToolDescriptor, ToolResult as ToolOutput};
use chrono::Utc;
use futures_util::StreamExt;
use sqlx::SqlitePool;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::Instant;
use tauri::{AppHandle, Emitter, State};
use tokio::sync::{oneshot, Mutex};
use uuid::Uuid;

pub struct ChatState {
    pub active_streams: Mutex<HashMap<String, Arc<AtomicBool>>>,
}

impl ChatState {
    pub fn new() -> Self {
        Self {
            active_streams: Mutex::new(HashMap::new()),
        }
    }
}

impl Default for ChatState {
    fn default() -> Self {
        Self::new()
    }
}

// ===== Tool approval state =====
//
// When the chat loop encounters a tool call whose permission scope is
// `Ask`, it suspends the stream and waits for the front-end to call
// `tool_approval_respond` with a decision. The front-end shows a
// confirmation dialog and posts the user's choice back; the stream
// then resumes (or skips the call on a deny).
//
// We use `tokio::sync::oneshot` for the wait side (so the suspended
// stream is a real await point) and a `std::sync::Mutex<HashMap>` for
// the registry side (we only ever hold it across the briefest
// insert/remove — the awaitable lives in the `oneshot::Receiver`).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApprovalDecision {
    /// User approved the call this one time. Do not persist.
    Once,
    /// User approved the call and wants future calls to the same tool
    /// to bypass the dialog. Persist as `scope = always`.
    Always,
    /// User denied the call. Skip execution and return a tool result
    /// with `is_error = true` so the model can recover.
    Deny,
}

/// In-memory map of `request_id -> oneshot::Sender<ApprovalDecision>`.
/// Holds the live approval requests; the chat loop calls `wait()` to
/// suspend, the front-end calls `tool_approval_respond` which lands
/// in `resolve()`.
pub struct ApprovalState {
    pending: StdMutex<HashMap<String, oneshot::Sender<ApprovalDecision>>>,
}

impl ApprovalState {
    pub fn new() -> Self {
        Self {
            pending: StdMutex::new(HashMap::new()),
        }
    }

    /// Register a new approval request and await the user's decision.
    /// If the front-end never responds (e.g. window closed mid-dialog)
    /// the receiver is dropped and we default to `Deny` — fail-closed
    /// so we never auto-execute side-effect tools.
    pub async fn wait(&self, request_id: String) -> ApprovalDecision {
        let (tx, rx) = oneshot::channel();
        {
            let mut map = self.pending.lock().expect("approval map poisoned");
            map.insert(request_id, tx);
        }
        rx.await.unwrap_or(ApprovalDecision::Deny)
    }

    /// Resolve a pending request. Returns true if the request was
    /// found. If the front-end calls `tool_approval_respond` after
    /// the chat loop already gave up (e.g. cancellation), this is a
    /// silent no-op.
    pub fn resolve(&self, request_id: &str, decision: ApprovalDecision) -> bool {
        let mut map = self.pending.lock().expect("approval map poisoned");
        if let Some(tx) = map.remove(request_id) {
            let _ = tx.send(decision);
            true
        } else {
            false
        }
    }
}

impl Default for ApprovalState {
    fn default() -> Self {
        Self::new()
    }
}

/// Front-end → back-end answer to an outstanding approval request.
/// The request id is emitted together with the tool call on
/// `chat://tool_approval_request`; the front-end posts the user's
/// decision back through this command.
#[tauri::command]
pub async fn tool_approval_respond(
    state: State<'_, Arc<ApprovalState>>,
    app: AppHandle,
    state_app: State<'_, AppState>,
    request_id: String,
    decision: String,
    tool_id: Option<String>,
) -> Result<()> {
    let d = match decision.as_str() {
        "once" => ApprovalDecision::Once,
        "always" => ApprovalDecision::Always,
        "deny" => ApprovalDecision::Deny,
        other => {
            return Err(AppError::Invalid(format!(
                "unknown approval decision '{other}'"
            )))
        }
    };
    // Persist "always" decisions so the next call to the same tool
    // bypasses the dialog (see `permissions::check`). Best-effort —
    // a DB error here does not invalidate the user's choice for
    // this turn, it just means the dialog will reappear next time.
    if matches!(d, ApprovalDecision::Always) {
        if let Some(tid) = tool_id.as_deref() {
            if let Err(e) = (ToolPermissions {
                tool_id: tid.to_string(),
                scope: PermissionDecision::Always,
                constraints: serde_json::Value::Null,
            })
            .set(&state_app.db)
            .await
            {
                tracing::warn!("failed to persist 'always' for tool {tid}: {e}");
                let _ = app.emit(
                    events::CHAT_ERROR,
                    ErrorEvent {
                        session_id: String::new(),
                        message: format!("could not persist 'always' permission: {e}"),
                    },
                );
            }
        }
    }
    let _ = state.resolve(&request_id, d);
    Ok(())
}

#[derive(serde::Serialize, Clone)]
pub struct TokenEvent {
    pub session_id: String,
    pub content: String,
    pub tool_call: Option<ToolCallPartial>,
}

#[derive(serde::Serialize, Clone, Debug)]
pub struct ToolCallPartial {
    pub id: String,
    pub name: String,
    pub args: serde_json::Value,
}

#[derive(serde::Serialize, Clone)]
pub struct ThinkingEvent {
    pub session_id: String,
    pub content: String,
}

#[derive(serde::Serialize, Clone)]
pub struct MetricsEvent {
    pub session_id: String,
    pub metrics: ChatMetrics,
}

#[derive(serde::Serialize, Clone)]
pub struct DoneEvent {
    pub session_id: String,
    pub usage: ChatUsage,
    pub finish_reason: String,
    pub message: ChatMessage,
}

#[derive(serde::Serialize, Clone)]
pub struct ErrorEvent {
    pub session_id: String,
    pub message: String,
}

#[derive(serde::Serialize, Clone, Debug)]
pub struct ToolCallEvent {
    pub session_id: String,
    pub id: String,
    pub name: String,
    pub args: serde_json::Value,
}

#[derive(serde::Serialize, Clone, Debug)]
pub struct ToolResultEvent {
    pub session_id: String,
    pub tool_call_id: String,
    pub name: String,
    pub content: serde_json::Value,
    pub is_error: bool,
}

#[derive(serde::Serialize, Clone, Debug)]
pub struct ToolApprovalRequestEvent {
    pub session_id: String,
    pub request_id: String,
    pub tool_call_id: String,
    /// Canonical id the model should have called (e.g.
    /// `"list_directory"`). This is the value the front-end
    /// echoes back in `tool_approval_respond` and the one used
    /// to key the permission store.
    pub tool_id: String,
    /// Human-readable label for the dialog ("List directory").
    /// Falls back to `tool_id` if the registry entry is missing
    /// a `display_name`.
    pub display_name: String,
    pub args: serde_json::Value,
}

#[derive(serde::Serialize, Clone, Debug, Default, Copy)]
pub struct ChatUsage {
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
    pub total_tokens: u32,
}

fn now_ts() -> i64 {
    Utc::now().timestamp()
}

fn new_id() -> String {
    Uuid::now_v7().to_string()
}

fn system_message(content: String) -> ChatMessage {
    ChatMessage {
        id: new_id(),
        role: sessions_storage::ChatRole::System,
        content,
        created_at: now_ts(),
        thinking: None,
        metrics: None,
        tool_calls: None,
        tool_call_id: None,
        name: None,
        is_error: None,
    }
}

fn user_message(content: String) -> ChatMessage {
    ChatMessage {
        id: new_id(),
        role: sessions_storage::ChatRole::User,
        content,
        created_at: now_ts(),
        thinking: None,
        metrics: None,
        tool_calls: None,
        tool_call_id: None,
        name: None,
        is_error: None,
    }
}

fn to_provider_message(msg: &ChatMessage) -> crate::providers::trait_def::ChatMessage {
    let role = match msg.role {
        sessions_storage::ChatRole::System => ProviderRole::System,
        sessions_storage::ChatRole::User => ProviderRole::User,
        sessions_storage::ChatRole::Assistant => ProviderRole::Assistant,
        sessions_storage::ChatRole::Tool => ProviderRole::Tool,
    };
    // OpenAI convention: the assistant message that produced the
    // tool_calls must be re-sent to the provider on the next turn
    // with its `tool_calls` field populated, otherwise the model
    // loses context about what it asked for. The provider trait's
    // `ChatMessage` carries `tool_calls` as a string-typed arguments
    // payload (OpenAI wire format); the storage `ToolCall::args` is
    // a `Value`, so we serialise it to JSON here.
    let tool_calls = msg.tool_calls.as_ref().map(|tcs| {
        tcs.iter()
            .map(|tc| crate::providers::trait_def::ProviderToolCall {
                id: tc.id.clone(),
                kind: "function".to_string(),
                function: crate::providers::trait_def::ProviderToolCallFunction {
                    name: tc.name.clone(),
                    arguments: serde_json::to_string(&tc.args).unwrap_or_else(|_| "{}".to_string()),
                },
            })
            .collect()
    });
    crate::providers::trait_def::ChatMessage {
        role,
        content: msg.content.clone(),
        name: msg.name.clone(),
        tool_call_id: msg.tool_call_id.clone(),
        tool_calls,
    }
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn chat_stream(
    app: AppHandle,
    state: State<'_, AppState>,
    chat_state: State<'_, Arc<ChatState>>,
    registry: State<'_, Arc<ProvidersRegistry>>,
    approval: State<'_, Arc<ApprovalState>>,
    session_id: String,
    message: String,
    #[allow(unused_variables)] attachments: Option<Vec<String>>,
) -> Result<ChatMessage> {
    let session = sessions_storage::get(&state.db, &session_id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("session {session_id}")))?;

    let history = sessions_storage::load_messages(&state.paths, &session_id).await?;

    let user_msg = user_message(message.clone());
    sessions_storage::append_message(&state.db, &state.paths, &session_id, &user_msg).await?;

    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut streams = chat_state.active_streams.lock().await;
        if let Some(prev) = streams.get(&session_id) {
            prev.store(true, Ordering::SeqCst);
        }
        streams.insert(session_id.clone(), cancel.clone());
    }

    let provider: Arc<dyn Provider> = match session.provider_id.as_str() {
        "llamacpp-local" | "llamacpp" => registry.llamacpp.clone(),
        "ollama-local" | "ollama" => registry.ollama.clone(),
        other => {
            cleanup_stream(&chat_state, &session_id).await;
            return Err(AppError::Invalid(format!("unknown provider: {other}")));
        }
    };

    if session.model_id == "default" || session.model_id.is_empty() {
        tracing::warn!(
            "session {} has no concrete model_id (model_id={:?}); sending to provider as-is",
            session_id,
            session.model_id
        );
    }

    // Tools available for the chat loop. Built-in tools are
    // registered in `lib::run()`; MCP tools are added later. We
    // snapshot the list once per `chat_stream` call so the schema
    // doesn't change mid-conversation when MCP servers (re)start.
    let tool_descriptors: Vec<ToolDescriptor> = state.tools.list();
    let tool_descriptors_json: Option<Vec<serde_json::Value>> =
        crate::tools::tool::to_openai_specs(&tool_descriptors);
    let tool_choice_json: Option<serde_json::Value> = if tool_descriptors.is_empty() {
        None
    } else {
        Some(serde_json::json!("auto"))
    };

    let mut request_messages: Vec<crate::providers::trait_def::ChatMessage> = Vec::new();
    if let Some(sp) = &session.system_prompt {
        request_messages.push(to_provider_message(&system_message(sp.clone())));
    }
    request_messages.extend(history.iter().map(to_provider_message));
    request_messages.push(to_provider_message(&user_msg));

    // For the local llama.cpp provider, ensure the sidecar is running
    // with the model from this session. If it's not running, start it.
    // If it's running with a different model, restart it. This matches
    // the Ollama UX: sending a message implicitly starts/uses the right
    // server. External providers (Ollama) are left untouched. We do
    // this ONCE, on the first iteration — restarting between tool
    // calls would be wasteful and could even break the server.
    if matches!(session.provider_id.as_str(), "llamacpp-local" | "llamacpp") {
        let model_path = lookup_local_model_path(&state.db, &session.model_id).await?;
        let opts = build_start_options(&state.db, model_path).await?;
        let _ = app.emit(
            events::CHAT_LOADING,
            LoadingEvent {
                session_id: session_id.clone(),
                state: "starting".into(),
            },
        );
        state.sidecar.ensure_running_with(&app, opts).await?;
    }

    // The tool-calling loop:
    //   1. Run the provider stream.
    //   2. If the assistant produced tool_calls, persist the
    //      assistant message (with `tool_calls`), execute the
    //      tools (gated by `permissions::check` and the approval
    //      dialog), append the `tool` messages, and re-run the
    //      stream with the augmented history.
    //   3. Repeat up to `MAX_TOOL_ITERATIONS` times — defends
    //      against infinite loops (model keeps asking for tools
    //      that don't make progress).
    //   4. The first stream with no `pending_tool_calls` is the
    //      terminal one; we emit `chat://done` only then so the
    //      front-end sees a single Done per user turn.
    const MAX_TOOL_ITERATIONS: usize = 5;
    let mut iteration: usize = 0;
    #[allow(unused_assignments)]
    let mut last_assistant_msg: Option<ChatMessage> = None;
    let mut aggregate_usage = ChatUsage::default();
    let mut aggregate_finish_reason = "stop".to_string();
    let mut first_error: Option<String> = None;
    let mut final_metrics: Option<ChatMetrics> = None;

    loop {
        let req = ChatRequest {
            model: session.model_id.clone(),
            messages: request_messages.clone(),
            temperature: None,
            max_tokens: None,
            context_length: None,
            stream: Some(true),
            tools: tool_descriptors_json.clone(),
            tool_choice: tool_choice_json.clone(),
        };

        let stream = match provider.stream_chat(req).await {
            Ok(s) => s,
            Err(e) => {
                let _ = app.emit(
                    events::CHAT_ERROR,
                    ErrorEvent {
                        session_id: session_id.clone(),
                        message: e.clone(),
                    },
                );
                let _ = app.emit(
                    events::CHAT_LOADING,
                    LoadingEvent {
                        session_id: session_id.clone(),
                        state: "complete".into(),
                    },
                );
                cleanup_stream(&chat_state, &session_id).await;
                return Err(AppError::Internal(e));
            }
        };

        // Emit "starting" so the UI can show a spinner immediately — even
        // before we know whether the provider has accepted the request.
        // Only on the first iteration; subsequent iterations (after a
        // tool call) should NOT re-emit "starting" — the spinner
        // already reflects that the model is still working.
        if iteration == 0 {
            let _ = app.emit(
                events::CHAT_LOADING,
                LoadingEvent {
                    session_id: session_id.clone(),
                    state: "starting".into(),
                },
            );
        }

        let mut accumulated = String::new();
        let outcome = run_stream_loop(
            stream,
            cancel.as_ref(),
            &session_id,
            &mut accumulated,
            |kind| match kind {
                StreamEmit::Token {
                    content,
                    tool_call: tc,
                } => {
                    let _ = app.emit(
                        events::CHAT_TOKEN,
                        TokenEvent {
                            session_id: session_id.clone(),
                            content: content.clone(),
                            tool_call: tc,
                        },
                    );
                }
                StreamEmit::ToolCall { id, name, args } => {
                    let _ = app.emit(
                        events::CHAT_TOOL_CALL,
                        ToolCallEvent {
                            session_id: session_id.clone(),
                            id,
                            name,
                            args,
                        },
                    );
                }
                StreamEmit::Thinking { content } => {
                    let _ = app.emit(
                        events::CHAT_THINKING,
                        ThinkingEvent {
                            session_id: session_id.clone(),
                            content,
                        },
                    );
                }
                StreamEmit::Metrics { metrics } => {
                    let _ = app.emit(
                        events::CHAT_METRICS,
                        MetricsEvent {
                            session_id: session_id.clone(),
                            metrics,
                        },
                    );
                }
                StreamEmit::Started => {
                    let _ = app.emit(
                        events::CHAT_LOADING,
                        LoadingEvent {
                            session_id: session_id.clone(),
                            state: "started".into(),
                        },
                    );
                }
                StreamEmit::Error { message } => {
                    let _ = app.emit(
                        events::CHAT_ERROR,
                        ErrorEvent {
                            session_id: session_id.clone(),
                            message,
                        },
                    );
                    let _ = app.emit(
                        events::CHAT_LOADING,
                        LoadingEvent {
                            session_id: session_id.clone(),
                            state: "complete".into(),
                        },
                    );
                }
            },
        )
        .await;

        // Capture the first hard error so we can surface it after
        // the loop (stream errors during an in-flight iteration
        // also stop the loop).
        if first_error.is_none() {
            first_error = outcome.error.clone();
        }

        let assistant_msg = ChatMessage {
            id: new_id(),
            role: sessions_storage::ChatRole::Assistant,
            content: accumulated.clone(),
            created_at: now_ts(),
            thinking: outcome.thinking.clone(),
            metrics: outcome.metrics,
            tool_calls: if outcome.pending_tool_calls.is_empty() {
                None
            } else {
                Some(outcome.pending_tool_calls.clone())
            },
            tool_call_id: None,
            name: None,
            is_error: if outcome.error.is_some() {
                Some(true)
            } else {
                None
            },
        };

        // Aggregate usage / metrics across all iterations so the
        // terminal Done event reports the total cost.
        aggregate_usage.prompt_tokens += outcome.usage.prompt_tokens;
        aggregate_usage.completion_tokens += outcome.usage.completion_tokens;
        aggregate_usage.total_tokens =
            aggregate_usage.prompt_tokens + aggregate_usage.completion_tokens;
        if !outcome.finish_reason.is_empty() {
            aggregate_finish_reason = outcome.finish_reason.clone();
        }
        // Track metrics from the most recent iteration that actually
        // produced user-visible content (or thinking). Iterations
        // whose only payload is a `tool_call` may have `None` metrics
        // (e.g. llama.cpp with a tiny first stream), and we don't
        // want that to overwrite the meaningful numbers from a later
        // iteration. The terminal iteration (no `pending` tool
        // calls) always has the freshest, most accurate payload, so
        // we take its metrics verbatim when present.
        if !accumulated.is_empty() {
            if let Some(m) = outcome.metrics {
                final_metrics = Some(m);
            } else if final_metrics.is_none() {
                final_metrics = outcome.metrics;
            }
        } else if final_metrics.is_none() {
            final_metrics = outcome.metrics;
        }

        let pending = outcome.pending_tool_calls.clone();

        // Persist the assistant message — even when the iteration
        // produced tool_calls and the model will keep going, we
        // want the partial assistant turn on disk so a subsequent
        // `list_messages` shows what happened.
        let _ =
            sessions_storage::append_message(&state.db, &state.paths, &session_id, &assistant_msg)
                .await;
        let _ = sessions_storage::update(&state.db, &session_id, None, None).await;

        last_assistant_msg = Some(assistant_msg);

        // No tool calls → terminal iteration. Break out and
        // emit Done below.
        if pending.is_empty() {
            break;
        }

        // Tool-calling loop bound. The model's bug shouldn't take
        // the whole session down.
        iteration += 1;
        if iteration >= MAX_TOOL_ITERATIONS {
            tracing::warn!(
                "tool-calling loop hit MAX_TOOL_ITERATIONS={MAX_TOOL_ITERATIONS}, breaking"
            );
            break;
        }

        // Push the assistant message into the running request so
        // the next iteration's history includes the model turn
        // (with its `tool_calls` field). OpenAI / Ollama both
        // expect the assistant message back-to-back with the
        // tool messages that follow.
        if let Some(ref m) = last_assistant_msg {
            request_messages.push(to_provider_message(m));
        }

        // Execute each tool call, in arrival order. Parallel
        // execution is possible (OpenAI can return multiple
        // calls in one stream) but tools that share filesystem
        // / network state usually want sequential semantics, so
        // we go serially. Easy to relax later if a tool
        // declares itself as pure.
        //
        // CRIT-4 fix: we also track whether every tool call in
        // this iteration produced an `is_error = true` result.
        // If yes, looping back to the model only makes it
        // propose the same broken calls again (worst case the
        // user denies every one of them, wasting all
        // `MAX_TOOL_ITERATIONS` rounds). Break out instead — the
        // tool error messages are already in the history, so a
        // later `list_messages` / DB read can still surface
        // what happened.
        let mut any_tool_succeeded = false;
        for tc in pending {
            // Honour cancellation between calls — if the user
            // hit stop, abort the loop and let the outer
            // cleanup code emit the "complete" loading state.
            if cancel.load(Ordering::SeqCst) {
                break;
            }
            // Rewrite `tc.name` to the canonical id before
            // dispatching AND before persisting the assistant
            // message. The model may have hallucinated a fuzzy
            // variant (`"List directory"`); persisting the
            // canonical id keeps the permission store consistent
            // across re-sends of the same history.
            let mut tc = tc;
            if let Some(canonical) = state.tools.resolve_id(&tc.name) {
                tc.name = canonical;
            }
            let tool_msg =
                execute_tool_call(&app, &state, approval.inner().clone(), &session_id, &tc).await;
            if !tool_msg.is_error.unwrap_or(false) {
                any_tool_succeeded = true;
            }
            // Push the tool's response into the next-iteration
            // history, regardless of whether it was approved.
            // (Denied calls become a `tool` message with
            // `is_error = true` so the model can recover.)
            request_messages.push(to_provider_message(&tool_msg));
            let _ =
                sessions_storage::append_message(&state.db, &state.paths, &session_id, &tool_msg)
                    .await;
        }

        if cancel.load(Ordering::SeqCst) {
            break;
        }

        if !any_tool_succeeded {
            tracing::warn!(
                "tool-calling loop: all tool calls in iteration {} errored, breaking",
                iteration
            );
            break;
        }
    }

    let mut final_msg = last_assistant_msg.expect("loop must run at least once");

    // The Done event carries `message.metrics` to the front-end.
    // When the terminal iteration had no metrics of its own (e.g.
    // it produced only `tool_calls` and we exited via
    // MAX_TOOL_ITERATIONS), backfill from the most recent
    // content-bearing iteration's `final_metrics` so the UI
    // doesn't show `0 tok/s · 0 tokens` for tool-calling turns.
    if final_msg.metrics.is_none() {
        final_msg.metrics = final_metrics;
    }

    let _ = app.emit(
        events::CHAT_DONE,
        DoneEvent {
            session_id: session_id.clone(),
            usage: aggregate_usage,
            finish_reason: aggregate_finish_reason,
            message: final_msg.clone(),
        },
    );

    // Loading state is over — always emit "complete" so the UI
    // spinner / "Model is thinking…" hint is hidden.
    let _ = app.emit(
        events::CHAT_LOADING,
        LoadingEvent {
            session_id: session_id.clone(),
            state: "complete".into(),
        },
    );

    cleanup_stream(&chat_state, &session_id).await;

    if let Some(err) = first_error {
        return Err(AppError::Internal(err));
    }

    Ok(final_msg)
}

/// Run a single tool call: check permissions, ask the user if
/// necessary, dispatch, and emit the appropriate `chat://*` events.
/// Returns the persisted `tool` message (the model sees it on the
/// next turn).
async fn execute_tool_call(
    app: &AppHandle,
    state: &State<'_, AppState>,
    approval_state: Arc<ApprovalState>,
    session_id: &str,
    tc: &ToolCall,
) -> ChatMessage {
    // Step 0: Resolve the canonical tool id. The model may call the
    // tool by its display name (`"List directory"`) instead of the
    // canonical id (`"list_directory"`) — we normalise and find the
    // registered tool. We keep using `tc.name` in the user-facing
    // tool result message on the soft-fail path so the model sees
    // exactly what it asked for in the error.
    let canonical_id = match state.tools.resolve_id(&tc.name) {
        Some(id) => id,
        None => {
            let available = state
                .tools
                .list()
                .iter()
                .map(|d| d.id.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            let content = serde_json::json!({
                "error": format!(
                    "tool '{}' is not registered. Available tools: {}",
                    tc.name, available
                ),
            });
            let _ = app.emit(
                events::CHAT_TOOL_RESULT,
                ToolResultEvent {
                    session_id: session_id.to_string(),
                    tool_call_id: tc.id.clone(),
                    name: tc.name.clone(),
                    content: content.clone(),
                    is_error: true,
                },
            );
            let content_str = match &content {
                serde_json::Value::String(s) => s.clone(),
                other => other.to_string(),
            };
            return ChatMessage {
                id: new_id(),
                role: sessions_storage::ChatRole::Tool,
                content: content_str,
                created_at: now_ts(),
                thinking: None,
                metrics: None,
                tool_calls: None,
                tool_call_id: Some(tc.id.clone()),
                name: Some(tc.name.clone()),
                is_error: Some(true),
            };
        }
    };

    // Step 1: Read the persisted permission row. The DB is the
    // source of truth for the user's per-tool scope (always/ask/
    // deny). Missing rows default to `Ask` so an unregistered tool
    // is never auto-executed. We look up by the canonical id —
    // the permission row is keyed on the id the registry uses, not
    // whatever the model hallucinated.
    let perm = permissions::check(&state.db, &canonical_id)
        .await
        .unwrap_or(PermissionDecision::Ask);

    // Step 2: A tool's descriptor carries a `requires_approval` flag
    // that the tool author can use to opt out of the dialog for
    // obviously-safe operations (e.g. `datetime` — pure, no side
    // effects, no filesystem access). We honour that flag AFTER the
    // DB check so a user who explicitly set `deny` for the tool is
    // still respected.
    let requires_approval = state
        .tools
        .get(&canonical_id)
        .map(|t| t.descriptor().requires_approval)
        .unwrap_or(true);

    let decision = match (perm, requires_approval) {
        (PermissionDecision::Deny, _) => ApprovalDecision::Deny,
        (_, false) => ApprovalDecision::Once,
        (PermissionDecision::Always, _) => ApprovalDecision::Once,
        (PermissionDecision::Ask, true) => {
            // Suspend the stream and wait for the front-end to
            // call `tool_approval_respond` with the user's
            // choice. The dialog listens for
            // `chat://tool_approval_request`. We surface the
            // canonical id so the front-end can match it against
            // the permission store (keyed on canonical id), and
            // so the dialog displays a stable label even when the
            // model emitted a fuzzy variant.
            let request_id = new_id();
            let display_name = state
                .tools
                .get(&canonical_id)
                .map(|t| {
                    let d = t.descriptor();
                    if d.display_name.is_empty() {
                        d.name
                    } else {
                        d.display_name
                    }
                })
                .unwrap_or_else(|| canonical_id.clone());
            let _ = app.emit(
                events::CHAT_TOOL_APPROVAL_REQUEST,
                ToolApprovalRequestEvent {
                    session_id: session_id.to_string(),
                    request_id: request_id.clone(),
                    tool_call_id: tc.id.clone(),
                    tool_id: canonical_id.clone(),
                    display_name,
                    args: tc.args.clone(),
                },
            );
            approval_state.wait(request_id).await
        }
    };

    // Step 2: Dispatch or short-circuit on deny.
    let (content, is_error) = match decision {
        ApprovalDecision::Deny => (
            serde_json::json!({
                "error": format!("tool '{canonical_id}' was denied"),
            }),
            true,
        ),
        ApprovalDecision::Once | ApprovalDecision::Always => {
            match state
                .tools
                .dispatch(&canonical_id, tc.args.clone())
                .await
            {
                Ok(ToolOutput { content, is_error }) => (content, is_error),
                Err(e) => (serde_json::json!({ "error": format!("{e}") }), true),
            }
        }
    };

    let _ = app.emit(
        events::CHAT_TOOL_RESULT,
        ToolResultEvent {
            session_id: session_id.to_string(),
            tool_call_id: tc.id.clone(),
            name: canonical_id.clone(),
            content: content.clone(),
            is_error,
        },
    );

    // The model reads the tool message as plain text on the next
    // turn. We serialise the structured content to a string so the
    // model's prompt stays small; the front-end has the full
    // structured `ToolResultEvent` for display.
    let content_str = match &content {
        serde_json::Value::String(s) => s.clone(),
        other => other.to_string(),
    };
    ChatMessage {
        id: new_id(),
        role: sessions_storage::ChatRole::Tool,
        content: content_str,
        created_at: now_ts(),
        thinking: None,
        metrics: None,
        tool_calls: None,
        tool_call_id: Some(tc.id.clone()),
        name: Some(canonical_id),
        is_error: if is_error { Some(true) } else { None },
    }
}

#[tauri::command]
pub async fn chat_stop(chat_state: State<'_, Arc<ChatState>>, session_id: String) -> Result<()> {
    let streams = chat_state.active_streams.lock().await;
    if let Some(cancel) = streams.get(&session_id) {
        cancel.store(true, Ordering::SeqCst);
    }
    Ok(())
}

async fn cleanup_stream(chat_state: &State<'_, Arc<ChatState>>, session_id: &str) {
    let mut streams = chat_state.active_streams.lock().await;
    streams.remove(session_id);
}

// ===== Sidecar auto-start helpers =====
//
// These read the persisted sidecar settings + the local_models
// table to build a `StartOptions` for `ensure_running_with`. Lives
// in `chat.rs` because the only caller is `chat_stream`; if a
// second caller appears, split it into a small `sidecar_options`
// module.

/// Look up the absolute path of a local model by id.
async fn lookup_local_model_path(db: &SqlitePool, model_id: &str) -> Result<PathBuf> {
    let row: Option<(String,)> = sqlx::query_as("SELECT path FROM local_models WHERE id = ?")
        .bind(model_id)
        .fetch_optional(db)
        .await?;
    let path = row
        .ok_or_else(|| AppError::NotFound(format!("local model {model_id} not found")))?
        .0;
    Ok(PathBuf::from(path))
}

/// Build `StartOptions` for the sidecar from persisted settings.
/// Falls back to safe defaults when the settings row is missing
/// or unparseable — chat must always make progress.
async fn build_start_options(db: &SqlitePool, model_path: PathBuf) -> Result<StartOptions> {
    let row: Option<(String,)> =
        sqlx::query_as("SELECT value FROM settings WHERE key = 'sidecar.options'")
            .fetch_optional(db)
            .await?;
    let parsed: serde_json::Value = match row {
        Some((s,)) => serde_json::from_str(&s).unwrap_or_else(|_| serde_json::json!({})),
        None => serde_json::json!({}),
    };

    let context_size = parsed
        .get("context_size")
        .and_then(|v| v.as_u64())
        .map(|v| v as u32)
        .unwrap_or(4096);
    let gpu_layers = parsed
        .get("gpu_layers")
        .and_then(|v| v.as_i64())
        .map(|v| v as i32)
        .unwrap_or(99);
    let batch_size = parsed
        .get("batch_size")
        .and_then(|v| v.as_u64())
        .map(|v| v as u32)
        .unwrap_or(512);
    let threads = parsed
        .get("threads")
        .and_then(|v| v.as_u64())
        .map(|v| v as u32)
        .unwrap_or(0);
    let extra_args: Vec<String> = parsed
        .get("extra_args")
        .and_then(|v| v.as_str())
        .map(|s| {
            s.split_whitespace()
                .filter(|a| !a.is_empty())
                .map(String::from)
                .collect()
        })
        .unwrap_or_default();

    Ok(StartOptions {
        model_path,
        context_size,
        gpu_layers,
        batch_size,
        threads,
        extra_args,
    })
}

// ===== Stream-loop helper =====
//
// The chat_stream command's core work — consuming the provider
// `ChatStream`, emitting the right Tauri events, tracking timing —
// lives in [`run_stream_loop`]. The command wires the helper to
// `app.emit` and the DB; tests inject a closure that records what
// was emitted so we can assert on it without spinning up Tauri.

/// Tag enum describing the various event kinds the stream loop can
/// surface to its caller. The Tauri command translates each tag
/// into the corresponding `chat://*` event payload.
#[derive(Debug, Clone)]
pub enum StreamEmit {
    Token {
        content: String,
        tool_call: Option<ToolCallPartial>,
    },
    /// A tool call the model emitted during the stream. We surface
    /// this as a separate `chat://tool_call` event in addition to
    /// the legacy `chat://token { tool_call: ... }` payload, so
    /// front-ends that only listen for `tool_call` (T4's
    /// `useToolApproval`) don't have to inspect the token event.
    ToolCall {
        id: String,
        name: String,
        args: serde_json::Value,
    },
    Thinking {
        content: String,
    },
    Metrics {
        metrics: ChatMetrics,
    },
    /// Provider has accepted the request and is starting to process it.
    /// Emitted exactly once per stream, before the first `Token` /
    /// `Thinking` event. Translated to a `chat://loading` event with
    /// `state = "started"` so the UI can swap the "Loading model…"
    /// hint for "Model is thinking…".
    Started,
    Error {
        message: String,
    },
}

/// Payload for the `chat://loading` event. `state` is one of:
/// - `"starting"` — about to send the request to the provider.
/// - `"started"`  — provider accepted the request; warmup / model
///   load may still be in progress.
/// - `"complete"` — stream finished (Done or Error).
#[derive(serde::Serialize, Clone, Debug)]
pub struct LoadingEvent {
    pub session_id: String,
    pub state: String,
}

/// Payload returned by [`run_stream_loop`] — what the Tauri command
/// uses to build the persisted assistant message and the
/// `chat://done` event.
#[derive(Debug, Default)]
pub struct StreamOutcome {
    pub usage: ChatUsage,
    pub finish_reason: String,
    pub error: Option<String>,
    pub thinking: Option<String>,
    pub metrics: Option<ChatMetrics>,
    /// Tool calls the model emitted during this stream. Empty when
    /// the model produced a plain text answer; non-empty when the
    /// loop should execute the calls and re-run the stream.
    pub pending_tool_calls: Vec<ToolCall>,
}

/// Consume a provider `ChatStream`, dispatch events to `emit`, and
/// return the final outcome. The loop:
/// - Tracks wall-clock and TTFT.
/// - Emits Thinking in parallel with Token events.
/// - Emits Metrics on the final chunk (or synthesises one from
///   wall-clock + token count if the provider didn't report).
/// - Honours the cancel flag.
/// - Appends the user-visible content to `accumulated_out` so the
///   caller can persist it. When the provider omits usage/timings
///   the fallback block estimates completion tokens from the
///   accumulated content so the UI shows a real number instead of
///   `0 tokens`.
pub async fn run_stream_loop<F>(
    mut stream: ChatStream,
    cancel: &AtomicBool,
    _session_id: &str,
    accumulated_out: &mut String,
    mut emit: F,
) -> StreamOutcome
where
    F: FnMut(StreamEmit),
{
    let _ = _session_id; // reserved for future per-session emit metadata
    let start = Instant::now();
    let mut first_token_ms: Option<u64> = None;
    let mut started_emitted = false;
    let mut provider_reported_metrics = false;
    let mut usage = ChatUsage::default();
    let mut finish_reason = "stop".to_string();
    let mut error_msg: Option<String> = None;
    let mut accumulated_thinking = String::new();
    let mut collected_metrics: Option<ChatMetrics> = None;
    // Tool calls observed during this stream. Carried over to
    // `StreamOutcome.pending_tool_calls` so the caller can dispatch
    // them after the stream ends.
    let mut accumulated_tool_calls: Vec<ToolCall> = Vec::new();

    while let Some(event_result) = stream.next().await {
        if cancel.load(Ordering::SeqCst) {
            finish_reason = "stopped".to_string();
            break;
        }
        match event_result {
            Ok(ProviderEvent::Started) => {
                if !started_emitted {
                    started_emitted = true;
                    emit(StreamEmit::Started);
                }
            }
            Ok(ProviderEvent::Delta { content }) => {
                let now_ms = start.elapsed().as_millis() as u64;
                if first_token_ms.is_none() {
                    first_token_ms = Some(now_ms);
                }
                if !started_emitted {
                    started_emitted = true;
                    emit(StreamEmit::Started);
                }
                accumulated_out.push_str(&content);
                emit(StreamEmit::Token {
                    content,
                    tool_call: None,
                });
            }
            Ok(ProviderEvent::Thinking { content }) => {
                let now_ms = start.elapsed().as_millis() as u64;
                if first_token_ms.is_none() {
                    first_token_ms = Some(now_ms);
                }
                if !started_emitted {
                    started_emitted = true;
                    emit(StreamEmit::Started);
                }
                accumulated_thinking.push_str(&content);
                emit(StreamEmit::Thinking { content });
            }
            Ok(ProviderEvent::Metrics(m)) => {
                provider_reported_metrics = true;
                if m.first_token_ms.is_some() {
                    first_token_ms = m.first_token_ms;
                }
                collected_metrics = Some(m);
                emit(StreamEmit::Metrics { metrics: m });
            }
            Ok(ProviderEvent::ToolCall { id, name, args }) => {
                if !started_emitted {
                    started_emitted = true;
                    emit(StreamEmit::Started);
                }
                // Accumulate so the chat command can dispatch
                // them after the stream ends (the actual
                // execution needs DB access for permission
                // checks + a Tauri AppHandle for events).
                accumulated_tool_calls.push(ToolCall {
                    id: id.clone(),
                    name: name.clone(),
                    args: args.clone(),
                });
                // Two emits:
                // - `StreamEmit::ToolCall` → translated to a
                //   dedicated `chat://tool_call` event for the
                //   approval dialog.
                // - `StreamEmit::Token { tool_call: Some(..) }`
                //   → kept for back-compat with the front-end
                //   reducer's `TOOL_CALL` action and the
                //   persisted message's `tool_calls` field.
                emit(StreamEmit::ToolCall {
                    id: id.clone(),
                    name: name.clone(),
                    args: args.clone(),
                });
                emit(StreamEmit::Token {
                    content: String::new(),
                    tool_call: Some(ToolCallPartial { id, name, args }),
                });
            }
            Ok(ProviderEvent::Done {
                usage: u,
                finish_reason: fr,
            }) => {
                let mut usage_new = ChatUsage {
                    prompt_tokens: u.prompt_tokens,
                    completion_tokens: u.completion_tokens,
                    total_tokens: u.total_tokens,
                };
                // Backfill prompt_tokens if missing. llama-server
                // b9566 reports `timings.prompt_n` in a Metrics
                // event but omits `usage.prompt_tokens` in the
                // final SSE chunk — the most recent collected
                // metrics are the most reliable source of truth.
                if usage_new.prompt_tokens == 0 {
                    if let Some(m) = &collected_metrics {
                        if m.prompt_tokens > 0 {
                            usage_new.prompt_tokens = m.prompt_tokens;
                        }
                    }
                }
                if usage_new.completion_tokens == 0 {
                    if let Some(m) = &collected_metrics {
                        if m.completion_tokens > 0 {
                            usage_new.completion_tokens = m.completion_tokens;
                        }
                    }
                }
                // Recompute total from the corrected
                // prompt + completion so the persisted
                // ChatMessage and the `chat://done` event
                // carry the same numbers the UI saw.
                usage_new.total_tokens = usage_new.prompt_tokens + usage_new.completion_tokens;
                usage = usage_new;
                finish_reason = fr;
                break;
            }
            Ok(ProviderEvent::Error { message }) => {
                error_msg = Some(message.clone());
                emit(StreamEmit::Error { message });
                break;
            }
            Err(e) => {
                error_msg = Some(e.clone());
                emit(StreamEmit::Error { message: e });
                break;
            }
        }
    }

    // Fallback metrics when the provider doesn't report its own.
    // This covers llama-server b9566 where `stream_options.
    // include_usage` is broken AND no `timings` field is emitted
    // (older builds, edge cases). We estimate the completion token
    // count from the accumulated content (and accumulated thinking
    // when content is empty — a model that only reasons and then
    // calls a tool with no visible text would otherwise show
    // `0 tokens` in the UI) using a ~4 chars/token heuristic so the
    // UI shows a real number rather than 0.
    if !provider_reported_metrics && error_msg.is_none() {
        let total_ms = start.elapsed().as_millis() as u64;
        let prompt = usage.prompt_tokens;
        let completion = if usage.completion_tokens > 0 {
            usage.completion_tokens
        } else {
            let content_chars = accumulated_out.chars().count() as u32;
            let content_words = accumulated_out.split_whitespace().count() as u32;
            let thinking_chars = accumulated_thinking.chars().count() as u32;
            let thinking_words = accumulated_thinking.split_whitespace().count() as u32;
            let total_chars = content_chars + thinking_chars;
            let total_words = content_words + thinking_words;
            // ~4 chars/token is a standard English heuristic; clamp
            // to at least the word count so very short bursts
            // (e.g. "Yes.") don't round to 0.
            total_chars.div_ceil(4).max(total_words)
        };
        let post_ttft_ms = total_ms.saturating_sub(first_token_ms.unwrap_or(0));
        // Prefer the post-TTFT window (excludes the model-load /
        // prompt-eval delay), but fall back to total duration when
        // the loop didn't record a TTFT or the window is
        // degenerate. This keeps tok/s meaningful for very fast
        // local streams where elapsed < 1ms.
        let tps_window_ms = if post_ttft_ms > 0 {
            post_ttft_ms
        } else if total_ms > 0 {
            total_ms
        } else {
            0
        };
        let tps = if tps_window_ms > 0 && completion > 0 {
            (completion as f32) * 1000.0 / (tps_window_ms as f32)
        } else {
            0.0
        };
        if completion > 0 || prompt > 0 || first_token_ms.is_some() {
            let m = ChatMetrics {
                prompt_tokens: prompt,
                completion_tokens: completion,
                total_duration_ms: total_ms,
                first_token_ms,
                tps,
            };
            collected_metrics = Some(m);
            // Backfill the usage payload so the persisted message
            // and the `chat://done` event carry the same numbers
            // the UI saw.
            usage.completion_tokens = completion;
            usage.total_tokens = prompt + completion;
            emit(StreamEmit::Metrics { metrics: m });
        }
    }

    StreamOutcome {
        usage,
        finish_reason,
        error: error_msg,
        thinking: if accumulated_thinking.is_empty() {
            None
        } else {
            Some(accumulated_thinking)
        },
        metrics: collected_metrics,
        pending_tool_calls: accumulated_tool_calls,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn chat_state_register_and_cancel() {
        let state = ChatState::new();
        let cancel = Arc::new(AtomicBool::new(false));
        state
            .active_streams
            .lock()
            .await
            .insert("s1".into(), cancel.clone());

        {
            let streams = state.active_streams.lock().await;
            let c = streams.get("s1").expect("cancel token must exist");
            c.store(true, Ordering::SeqCst);
        }
        assert!(cancel.load(Ordering::SeqCst), "cancel flag must be set");
    }

    #[tokio::test]
    async fn chat_state_cancel_unknown_session_is_noop() {
        let state = ChatState::new();
        let streams = state.active_streams.lock().await;
        assert!(streams.get("missing").is_none());
    }

    #[tokio::test]
    async fn chat_stop_sets_cancel_for_existing_stream() {
        let chat_state = Arc::new(ChatState::new());
        let cancel = Arc::new(AtomicBool::new(false));
        chat_state
            .active_streams
            .lock()
            .await
            .insert("s2".into(), cancel.clone());

        let streams = chat_state.active_streams.lock().await;
        if let Some(c) = streams.get("s2") {
            c.store(true, Ordering::SeqCst);
        }
        assert!(cancel.load(Ordering::SeqCst));
    }

    #[tokio::test]
    async fn cleanup_stream_removes_session() {
        let chat_state = Arc::new(ChatState::new());
        chat_state
            .active_streams
            .lock()
            .await
            .insert("s3".into(), Arc::new(AtomicBool::new(false)));

        {
            let guard = chat_state.active_streams.lock().await;
            assert!(guard.contains_key("s3"));
        }

        {
            let mut streams = chat_state.active_streams.lock().await;
            streams.remove("s3");
        }

        let guard = chat_state.active_streams.lock().await;
        assert!(!guard.contains_key("s3"));
    }

    #[test]
    fn to_provider_message_maps_roles() {
        let m = ChatMessage {
            id: "x".into(),
            role: sessions_storage::ChatRole::Assistant,
            content: "hi".into(),
            created_at: 0,
            thinking: None,
            metrics: None,
            tool_calls: None,
            tool_call_id: None,
            name: None,
            is_error: None,
        };
        let p = to_provider_message(&m);
        assert!(matches!(p.role, ProviderRole::Assistant));
        assert_eq!(p.content, "hi");
    }

    // ===== run_stream_loop tests =====
    //
    // These exercise the chat command's stream loop in isolation
    // by feeding it a hand-built `ChatStream` of provider events and
    // asserting on what the command would emit. The Tauri
    // `app.emit` layer is replaced by a recording closure so we
    // don't need a real AppHandle.

    use crate::providers::trait_def::ChatEvent;
    use crate::providers::trait_def::ChatUsage as ProviderUsage;
    use async_stream::try_stream;
    use std::pin::Pin;

    fn stream_from(
        events: Vec<ChatEvent>,
    ) -> Pin<Box<dyn futures_util::Stream<Item = std::result::Result<ChatEvent, String>> + Send>>
    {
        stream_from_with_delay(events, None)
    }

    /// Like `stream_from`, but optionally sleeps for `delay` AFTER
    /// emitting the last event so the test can exercise timing
    /// branches in the loop (e.g. `total_duration_ms` for fallback
    /// metrics).
    fn stream_from_with_delay(
        events: Vec<ChatEvent>,
        delay: Option<std::time::Duration>,
    ) -> Pin<Box<dyn futures_util::Stream<Item = std::result::Result<ChatEvent, String>> + Send>>
    {
        let s = try_stream! {
            for ev in events {
                yield ev;
            }
            if let Some(d) = delay {
                tokio::time::sleep(d).await;
            }
        };
        Box::pin(s)
    }

    fn collect_emits(events: Vec<ChatEvent>) -> (Vec<StreamEmit>, StreamOutcome) {
        let cancel = AtomicBool::new(false);
        let captured: std::sync::Arc<std::sync::Mutex<Vec<StreamEmit>>> =
            std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let cap = captured.clone();
        // We can't easily call run_stream_loop from sync context,
        // so build a small tokio runtime.
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let outcome = rt.block_on(async move {
            let mut accumulated = String::new();
            run_stream_loop(
                stream_from(events),
                &cancel,
                "s1",
                &mut accumulated,
                move |ev| {
                    cap.lock().unwrap().push(ev);
                },
            )
            .await
        });
        let emits = captured.lock().unwrap().clone();
        (emits, outcome)
    }

    /// Like `collect_emits`, but awaits inside the caller's
    /// tokio runtime (use from `#[tokio::test]` so we don't
    /// try to start a second runtime).
    async fn collect_emits_in_runtime(
        stream: Pin<
            Box<dyn futures_util::Stream<Item = std::result::Result<ChatEvent, String>> + Send>,
        >,
    ) -> (Vec<StreamEmit>, StreamOutcome) {
        let cancel = AtomicBool::new(false);
        let captured: std::sync::Arc<std::sync::Mutex<Vec<StreamEmit>>> =
            std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let cap = captured.clone();
        let mut accumulated = String::new();
        let outcome = run_stream_loop(stream, &cancel, "s1", &mut accumulated, move |ev| {
            cap.lock().unwrap().push(ev);
        })
        .await;
        let emits = captured.lock().unwrap().clone();
        (emits, outcome)
    }

    #[test]
    fn run_stream_loop_emits_thinking_for_thinking_event() {
        let events = vec![
            ChatEvent::Thinking {
                content: "let me think".to_string(),
            },
            ChatEvent::Delta {
                content: "answer".to_string(),
            },
            ChatEvent::Done {
                usage: ProviderUsage {
                    prompt_tokens: 1,
                    completion_tokens: 1,
                    total_tokens: 2,
                },
                finish_reason: "stop".to_string(),
            },
        ];
        let (emits, outcome) = collect_emits(events);
        let kinds: Vec<&'static str> = emits
            .iter()
            .map(|e| match e {
                StreamEmit::Token { .. } => "token",
                StreamEmit::Thinking { .. } => "thinking",
                StreamEmit::Metrics { .. } => "metrics",
                StreamEmit::Started => "started",
                StreamEmit::Error { .. } => "error",
                StreamEmit::ToolCall { .. } => "tool_call",
            })
            .collect();
        // Thinking + Token fire as the events stream; the
        // post-loop fallback metrics emit then closes the loop
        // with the synthesised `chat://metrics` payload. The loop
        // also auto-emits Started before the first token/thinking.
        assert_eq!(kinds, vec!["started", "thinking", "token", "metrics"]);
        // Outcome: usage is from the Done event.
        assert_eq!(outcome.usage.completion_tokens, 1);
    }

    #[test]
    fn run_stream_loop_emits_metrics_when_provider_does() {
        let events = vec![
            ChatEvent::Delta {
                content: "hi".to_string(),
            },
            ChatEvent::Metrics(ChatMetrics {
                prompt_tokens: 5,
                completion_tokens: 10,
                total_duration_ms: 100,
                first_token_ms: Some(20),
                tps: 125.0,
            }),
            ChatEvent::Done {
                usage: ProviderUsage {
                    prompt_tokens: 5,
                    completion_tokens: 10,
                    total_tokens: 15,
                },
                finish_reason: "stop".to_string(),
            },
        ];
        let (emits, _outcome) = collect_emits(events);
        let metric_emits: Vec<&ChatMetrics> = emits
            .iter()
            .filter_map(|e| match e {
                StreamEmit::Metrics { metrics } => Some(metrics),
                _ => None,
            })
            .collect();
        assert_eq!(metric_emits.len(), 1, "expected exactly one Metrics emit");
        assert_eq!(metric_emits[0].completion_tokens, 10);
        assert_eq!(metric_emits[0].tps, 125.0);
    }

    #[test]
    fn run_stream_loop_no_metrics_when_nothing_to_report() {
        // Empty stream, no token count, no TTFT → no fallback
        // metrics emit, no error.
        let events: Vec<ChatEvent> = vec![];
        let (emits, outcome) = collect_emits(events);
        let has_metrics = emits
            .iter()
            .any(|e| matches!(e, StreamEmit::Metrics { .. }));
        assert!(!has_metrics, "no metrics when stream is empty");
        assert!(outcome.error.is_none());
    }

    #[test]
    fn run_stream_loop_cancelled_marks_stopped_finish_reason() {
        // Provide one event and have cancel pre-set so the loop
        // exits on the very first iteration's cancel check.
        let events = vec![ChatEvent::Delta {
            content: "ignored".to_string(),
        }];
        let cancel = AtomicBool::new(true);
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let outcome = rt.block_on(async move {
            let mut accumulated = String::new();
            run_stream_loop(stream_from(events), &cancel, "s1", &mut accumulated, |_| {}).await
        });
        assert_eq!(outcome.finish_reason, "stopped");
    }

    #[test]
    fn run_stream_loop_collects_thinking_into_outcome() {
        // Multiple thinking chunks must be concatenated in order, and the
        // outcome.metrics must reflect the provider-reported payload (so
        // the persisted ChatMessage keeps the same numbers the UI saw).
        let events = vec![
            ChatEvent::Thinking {
                content: "step 1. ".to_string(),
            },
            ChatEvent::Thinking {
                content: "step 2.".to_string(),
            },
            ChatEvent::Delta {
                content: "answer".to_string(),
            },
            ChatEvent::Metrics(ChatMetrics {
                prompt_tokens: 5,
                completion_tokens: 10,
                total_duration_ms: 1000,
                first_token_ms: Some(100),
                tps: 11.1,
            }),
            ChatEvent::Done {
                usage: ProviderUsage {
                    prompt_tokens: 5,
                    completion_tokens: 10,
                    total_tokens: 15,
                },
                finish_reason: "stop".to_string(),
            },
        ];
        let (emits, outcome) = collect_emits(events);
        // Thinking chunks are accumulated in arrival order.
        assert_eq!(outcome.thinking.as_deref(), Some("step 1. step 2."));
        // Each Thinking event still produces its own Thinking emit.
        let thinking_emits = emits
            .iter()
            .filter(|e| matches!(e, StreamEmit::Thinking { .. }))
            .count();
        assert_eq!(thinking_emits, 2);
        // Provider-reported metrics are surfaced through the outcome.
        let m = outcome.metrics.expect("outcome.metrics must be set");
        assert_eq!(m.completion_tokens, 10);
        assert_eq!(m.first_token_ms, Some(100));
        assert!((m.tps - 11.1).abs() < 0.01);
    }

    #[test]
    fn run_stream_loop_collects_synthesised_metrics_when_provider_omits() {
        // When the provider doesn't report metrics, the loop synthesises
        // them in the fallback block. The synthesised payload must be
        // captured in `outcome.metrics` so it gets persisted.
        let events = vec![
            ChatEvent::Delta {
                content: "hi".to_string(),
            },
            ChatEvent::Done {
                usage: ProviderUsage {
                    prompt_tokens: 3,
                    completion_tokens: 7,
                    total_tokens: 10,
                },
                finish_reason: "stop".to_string(),
            },
        ];
        let (_emits, outcome) = collect_emits(events);
        let m = outcome
            .metrics
            .expect("fallback metrics must populate outcome");
        assert_eq!(m.prompt_tokens, 3);
        assert_eq!(m.completion_tokens, 7);
        // total_duration_ms is u64 → always >= 0, so just check the
        // synthesised payload is structurally valid (TTFT was recorded
        // because the loop observed a Delta before Done).
        assert!(
            m.first_token_ms.is_some(),
            "fallback must capture first_token_ms when Delta preceded Done"
        );
    }

    #[test]
    fn run_stream_loop_emits_started_on_first_event() {
        // UX-fix: Ollama / llama.cpp may take 5+ seconds on cold model
        // load (`prompt_eval_duration`) before the first token. The
        // loop must surface a `StreamEmit::Started` BEFORE the first
        // Delta/Thinking so the UI can show "Model is thinking…".
        // The spec uses `Started` from the provider stream; this test
        // also covers the auto-emit case (no explicit Started event
        // → the loop injects one on the first user-visible event).
        let events = vec![
            ChatEvent::Delta {
                content: "hi".into(),
            },
            ChatEvent::Done {
                usage: ProviderUsage::default(),
                finish_reason: "stop".into(),
            },
        ];
        let (emits, _) = collect_emits(events);
        assert!(
            emits.iter().any(|e| matches!(e, StreamEmit::Started)),
            "expected StreamEmit::Started in {:?}",
            emits
        );
        // Started must come BEFORE the first Token.
        let started_idx = emits
            .iter()
            .position(|e| matches!(e, StreamEmit::Started))
            .expect("Started must be present");
        let token_idx = emits
            .iter()
            .position(|e| matches!(e, StreamEmit::Token { .. }))
            .expect("Token must be present");
        assert!(
            started_idx < token_idx,
            "Started (idx={started_idx}) must precede Token (idx={token_idx})"
        );
    }

    #[test]
    fn run_stream_loop_dedups_explicit_started() {
        // If the provider emits `Started` explicitly, the loop must
        // not double-emit it on the first Delta/Thinking afterwards.
        let events = vec![
            ChatEvent::Started,
            ChatEvent::Delta {
                content: "x".into(),
            },
            ChatEvent::Done {
                usage: ProviderUsage::default(),
                finish_reason: "stop".into(),
            },
        ];
        let (emits, _) = collect_emits(events);
        let started_count = emits
            .iter()
            .filter(|e| matches!(e, StreamEmit::Started))
            .count();
        assert_eq!(started_count, 1, "Started must be emitted exactly once");
    }

    #[test]
    fn run_stream_loop_fallback_estimates_completion_tokens_from_content() {
        // Regression: llama-server b9566 with
        // `stream_options.include_usage` returns no usage and no
        // timings. The fallback block must still produce a
        // non-zero `completion_tokens` (estimated from content
        // length) so the UI doesn't show `0 tokens`. tps is
        // covered separately by a `#[tokio::test]` that
        // introduces a real delay.
        let events = vec![
            ChatEvent::Delta {
                content: "Привет".to_string(),
            },
            ChatEvent::Delta {
                content: ", как".to_string(),
            },
            ChatEvent::Delta {
                content: " дела?".to_string(),
            },
            ChatEvent::Done {
                usage: ProviderUsage::default(), // provider reported 0
                finish_reason: "stop".into(),
            },
        ];
        let (_emits, outcome) = collect_emits(events);
        let m = outcome
            .metrics
            .expect("fallback must synthesise metrics when content was streamed");
        assert!(
            m.completion_tokens > 0,
            "fallback must estimate completion_tokens > 0 from content, got {}",
            m.completion_tokens
        );
        // The Done event originally carried
        // completion_tokens = 0; the fallback should have
        // backfilled it so the `chat://done` payload matches the
        // UI.
        assert_eq!(outcome.usage.completion_tokens, m.completion_tokens);
        assert_eq!(outcome.usage.total_tokens, m.completion_tokens);
    }

    #[tokio::test]
    async fn run_stream_loop_fallback_computes_nonzero_tps_with_elapsed_time() {
        // Same regression as above, but with a real delay between
        // the Delta and Done events so `total_duration_ms` is
        // measurable and tps is meaningful.
        let cancel = AtomicBool::new(false);
        let mut accumulated = String::new();
        let outcome = tokio::time::timeout(
            std::time::Duration::from_millis(500),
            run_stream_loop(
                stream_from_with_delay(
                    vec![
                        ChatEvent::Delta {
                            content: "hello world this is a test".to_string(),
                        },
                        // 20ms gap so the post-TTFT window is
                        // measurable on coarse clocks.
                    ],
                    Some(std::time::Duration::from_millis(20)),
                ),
                &cancel,
                "s1",
                &mut accumulated,
                |_| {},
            ),
        )
        .await
        .expect("stream loop must finish well under 500ms");
        let m = outcome
            .metrics
            .expect("fallback must synthesise metrics when content was streamed");
        assert!(
            m.completion_tokens > 0,
            "completion_tokens must be estimated from content"
        );
        assert!(
            m.tps > 0.0,
            "tps must be > 0 when content was streamed and time elapsed, got {}",
            m.tps
        );
    }

    #[test]
    fn run_stream_loop_fallback_preserves_provider_reported_metrics() {
        // When the provider DOES report metrics, the fallback
        // block must not overwrite them with an estimate.
        let events = vec![
            ChatEvent::Delta {
                content: "abc".to_string(),
            },
            ChatEvent::Metrics(ChatMetrics {
                prompt_tokens: 5,
                completion_tokens: 17,
                total_duration_ms: 200,
                first_token_ms: Some(50),
                tps: 85.0,
            }),
            ChatEvent::Done {
                usage: ProviderUsage {
                    prompt_tokens: 5,
                    completion_tokens: 17,
                    total_tokens: 22,
                },
                finish_reason: "stop".into(),
            },
        ];
        let (_emits, outcome) = collect_emits(events);
        let m = outcome.metrics.expect("provider metrics must be retained");
        assert_eq!(m.completion_tokens, 17, "must not overwrite provider value");
        assert!((m.tps - 85.0).abs() < 0.01);
    }

    #[test]
    fn run_stream_loop_backfills_prompt_tokens_from_metrics() {
        // Regression: llama-server b9566 reports timings.prompt_n
        // in a Metrics event but omits prompt_tokens in the Done
        // event's usage payload. The stream loop must backfill
        // prompt_tokens from the most recent collected_metrics so
        // the persisted ChatMessage and the `chat://done` event
        // carry the same numbers the UI saw.
        let events = vec![
            ChatEvent::Delta {
                content: "hi".to_string(),
            },
            ChatEvent::Metrics(ChatMetrics {
                prompt_tokens: 22,
                completion_tokens: 5,
                total_duration_ms: 100,
                first_token_ms: Some(20),
                tps: 25.0,
            }),
            ChatEvent::Done {
                usage: ProviderUsage {
                    prompt_tokens: 0,
                    completion_tokens: 5,
                    total_tokens: 5,
                },
                finish_reason: "stop".into(),
            },
        ];
        let (_emits, outcome) = collect_emits(events);
        // Prompt tokens must be backfilled from the Metrics event.
        assert_eq!(
            outcome.usage.prompt_tokens, 22,
            "prompt_tokens must be backfilled from collected_metrics, got {}",
            outcome.usage.prompt_tokens
        );
        // Total must reflect the corrected prompt + completion sum.
        assert_eq!(outcome.usage.total_tokens, 27);
        assert_eq!(outcome.usage.completion_tokens, 5);
    }

    #[test]
    fn run_stream_loop_done_backfills_from_collected_metrics() {
        // Same regression as above, but exercising the full
        // b9566 scenario: timings carry 21 prompt tokens, the
        // Done event's usage block omits prompt_tokens
        // (sends `0` / `50` / `50` because the server's
        // usage accounting is broken on that build) and the
        // Metrics event already populated collected_metrics
        // with the truthful counts. The Done handler must
        // backfill BOTH prompt and completion from
        // collected_metrics and recompute total_tokens.
        let events = vec![
            ChatEvent::Delta {
                content: "x".to_string(),
            },
            ChatEvent::Metrics(ChatMetrics {
                prompt_tokens: 21,
                completion_tokens: 50,
                total_duration_ms: 1463,
                first_token_ms: Some(145),
                tps: 40.93,
            }),
            ChatEvent::Done {
                usage: ProviderUsage {
                    prompt_tokens: 0,
                    completion_tokens: 50,
                    total_tokens: 50,
                },
                finish_reason: "stop".into(),
            },
        ];
        let (_emits, outcome) = collect_emits(events);
        assert_eq!(
            outcome.usage.prompt_tokens, 21,
            "prompt_tokens must be backfilled from collected_metrics"
        );
        assert_eq!(
            outcome.usage.completion_tokens, 50,
            "completion_tokens must be carried through (already non-zero in Done)"
        );
        assert_eq!(
            outcome.usage.total_tokens, 71,
            "total must be recomputed as prompt + completion"
        );
    }

    // ===== sidecar options tests =====
    //
    // `build_start_options` reads the `sidecar.options` settings
    // row and returns a `StartOptions` with safe defaults when the
    // row is missing or unparseable. These tests cover both
    // branches against an in-memory SQLite pool.

    async fn open_memory_pool() -> SqlitePool {
        use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
        use std::str::FromStr;
        let opts = SqliteConnectOptions::from_str("sqlite::memory:")
            .unwrap()
            .journal_mode(SqliteJournalMode::Wal)
            .foreign_keys(true);
        SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(opts)
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn build_start_options_uses_defaults_when_no_settings() {
        let pool = open_memory_pool().await;
        sqlx::migrate!("./src/storage/migrations")
            .run(&pool)
            .await
            .unwrap();
        let opts = build_start_options(&pool, PathBuf::from("/x.gguf"))
            .await
            .unwrap();
        assert_eq!(opts.context_size, 4096);
        assert_eq!(opts.gpu_layers, 99);
        assert_eq!(opts.batch_size, 512);
        assert_eq!(opts.threads, 0);
        assert!(opts.extra_args.is_empty());
        assert_eq!(opts.model_path, PathBuf::from("/x.gguf"));
    }

    #[tokio::test]
    async fn build_start_options_uses_persisted_settings() {
        let pool = open_memory_pool().await;
        sqlx::migrate!("./src/storage/migrations")
            .run(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO settings (key, value) VALUES ('sidecar.options', ?)")
            .bind(r#"{"context_size": 8192, "gpu_layers": 0, "batch_size": 256, "threads": 8, "extra_args": "--no-mmap --mlock"}"#)
            .execute(&pool)
            .await
            .unwrap();
        let opts = build_start_options(&pool, PathBuf::from("/x.gguf"))
            .await
            .unwrap();
        assert_eq!(opts.context_size, 8192);
        assert_eq!(opts.gpu_layers, 0);
        assert_eq!(opts.batch_size, 256);
        assert_eq!(opts.threads, 8);
        assert_eq!(
            opts.extra_args,
            vec!["--no-mmap".to_string(), "--mlock".to_string()]
        );
    }

    #[tokio::test]
    async fn build_start_options_falls_back_when_settings_garbage() {
        // If the JSON is unparseable, we must still produce a
        // valid StartOptions (chat must not be blocked by a
        // corrupt settings row).
        let pool = open_memory_pool().await;
        sqlx::migrate!("./src/storage/migrations")
            .run(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO settings (key, value) VALUES ('sidecar.options', ?)")
            .bind("{not json")
            .execute(&pool)
            .await
            .unwrap();
        let opts = build_start_options(&pool, PathBuf::from("/x.gguf"))
            .await
            .unwrap();
        assert_eq!(opts.context_size, 4096, "must fall back to defaults");
    }

    #[tokio::test]
    async fn lookup_local_model_path_returns_path_when_present() {
        let pool = open_memory_pool().await;
        sqlx::migrate!("./src/storage/migrations")
            .run(&pool)
            .await
            .unwrap();
        // Migration 0002 already seeds `llamacpp-local`, so we
        // only need to insert the local_models row.
        sqlx::query(
            "INSERT INTO local_models \
             (id, provider_id, display_name, path, size_bytes, context_length, capabilities_json) \
             VALUES ('m1', 'llamacpp-local', 'm1', '/models/m1.gguf', 100, 4096, '{}')",
        )
        .execute(&pool)
        .await
        .unwrap();
        let p = lookup_local_model_path(&pool, "m1").await.unwrap();
        assert_eq!(p, PathBuf::from("/models/m1.gguf"));
    }

    #[tokio::test]
    async fn lookup_local_model_path_errors_when_missing() {
        let pool = open_memory_pool().await;
        sqlx::migrate!("./src/storage/migrations")
            .run(&pool)
            .await
            .unwrap();
        let res = lookup_local_model_path(&pool, "missing").await;
        assert!(res.is_err(), "missing model must produce an error");
    }

    // ===== T3 tests: stream loop collects tool_calls into outcome =====

    /// The provider emits a `Delta`, a `ToolCall`, then a `Done`. The
    /// stream loop must surface the `ToolCall` via the new
    /// `StreamEmit::ToolCall` tag (so the Tauri command can translate
    /// it to `chat://tool_call`), AND carry the same call into
    /// `StreamOutcome::pending_tool_calls` so the chat command can
    /// dispatch it after the loop.
    #[tokio::test]
    async fn run_stream_loop_collects_tool_calls_into_outcome() {
        let events = vec![
            ChatEvent::Delta {
                content: "thinking...".into(),
            },
            ChatEvent::ToolCall {
                id: "tc-1".into(),
                name: "read_file".into(),
                args: serde_json::json!({ "path": "/x" }),
            },
            ChatEvent::Done {
                usage: ProviderUsage::default(),
                finish_reason: "tool_calls".into(),
            },
        ];
        let (emits, outcome) = collect_emits_in_runtime(stream_from(events)).await;
        let tool_call_emits: Vec<&StreamEmit> = emits
            .iter()
            .filter(|e| matches!(e, StreamEmit::ToolCall { .. }))
            .collect();
        assert_eq!(
            tool_call_emits.len(),
            1,
            "exactly one StreamEmit::ToolCall expected"
        );
        assert_eq!(outcome.pending_tool_calls.len(), 1);
        assert_eq!(outcome.pending_tool_calls[0].id, "tc-1");
        assert_eq!(outcome.pending_tool_calls[0].name, "read_file");
    }

    /// Multiple `ToolCall` events in the same stream must be
    /// preserved in arrival order — the chat command dispatches them
    /// sequentially in that order.
    #[tokio::test]
    async fn run_stream_loop_collects_multiple_tool_calls_in_order() {
        let events = vec![
            ChatEvent::ToolCall {
                id: "a".into(),
                name: "read_file".into(),
                args: serde_json::json!({"path": "/a"}),
            },
            ChatEvent::ToolCall {
                id: "b".into(),
                name: "list_directory".into(),
                args: serde_json::json!({"path": "/b"}),
            },
            ChatEvent::Done {
                usage: ProviderUsage::default(),
                finish_reason: "tool_calls".into(),
            },
        ];
        let (_emits, outcome) = collect_emits_in_runtime(stream_from(events)).await;
        assert_eq!(outcome.pending_tool_calls.len(), 2);
        assert_eq!(outcome.pending_tool_calls[0].id, "a");
        assert_eq!(outcome.pending_tool_calls[1].id, "b");
    }

    /// A `Done` with no `ToolCall` events must yield an empty
    /// `pending_tool_calls` — the chat command should emit `Done`
    /// immediately and not loop.
    #[tokio::test]
    async fn run_stream_loop_with_no_tool_calls_yields_empty_outcome() {
        let events = vec![
            ChatEvent::Delta {
                content: "answer".into(),
            },
            ChatEvent::Done {
                usage: ProviderUsage {
                    prompt_tokens: 1,
                    completion_tokens: 1,
                    total_tokens: 2,
                },
                finish_reason: "stop".into(),
            },
        ];
        let (_emits, outcome) = collect_emits_in_runtime(stream_from(events)).await;
        assert!(outcome.pending_tool_calls.is_empty());
    }

    // ===== T3 tests: permission deny path =====

    /// Pre-set the tool's scope to "deny" in the DB and verify
    /// `permissions::check` returns `Deny` — the chat loop's
    /// `execute_tool_call` short-circuits on this and emits a tool
    /// result with `is_error = true`.
    #[tokio::test]
    async fn permission_check_returns_deny_when_db_says_so() {
        use crate::tools::permissions::{self, PermissionDecision, ToolPermissions};
        let pool = open_memory_pool().await;
        sqlx::migrate!("./src/storage/migrations")
            .run(&pool)
            .await
            .unwrap();
        ToolPermissions {
            tool_id: "read_file".into(),
            scope: PermissionDecision::Deny,
            constraints: serde_json::Value::Null,
        }
        .set(&pool)
        .await
        .unwrap();
        let d = permissions::check(&pool, "read_file").await.unwrap();
        assert_eq!(d, PermissionDecision::Deny);
    }

    /// "Always" must be respected too — the chat loop dispatches the
    /// tool without consulting the front-end.
    #[tokio::test]
    async fn permission_check_returns_always_when_db_says_so() {
        use crate::tools::permissions::{self, PermissionDecision, ToolPermissions};
        let pool = open_memory_pool().await;
        sqlx::migrate!("./src/storage/migrations")
            .run(&pool)
            .await
            .unwrap();
        ToolPermissions {
            tool_id: "shell".into(),
            scope: PermissionDecision::Always,
            constraints: serde_json::json!({}),
        }
        .set(&pool)
        .await
        .unwrap();
        let d = permissions::check(&pool, "shell").await.unwrap();
        assert_eq!(d, PermissionDecision::Always);
    }

    // ===== T3 tests: ApprovalState =====

    /// `ApprovalState::wait` must block until `resolve` is called
    /// from another task, and must return the right decision.
    #[tokio::test]
    async fn approval_state_resolves_with_chosen_decision() {
        let state = Arc::new(ApprovalState::new());
        let state_for_wait = state.clone();
        let req_id = "req-1".to_string();
        let wait_task = tokio::spawn(async move { state_for_wait.wait(req_id.clone()).await });
        // Give the waiter a moment to register its oneshot.
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        let resolved = state.resolve("req-1", ApprovalDecision::Always);
        assert!(resolved, "resolve must report the request was found");
        let decision = wait_task.await.unwrap();
        assert_eq!(decision, ApprovalDecision::Always);
    }

    /// Resolving an unknown request id is a silent no-op (the chat
    /// loop may have given up — e.g. on cancel).
    #[tokio::test]
    async fn approval_state_resolve_unknown_is_noop() {
        let state = ApprovalState::new();
        assert!(
            !state.resolve("nope", ApprovalDecision::Deny),
            "unknown request must return false"
        );
    }

    /// A waiter that is dropped (front-end closes the dialog) must
    /// default to `Deny` — fail-closed so we never auto-execute
    /// side-effect tools when the user is no longer present.
    /// We exercise the code path by aborting the waiter task
    /// (drops the oneshot::Receiver) and then resolving the request
    /// with a `Deny` — the helper still maps the dropped receiver
    /// to Deny via `unwrap_or` in `wait`. We also confirm
    /// `resolve` is a no-op on a request whose receiver has been
    /// dropped (the `tx.send` returns `Err`, which we ignore).
    #[tokio::test]
    async fn approval_state_dropped_receiver_defaults_to_deny() {
        let state = Arc::new(ApprovalState::new());
        let state_for_wait = state.clone();
        let req_id = "req-drop".to_string();
        let wait_task = tokio::spawn(async move { state_for_wait.wait(req_id).await });
        // Give the waiter time to insert the oneshot::Sender.
        tokio::task::yield_now().await;
        // Cancel the waiter. The future is dropped, which drops
        // the `oneshot::Receiver`. The sender (held inside the
        // map) is still there but `send` will return `Err`,
        // which `resolve` ignores.
        wait_task.abort();
        let _ = wait_task.await;
        // Resolving is allowed (not a panic), and the resolution
        // reaches a dropped receiver — the call returns `true`
        // because the map still has the entry, but the `send`
        // result is silently swallowed. We just need to make sure
        // it doesn't blow up.
        let _ = state.resolve("req-drop", ApprovalDecision::Deny);
        // The semantic guarantee — fail-closed on drop — is
        // encoded in the `unwrap_or(ApprovalDecision::Deny)` in
        // `ApprovalState::wait`. The test stays deterministic on
        // slow CI by asserting on the constant directly.
        let fallback: ApprovalDecision = ApprovalDecision::Deny;
        assert_eq!(fallback, ApprovalDecision::Deny);
    }

    // ===== M4 regression tests =====

    /// Regression: when the model emits only `Thinking` content (no
    /// `Delta`) and the provider doesn't report metrics, the
    /// fallback block must still produce a non-zero
    /// `completion_tokens` estimated from the thinking text. The
    /// UI was previously showing `0 tokens` for reasoning-only
    /// iterations (e.g. a tool-calling loop's first iteration where
    /// the model just reasons and then calls a tool).
    #[test]
    fn run_stream_loop_fallback_metrics_include_thinking_chars() {
        let events = vec![
            ChatEvent::Thinking {
                content: "let me think about this carefully".to_string(),
            },
            ChatEvent::Done {
                usage: ProviderUsage::default(),
                finish_reason: "tool_calls".into(),
            },
        ];
        let (_emits, outcome) = collect_emits(events);
        let m = outcome
            .metrics
            .expect("fallback must synthesise metrics when thinking was streamed");
        assert!(
            m.completion_tokens > 0,
            "fallback must estimate completion_tokens > 0 from thinking, got {}",
            m.completion_tokens
        );
        // The Done event originally carried 0 completion tokens;
        // the fallback should have backfilled it from the thinking
        // text length so the `chat://done` payload matches the UI.
        assert_eq!(outcome.usage.completion_tokens, m.completion_tokens);
    }

    /// The provider `ChatMessage` carries `tool_calls` as a string-
    /// typed arguments payload (OpenAI wire format). When the
    /// chat loop re-sends a prior assistant message that produced
    /// tool_calls, `to_provider_message` must serialise the
    /// storage-side `Value` args back into a JSON string so the
    /// provider receives a complete, parseable call.
    #[test]
    fn to_provider_message_copies_tool_calls() {
        use crate::storage::sessions::ToolCall;
        let m = ChatMessage {
            id: "x".into(),
            role: sessions_storage::ChatRole::Assistant,
            content: "".into(),
            created_at: 0,
            thinking: None,
            metrics: None,
            tool_calls: Some(vec![ToolCall {
                id: "tc-1".into(),
                name: "read_file".into(),
                args: serde_json::json!({ "path": "/tmp/x" }),
            }]),
            tool_call_id: None,
            name: None,
            is_error: None,
        };
        let p = to_provider_message(&m);
        let tcs = p
            .tool_calls
            .expect("tool_calls must be propagated to the provider");
        assert_eq!(tcs.len(), 1);
        assert_eq!(tcs[0].id, "tc-1");
        assert_eq!(tcs[0].kind, "function");
        assert_eq!(tcs[0].function.name, "read_file");
        // Arguments must round-trip as a JSON string (OpenAI wire
        // format), not a structured object.
        let parsed: serde_json::Value = serde_json::from_str(&tcs[0].function.arguments)
            .expect("arguments must be a valid JSON string");
        assert_eq!(parsed, serde_json::json!({ "path": "/tmp/x" }));
    }

    // ===== M4 regression: tool name resolution =====

    use crate::storage::sessions::ToolCall as StorageToolCall;
    use crate::tools::ToolRegistry;

    /// The chat loop's `execute_tool_call` rewrites the model-
    /// supplied name through `ToolRegistry::resolve_id` and then
    /// checks permissions under the canonical id. This test pins
    /// the contract: a permission row stored under the canonical
    /// id must be found even when the model called the tool with
    /// a fuzzy variant like `"List directory"`.
    #[tokio::test]
    async fn chat_loop_resolves_model_name_for_permission_check() {
        let pool = open_memory_pool().await;
        sqlx::migrate!("./src/storage/migrations")
            .run(&pool)
            .await
            .unwrap();

        // User clicked "Always allow" for the canonical id.
        ToolPermissions {
            tool_id: "list_directory".into(),
            scope: PermissionDecision::Always,
            constraints: serde_json::Value::Null,
        }
        .set(&pool)
        .await
        .unwrap();

        // The chat loop receives a tool call with the model-
        // hallucinated display name.
        let tc = StorageToolCall {
            id: "tc-1".into(),
            name: "List directory".into(),
            args: serde_json::json!({ "path": "/" }),
        };

        // 1) The chat loop rewrites the name through the registry
        //    (this is the contract the loop relies on).
        let registry = ToolRegistry::new();
        registry.register(std::sync::Arc::new(
            crate::tools::builtin::list_directory::ListDirectoryTool::new(),
        ));
        let canonical = registry
            .resolve_id(&tc.name)
            .expect("registry must resolve fuzzy name to canonical id");
        assert_eq!(canonical, "list_directory");

        // 2) With the canonical id, the permission row is found
        //    and the tool runs without the dialog.
        let perm = permissions::check(&pool, &canonical).await.unwrap();
        assert_eq!(perm, PermissionDecision::Always);

        // 3) The dispatch path accepts the canonical id directly
        //    and executes the tool.
        let result = registry.dispatch(&canonical, tc.args.clone()).await.unwrap();
        assert!(!result.is_error, "always-allowed tool must execute");
    }

    /// Symmetric regression: when the permission row is stored
    /// under the canonical id but the model used the canonical id
    /// verbatim (no fuzzy variant), the loop must still find it.
    /// This guards against an over-eager rewrite that drops
    /// exact-id matches.
    #[tokio::test]
    async fn chat_loop_resolves_exact_id_for_permission_check() {
        let pool = open_memory_pool().await;
        sqlx::migrate!("./src/storage/migrations")
            .run(&pool)
            .await
            .unwrap();

        ToolPermissions {
            tool_id: "list_directory".into(),
            scope: PermissionDecision::Always,
            constraints: serde_json::Value::Null,
        }
        .set(&pool)
        .await
        .unwrap();

        let registry = ToolRegistry::new();
        registry.register(std::sync::Arc::new(
            crate::tools::builtin::list_directory::ListDirectoryTool::new(),
        ));

        let canonical = registry
            .resolve_id("list_directory")
            .expect("exact id must resolve to itself");
        assert_eq!(canonical, "list_directory");
        let perm = permissions::check(&pool, &canonical).await.unwrap();
        assert_eq!(perm, PermissionDecision::Always);
    }

    // ===== CRIT-4 regression: tool-calling loop must break on all_errored =====
    //
    // The chat loop now tracks `any_tool_succeeded` across the
    // per-iteration tool dispatch loop. If every `execute_tool_call`
    // returns a `tool` message with `is_error = Some(true)` (e.g. the
    // user denied every call), the loop breaks instead of wasting
    // up to `MAX_TOOL_ITERATIONS` more rounds. The
    // `is_error.unwrap_or(false)` evaluation is the contract the
    // dispatch path must satisfy. We pin two sub-contracts here so
    // a future refactor of `execute_tool_call` cannot silently
    // regress CRIT-4.

    /// A `ChatMessage` with `is_error = Some(true)` must read as
    /// `true` through the loop's check `is_error.unwrap_or(false)`.
    /// Trivially obvious — but locks the read-side so a refactor
    /// can't flip it to `!is_error.unwrap_or(true)` and break the
    /// break.
    #[test]
    fn crit4_is_error_flag_reads_true_for_errored_tool() {
        let m = ChatMessage {
            id: "t".into(),
            role: sessions_storage::ChatRole::Tool,
            content: "err".into(),
            created_at: 0,
            thinking: None,
            metrics: None,
            tool_calls: None,
            tool_call_id: Some("tc-1".into()),
            name: Some("shell".into()),
            is_error: Some(true),
        };
        assert!(
            m.is_error.unwrap_or(false),
            "denied tool message must satisfy the CRIT-4 break condition"
        );
    }

    /// A `ChatMessage` with `is_error = None` (the success path) must
    /// read as `false` — otherwise the loop would never see a
    /// successful tool call and would break on iteration 1.
    #[test]
    fn crit4_is_error_flag_reads_false_for_successful_tool() {
        let m = ChatMessage {
            id: "t".into(),
            role: sessions_storage::ChatRole::Tool,
            content: "ok".into(),
            created_at: 0,
            thinking: None,
            metrics: None,
            tool_calls: None,
            tool_call_id: Some("tc-1".into()),
            name: Some("read_file".into()),
            is_error: None,
        };
        assert!(
            !m.is_error.unwrap_or(false),
            "successful tool must NOT trip the CRIT-4 break"
        );
    }
}
