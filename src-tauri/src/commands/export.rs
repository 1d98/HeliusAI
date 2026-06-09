use crate::error::{AppError, Result};
use crate::state::AppState;
use crate::storage::sessions::{self, ChatMessage, Session};
use serde::{Deserialize, Serialize};
use tauri::State;
use tauri_plugin_dialog::DialogExt;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExportFormat {
    Markdown,
    Json,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportRequest {
    pub session_id: String,
    pub format: ExportFormat,
    #[serde(default)]
    pub suggested_filename: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExportResult {
    pub path: String,
    pub bytes_written: u64,
}

#[tauri::command]
pub async fn export_session(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    request: ExportRequest,
) -> Result<Option<ExportResult>> {
    let session: Session = sessions::get(&state.db, &request.session_id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("session {} not found", request.session_id)))?;

    let messages: Vec<ChatMessage> =
        sessions::load_messages(&state.paths, &request.session_id).await?;

    let body: String = match request.format {
        ExportFormat::Markdown => render_markdown(&session, &messages),
        ExportFormat::Json => render_json(&session, &messages)?,
    };

    let default_name: String = request
        .suggested_filename
        .clone()
        .unwrap_or_else(|| default_filename(&session, request.format));

    let (filter_name, ext) = match request.format {
        ExportFormat::Markdown => ("Markdown", "md"),
        ExportFormat::Json => ("JSON", "json"),
    };

    let chosen = app
        .dialog()
        .file()
        .add_filter(filter_name, &[ext])
        .set_file_name(&default_name)
        .blocking_save_file();

    let Some(file_path) = chosen else {
        return Ok(None);
    };

    let path_buf = file_path
        .into_path()
        .map_err(|e| AppError::Internal(format!("resolve save path: {e}")))?;
    let path_str = path_buf.to_string_lossy().to_string();

    tokio::fs::write(&path_buf, body.as_bytes())
        .await
        .map_err(|e| AppError::Internal(format!("write export: {e}")))?;

    let bytes_written: u64 = tokio::fs::metadata(&path_buf)
        .await
        .map(|m| m.len())
        .unwrap_or_else(|_| body.len() as u64);

    Ok(Some(ExportResult {
        path: path_str,
        bytes_written,
    }))
}

fn default_filename(session: &Session, format: ExportFormat) -> String {
    let safe: String = session
        .title
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == ' ' || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let truncated: String = safe.chars().take(50).collect();
    let trimmed: String = truncated
        .trim()
        .trim_end_matches('_')
        .trim_start_matches('_')
        .to_string();
    let stem: &str = if trimmed.is_empty() { "chat" } else { &trimmed };
    let date: String = chrono::Utc::now().format("%Y-%m-%d").to_string();
    let ext: &str = match format {
        ExportFormat::Markdown => "md",
        ExportFormat::Json => "json",
    };
    format!("{}-{}.{}", stem, date, ext)
}

fn render_markdown(session: &Session, messages: &[ChatMessage]) -> String {
    let mut out = String::new();

    out.push_str("---\n");
    out.push_str(&format!("title: \"{}\"\n", session.title));
    out.push_str(&format!("model: \"{}\"\n", session.model_id));
    out.push_str(&format!("provider: \"{}\"\n", session.provider_id));
    if let Some(sp) = &session.system_prompt {
        let escaped = sp.replace('"', "\\\"");
        out.push_str(&format!("system_prompt: \"{}\"\n", escaped));
    }
    let created = chrono::DateTime::from_timestamp(session.created_at, 0)
        .map(|dt| dt.format("%Y-%m-%dT%H:%M:%SZ").to_string())
        .unwrap_or_else(|| session.created_at.to_string());
    out.push_str(&format!("created: {}\n", created));
    out.push_str("---\n\n");

    out.push_str(&format!("# {}\n\n", session.title));

    for msg in messages {
        let role = match msg.role {
            sessions::ChatRole::System => "System",
            sessions::ChatRole::User => "User",
            sessions::ChatRole::Assistant => "Assistant",
            sessions::ChatRole::Tool => "Tool",
        };

        out.push_str(&format!("## {}\n\n", role));

        if let Some(thinking) = &msg.thinking {
            out.push_str("<details>\n<summary>Thinking</summary>\n\n");
            out.push_str(thinking);
            if !thinking.ends_with('\n') {
                out.push('\n');
            }
            out.push_str("\n</details>\n\n");
        }

        out.push_str(&msg.content);
        if !msg.content.ends_with('\n') {
            out.push('\n');
        }
        out.push('\n');

        if let Some(metrics) = &msg.metrics {
            let seconds: f32 = metrics.total_duration_ms as f32 / 1000.0;
            out.push_str(&format!(
                "*{:.1} tok/s · {:.2}s · {} tokens*\n\n",
                metrics.tps, seconds, metrics.completion_tokens
            ));
        }

        if let Some(tool_calls) = &msg.tool_calls {
            if !tool_calls.is_empty() {
                let names: Vec<&str> = tool_calls.iter().map(|t| t.name.as_str()).collect();
                out.push_str(&format!("**Tools used:** {}\n\n", names.join(", ")));
            }
        }
    }

    out
}

fn render_json(session: &Session, messages: &[ChatMessage]) -> Result<String> {
    #[derive(Serialize)]
    struct ExportEnvelope<'a> {
        session: &'a Session,
        messages: &'a [ChatMessage],
        exported_at: i64,
        schema_version: u32,
    }
    let env = ExportEnvelope {
        session,
        messages,
        exported_at: chrono::Utc::now().timestamp(),
        schema_version: 1,
    };
    Ok(serde_json::to_string_pretty(&env)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::ChatMetrics;
    use crate::storage::sessions::ChatRole;

    fn sample_session() -> Session {
        Session {
            id: "s1".into(),
            title: "Test chat".into(),
            provider_id: "llamacpp-local".into(),
            model_id: "gemma".into(),
            system_prompt: Some("You are helpful".into()),
            pinned: 0,
            archived: 0,
            created_at: 1_700_000_000,
            updated_at: 1_700_000_000,
        }
    }

    fn msg(
        id: &str,
        role: ChatRole,
        content: &str,
        created_at: i64,
        thinking: Option<&str>,
        metrics: Option<ChatMetrics>,
    ) -> ChatMessage {
        ChatMessage {
            id: id.into(),
            role,
            content: content.into(),
            created_at,
            thinking: thinking.map(|s| s.into()),
            metrics,
            tool_calls: None,
            tool_call_id: None,
            name: None,
            is_error: None,
        }
    }

    #[test]
    fn render_markdown_basic() {
        let session = sample_session();
        let messages = vec![
            msg("u1", ChatRole::User, "Hello", 1, None, None),
            msg(
                "a1",
                ChatRole::Assistant,
                "Hi there",
                2,
                Some("Greeting"),
                Some(ChatMetrics {
                    prompt_tokens: 5,
                    completion_tokens: 3,
                    total_duration_ms: 1_000,
                    first_token_ms: Some(100),
                    tps: 3.0,
                }),
            ),
        ];
        let md = render_markdown(&session, &messages);
        assert!(
            md.contains("title: \"Test chat\""),
            "frontmatter title missing: {md}"
        );
        assert!(md.contains("# Test chat"), "h1 missing");
        assert!(md.contains("## User"), "User role section missing");
        assert!(
            md.contains("## Assistant"),
            "Assistant role section missing"
        );
        assert!(md.contains("<details>"), "thinking <details> missing");
        assert!(md.contains("Greeting"), "thinking content missing");
        assert!(md.contains("3.0 tok/s"), "metrics line missing");
    }

    #[test]
    fn render_markdown_omits_optional_sections() {
        let session = Session {
            system_prompt: None,
            ..sample_session()
        };
        let messages = vec![msg("u1", ChatRole::User, "Hello", 1, None, None)];
        let md = render_markdown(&session, &messages);
        assert!(
            !md.contains("system_prompt"),
            "system_prompt must be omitted when None"
        );
        assert!(
            !md.contains("<details>"),
            "thinking must be omitted when None"
        );
        assert!(
            !md.contains("tok/s"),
            "metrics line must be omitted when None"
        );
    }

    #[test]
    fn render_markdown_lists_tool_calls() {
        let session = sample_session();
        let mut m = msg("a1", ChatRole::Assistant, "Calling tools", 1, None, None);
        m.tool_calls = Some(vec![
            crate::storage::sessions::ToolCall {
                id: "tc1".into(),
                name: "read_file".into(),
                args: serde_json::json!({"path": "/tmp/x"}),
            },
            crate::storage::sessions::ToolCall {
                id: "tc2".into(),
                name: "search_files".into(),
                args: serde_json::json!({}),
            },
        ]);
        let md = render_markdown(&session, std::slice::from_ref(&m));
        assert!(md.contains("**Tools used:** read_file, search_files"));
    }

    #[test]
    fn render_json_basic() {
        let session = sample_session();
        let messages = vec![msg("u1", ChatRole::User, "Hello", 1, None, None)];
        let json = render_json(&session, &messages).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["schema_version"], 1);
        assert!(parsed["messages"].is_array());
        assert_eq!(parsed["messages"].as_array().unwrap().len(), 1);
        assert_eq!(parsed["session"]["id"], "s1");
        assert_eq!(parsed["session"]["title"], "Test chat");
        assert!(parsed["exported_at"].is_i64());
    }

    #[test]
    fn default_filename_uses_title_date_and_extension() {
        let session = sample_session();
        let name_md = default_filename(&session, ExportFormat::Markdown);
        assert!(name_md.starts_with("Test chat-"), "got: {name_md}");
        assert!(name_md.ends_with(".md"), "got: {name_md}");
        let name_json = default_filename(&session, ExportFormat::Json);
        assert!(name_json.ends_with(".json"), "got: {name_json}");
    }

    #[test]
    fn default_filename_sanitizes_unsafe_chars() {
        let session = Session {
            title: "weird/title?:*<>|\"\\\0name".into(),
            ..sample_session()
        };
        let name = default_filename(&session, ExportFormat::Markdown);
        // All forbidden chars replaced with underscore
        assert!(!name.contains('/'), "got: {name}");
        assert!(!name.contains('?'), "got: {name}");
        assert!(!name.contains(':'), "got: {name}");
        assert!(!name.contains('*'), "got: {name}");
        assert!(!name.contains('<'), "got: {name}");
        assert!(!name.contains('>'), "got: {name}");
        assert!(!name.contains('|'), "got: {name}");
        assert!(!name.contains('"'), "got: {name}");
        assert!(!name.contains('\0'), "got: {name}");
    }

    #[test]
    fn default_filename_handles_empty_title() {
        let session = Session {
            title: "___".into(),
            ..sample_session()
        };
        let name = default_filename(&session, ExportFormat::Markdown);
        assert!(
            name.starts_with("chat-"),
            "expected fallback to 'chat', got: {name}"
        );
    }
}
