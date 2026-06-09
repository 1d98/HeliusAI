pub const APP_READY: &str = "app://ready";
pub const SETTINGS_CHANGED: &str = "settings://changed";
pub const DB_READY: &str = "db://ready";
pub const SIDECAR_STATE: &str = "sidecar://state";
pub const DOWNLOAD_PROGRESS: &str = "download://progress";
pub const LOCAL_MODELS_CHANGED: &str = "local_models://changed";
pub const SESSIONS_CHANGED: &str = "sessions://changed";

pub const CHAT_TOKEN: &str = "chat://token";
pub const CHAT_DONE: &str = "chat://done";
pub const CHAT_ERROR: &str = "chat://error";
pub const CHAT_THINKING: &str = "chat://thinking";
pub const CHAT_METRICS: &str = "chat://metrics";
/// Loading-state changes for the chat stream. Emitted so the front-end
/// can show a spinner / "Loading model…" / "Model is thinking…" hint
/// before the first token arrives (Ollama's `prompt_eval_duration` /
/// warmup can take 5+ seconds on first load).
pub const CHAT_LOADING: &str = "chat://loading";
/// Emitted once per tool call emitted by the model. The front-end
/// reducer pushes the call into `state.toolCalls` so the UI can
/// render an inline chip; execution and `chat://tool_result` happen
/// after the front-end (and the user) have had a chance to weigh in.
pub const CHAT_TOOL_CALL: &str = "chat://tool_call";
/// Emitted after a tool has been dispatched (or denied) by the chat
/// loop. `is_error` reflects the soft-failure flag in
/// `tools::ToolResult` — the model sees it on the next turn and
/// can decide to retry or report the failure to the user.
pub const CHAT_TOOL_RESULT: &str = "chat://tool_result";
/// Asks the front-end to show the approval dialog. The chat loop
/// blocks on `ApprovalState::wait(request_id)` until the front-end
/// calls `tool_approval_respond`. The dialog lives outside of the
/// main message list to avoid racing with the streaming response.
pub const CHAT_TOOL_APPROVAL_REQUEST: &str = "chat://tool_approval_request";
