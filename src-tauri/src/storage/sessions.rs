use crate::error::Result;
use crate::providers::ChatMetrics;
use crate::storage::paths::AppPaths;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use std::path::PathBuf;
use tokio::io::AsyncWriteExt;
use uuid::Uuid;

/// Chat session metadata persisted in SQLite.
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Session {
    pub id: String,
    pub title: String,
    pub provider_id: String,
    pub model_id: String,
    pub system_prompt: Option<String>,
    pub pinned: i64,
    pub archived: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Persisted chat message stored as one JSON line per record.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub id: String,
    pub role: ChatRole,
    pub content: String,
    pub created_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thinking: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metrics: Option<ChatMetrics>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<Vec<ToolCall>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_error: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChatRole {
    System,
    User,
    Assistant,
    Tool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub args: serde_json::Value,
}

/// Returns the absolute path of the JSONL file that holds messages for `session_id`.
pub fn messages_path(paths: &AppPaths, session_id: &str) -> PathBuf {
    paths.sessions_dir.join(session_id).join("messages.jsonl")
}

fn session_dir(paths: &AppPaths, session_id: &str) -> PathBuf {
    paths.sessions_dir.join(session_id)
}

fn now_ts() -> i64 {
    Utc::now().timestamp()
}

/// Creates a new session row. Does NOT create the JSONL file (lazy on first append).
pub async fn create(
    db: &SqlitePool,
    title: &str,
    provider_id: &str,
    model_id: &str,
    system_prompt: Option<&str>,
) -> Result<Session> {
    let id = Uuid::now_v7().to_string();
    let now = now_ts();
    sqlx::query(
        "INSERT INTO sessions \
         (id, title, provider_id, model_id, system_prompt, pinned, archived, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, 0, 0, ?, ?)",
    )
    .bind(&id)
    .bind(title)
    .bind(provider_id)
    .bind(model_id)
    .bind(system_prompt)
    .bind(now)
    .bind(now)
    .execute(db)
    .await?;

    Ok(Session {
        id,
        title: title.to_string(),
        provider_id: provider_id.to_string(),
        model_id: model_id.to_string(),
        system_prompt: system_prompt.map(|s| s.to_string()),
        pinned: 0,
        archived: 0,
        created_at: now,
        updated_at: now,
    })
}

/// Lists sessions, pinned first then most-recently-updated.
pub async fn list(db: &SqlitePool, include_archived: bool) -> Result<Vec<Session>> {
    let rows = if include_archived {
        sqlx::query_as::<_, Session>("SELECT * FROM sessions ORDER BY pinned DESC, updated_at DESC")
            .fetch_all(db)
            .await?
    } else {
        sqlx::query_as::<_, Session>(
            "SELECT * FROM sessions WHERE archived = 0 \
             ORDER BY pinned DESC, updated_at DESC",
        )
        .fetch_all(db)
        .await?
    };
    Ok(rows)
}

pub async fn get(db: &SqlitePool, id: &str) -> Result<Option<Session>> {
    let row = sqlx::query_as::<_, Session>("SELECT * FROM sessions WHERE id = ?")
        .bind(id)
        .fetch_optional(db)
        .await?;
    Ok(row)
}

/// Updates mutable fields and bumps `updated_at`. `None` means "leave unchanged";
/// `Some("")` clears the field. Only fields the spec mentions (title, system_prompt) are patchable.
pub async fn update(
    db: &SqlitePool,
    id: &str,
    title: Option<&str>,
    system_prompt: Option<&str>,
) -> Result<()> {
    let now = now_ts();
    sqlx::query(
        "UPDATE sessions \
         SET title = COALESCE(?, title), \
             system_prompt = COALESCE(?, system_prompt), \
             updated_at = ? \
         WHERE id = ?",
    )
    .bind(title)
    .bind(system_prompt)
    .bind(now)
    .bind(id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn set_pinned(db: &SqlitePool, id: &str, pinned: bool) -> Result<()> {
    let now = now_ts();
    sqlx::query("UPDATE sessions SET pinned = ?, updated_at = ? WHERE id = ?")
        .bind(if pinned { 1_i64 } else { 0_i64 })
        .bind(now)
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn set_archived(db: &SqlitePool, id: &str, archived: bool) -> Result<()> {
    let now = now_ts();
    sqlx::query("UPDATE sessions SET archived = ?, updated_at = ? WHERE id = ?")
        .bind(if archived { 1_i64 } else { 0_i64 })
        .bind(now)
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

/// Soft delete: marks the session as archived. The on-disk JSONL file is kept
/// (cleanup is a future background task).
pub async fn delete(db: &SqlitePool, id: &str) -> Result<()> {
    set_archived(db, id, true).await
}

/// Appends a single message to the session's JSONL file (creates dir + file lazily).
/// Also bumps `updated_at` so the session bubbles up in `list()`.
pub async fn append_message(
    db: &SqlitePool,
    paths: &AppPaths,
    session_id: &str,
    msg: &ChatMessage,
) -> Result<()> {
    let dir = session_dir(paths, session_id);
    tokio::fs::create_dir_all(&dir).await?;
    let path = messages_path(paths, session_id);

    let mut line = serde_json::to_string(msg)?;
    line.push('\n');

    let mut file = tokio::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .await?;
    file.write_all(line.as_bytes()).await?;
    file.flush().await?;

    let now = now_ts();
    sqlx::query("UPDATE sessions SET updated_at = ? WHERE id = ?")
        .bind(now)
        .bind(session_id)
        .execute(db)
        .await?;

    Ok(())
}

/// Reads all messages back in insertion order. Missing file → empty vec.
pub async fn load_messages(paths: &AppPaths, session_id: &str) -> Result<Vec<ChatMessage>> {
    let path = messages_path(paths, session_id);
    if !path.exists() {
        return Ok(Vec::new());
    }

    let content = tokio::fs::read_to_string(&path).await?;
    let mut out = Vec::new();
    for (lineno, line) in content.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        match serde_json::from_str::<ChatMessage>(line) {
            Ok(m) => out.push(m),
            Err(e) => {
                tracing::warn!(
                    "skipping malformed message in {:?}:{}: {e}",
                    path,
                    lineno + 1
                );
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::paths::AppPaths;
    use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
    use std::str::FromStr;
    use tempfile::tempdir;

    async fn setup() -> (SqlitePool, AppPaths) {
        let opts = SqliteConnectOptions::from_str("sqlite::memory:")
            .unwrap()
            .journal_mode(SqliteJournalMode::Wal)
            .foreign_keys(true);
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(opts)
            .await
            .unwrap();
        sqlx::migrate!("./src/storage/migrations")
            .run(&pool)
            .await
            .unwrap();
        let tmp = tempdir().unwrap();
        let paths = AppPaths::with_root(tmp.path().to_path_buf());
        (pool, paths)
    }

    fn msg(id: &str, role: ChatRole, content: &str, created_at: i64) -> ChatMessage {
        ChatMessage {
            id: id.to_string(),
            role,
            content: content.to_string(),
            created_at,
            thinking: None,
            metrics: None,
            tool_calls: None,
            tool_call_id: None,
            name: None,
            is_error: None,
        }
    }

    #[tokio::test]
    async fn crud_session() {
        let (pool, _paths) = setup().await;
        let s = create(&pool, "Test", "llamacpp-local", "model-id", None)
            .await
            .unwrap();
        assert_eq!(s.title, "Test");
        assert_eq!(s.pinned, 0);
        assert_eq!(s.archived, 0);

        update(&pool, &s.id, Some("New title"), Some("You are helpful"))
            .await
            .unwrap();
        let updated = get(&pool, &s.id).await.unwrap().unwrap();
        assert_eq!(updated.title, "New title");
        assert_eq!(updated.system_prompt.as_deref(), Some("You are helpful"));

        set_pinned(&pool, &s.id, true).await.unwrap();
        let after_pin = get(&pool, &s.id).await.unwrap().unwrap();
        assert_eq!(after_pin.pinned, 1);

        delete(&pool, &s.id).await.unwrap();
        let after_del = get(&pool, &s.id).await.unwrap().unwrap();
        assert_eq!(after_del.archived, 1);

        // soft-deleted session is hidden from default list
        let visible = list(&pool, false).await.unwrap();
        assert!(visible.is_empty());
        // …but still visible when explicitly including archived
        let all = list(&pool, true).await.unwrap();
        assert_eq!(all.len(), 1);
    }

    #[tokio::test]
    async fn update_keeps_unchanged_fields() {
        let (pool, _) = setup().await;
        let s = create(&pool, "Original", "llamacpp-local", "m", Some("sys"))
            .await
            .unwrap();

        // Touch only title
        update(&pool, &s.id, Some("Renamed"), None).await.unwrap();
        let after = get(&pool, &s.id).await.unwrap().unwrap();
        assert_eq!(after.title, "Renamed");
        assert_eq!(after.system_prompt.as_deref(), Some("sys"));

        // Touch only system_prompt
        update(&pool, &s.id, None, Some("new sys")).await.unwrap();
        let after = get(&pool, &s.id).await.unwrap().unwrap();
        assert_eq!(after.title, "Renamed");
        assert_eq!(after.system_prompt.as_deref(), Some("new sys"));
    }

    #[tokio::test]
    async fn list_sessions_pinned_first() {
        let (pool, _) = setup().await;
        let s1 = create(&pool, "A", "llamacpp-local", "m", None)
            .await
            .unwrap();
        let s2 = create(&pool, "B", "llamacpp-local", "m", None)
            .await
            .unwrap();
        let _s3 = create(&pool, "C", "llamacpp-local", "m", None)
            .await
            .unwrap();

        set_pinned(&pool, &s2.id, true).await.unwrap();

        let visible = list(&pool, false).await.unwrap();
        assert_eq!(visible.len(), 3);
        assert_eq!(visible[0].id, s2.id, "pinned session must be first");
        assert_eq!(visible[0].pinned, 1);

        // Among the non-pinned ones, s1 must still be present. We don't assert
        // the exact s1-vs-s3 ordering because timestamps share second-resolution
        // and SQL fallback order is implementation-defined.
        let non_pinned: Vec<&str> = visible[1..].iter().map(|s| s.id.as_str()).collect();
        assert!(non_pinned.contains(&s1.id.as_str()));
    }

    #[tokio::test]
    async fn list_excludes_archived_by_default() {
        let (pool, _) = setup().await;
        let s1 = create(&pool, "Live", "llamacpp-local", "m", None)
            .await
            .unwrap();
        let s2 = create(&pool, "Old", "llamacpp-local", "m", None)
            .await
            .unwrap();
        set_archived(&pool, &s2.id, true).await.unwrap();

        let visible = list(&pool, false).await.unwrap();
        assert_eq!(visible.len(), 1);
        assert_eq!(visible[0].id, s1.id);

        let all = list(&pool, true).await.unwrap();
        assert_eq!(all.len(), 2);
    }

    #[tokio::test]
    async fn append_and_load_messages() {
        let (pool, paths) = setup().await;
        let s = create(&pool, "Chat", "llamacpp-local", "m", None)
            .await
            .unwrap();

        append_message(&pool, &paths, &s.id, &msg("m1", ChatRole::User, "hi", 1))
            .await
            .unwrap();
        append_message(
            &pool,
            &paths,
            &s.id,
            &msg("m2", ChatRole::Assistant, "hello", 2),
        )
        .await
        .unwrap();

        let msgs = load_messages(&paths, &s.id).await.unwrap();
        assert_eq!(msgs.len(), 2);
        assert_eq!(msgs[0].content, "hi");
        assert_eq!(msgs[0].role, ChatRole::User);
        assert_eq!(msgs[1].role, ChatRole::Assistant);
        assert_eq!(msgs[1].content, "hello");
    }

    #[tokio::test]
    async fn append_message_creates_file_lazily() {
        let (pool, paths) = setup().await;
        let s = create(&pool, "Chat", "llamacpp-local", "m", None)
            .await
            .unwrap();

        let path = messages_path(&paths, &s.id);
        assert!(!path.exists(), "create() must NOT create the JSONL file");

        append_message(&pool, &paths, &s.id, &msg("m1", ChatRole::User, "x", 1))
            .await
            .unwrap();
        assert!(path.exists());
    }

    #[tokio::test]
    async fn load_messages_missing_file_returns_empty() {
        let (_pool, paths) = setup().await;
        let msgs = load_messages(&paths, "does-not-exist").await.unwrap();
        assert!(msgs.is_empty());
    }

    #[tokio::test]
    async fn append_message_bumps_updated_at() {
        let (pool, paths) = setup().await;
        let s = create(&pool, "Chat", "llamacpp-local", "m", None)
            .await
            .unwrap();
        let initial = s.updated_at;
        std::thread::sleep(std::time::Duration::from_millis(1100));
        append_message(&pool, &paths, &s.id, &msg("m1", ChatRole::User, "x", 1))
            .await
            .unwrap();
        let after = get(&pool, &s.id).await.unwrap().unwrap();
        assert!(after.updated_at > initial, "append must bump updated_at");
    }

    #[tokio::test]
    async fn create_session_does_not_touch_other_sessions_updated_at() {
        // Regression test for the "creating a new chat resets the
        // updated_at of every existing chat" bug report. The root
        // cause was a UI misperception (everything within the same
        // minute displayed as "now"), but we lock in the data
        // contract here so a future backend change can't quietly
        // turn it into a real DB bug.
        //
        // Contract: `create` inserts a single row. No `UPDATE` is
        // issued against any other row. The new session's
        // `created_at == updated_at`, and any pre-existing
        // session's `updated_at` is byte-for-byte unchanged.
        let (pool, _paths) = setup().await;

        // Pre-existing session, captured before we create the new one.
        let existing = create(&pool, "Old", "llamacpp-local", "m", None)
            .await
            .unwrap();
        // Push the clock forward so `create` is guaranteed to use a
        // different timestamp for the new row.
        std::thread::sleep(std::time::Duration::from_millis(1100));
        let existing_updated_at_before = existing.updated_at;

        // Create the new session that triggered the bug report.
        let new_sess = create(&pool, "New", "llamacpp-local", "m", None)
            .await
            .unwrap();
        assert_eq!(
            new_sess.created_at, new_sess.updated_at,
            "a brand-new session must have created_at == updated_at"
        );

        // The pre-existing row's `updated_at` must not have been
        // touched. We re-fetch to make sure no implicit UPDATE
        // happened under the hood.
        let existing_after = get(&pool, &existing.id).await.unwrap().unwrap();
        assert_eq!(
            existing_after.updated_at, existing_updated_at_before,
            "create() must not modify any other session's updated_at \
             (was {}, now {})",
            existing_updated_at_before, existing_after.updated_at
        );
        // And the rest of the row is unchanged too.
        assert_eq!(existing_after.title, "Old");
        assert_eq!(existing_after.created_at, existing.created_at);

        // Also verify via `list()` — the front-end reads through
        // this path, so a list-level regression (e.g. an
        // accidental `ORDER BY updated_at` mutation that re-stamps
        // rows) would surface here.
        let visible = list(&pool, false).await.unwrap();
        assert_eq!(visible.len(), 2);
        let listed_existing = visible
            .iter()
            .find(|s| s.id == existing.id)
            .expect("pre-existing session must still be in the list");
        assert_eq!(
            listed_existing.updated_at, existing_updated_at_before,
            "list() must report the original updated_at, not a re-stamped value"
        );
    }

    #[tokio::test]
    async fn delete_session_keeps_file() {
        let (pool, paths) = setup().await;
        let s = create(&pool, "Chat", "llamacpp-local", "m", None)
            .await
            .unwrap();
        append_message(&pool, &paths, &s.id, &msg("m1", ChatRole::User, "x", 1))
            .await
            .unwrap();
        let path = messages_path(&paths, &s.id);
        assert!(path.exists());

        delete(&pool, &s.id).await.unwrap();
        assert!(path.exists(), "soft delete must NOT remove the JSONL file");
    }

    #[tokio::test]
    async fn messages_path_under_sessions_dir() {
        let (_pool, paths) = setup().await;
        let p = messages_path(&paths, "abc-123");
        assert!(p.starts_with(paths.sessions_dir.clone()));
        assert!(p.ends_with("abc-123/messages.jsonl"));
    }

    #[tokio::test]
    async fn round_trip_preserves_thinking_and_metrics() {
        let (pool, paths) = setup().await;
        let s = create(&pool, "Test", "llamacpp-local", "m", None)
            .await
            .unwrap();

        let m = ChatMessage {
            id: "m1".into(),
            role: ChatRole::Assistant,
            content: "hi".into(),
            created_at: 1,
            thinking: Some("reasoning text".into()),
            metrics: Some(ChatMetrics {
                prompt_tokens: 5,
                completion_tokens: 10,
                total_duration_ms: 1000,
                first_token_ms: Some(100),
                tps: 11.1,
            }),
            tool_calls: None,
            tool_call_id: None,
            name: None,
            is_error: None,
        };
        append_message(&pool, &paths, &s.id, &m).await.unwrap();
        let loaded = load_messages(&paths, &s.id).await.unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].thinking.as_deref(), Some("reasoning text"));
        let lm = loaded[0].metrics.as_ref().expect("metrics must round-trip");
        assert_eq!(lm.completion_tokens, 10);
        assert_eq!(lm.prompt_tokens, 5);
        assert_eq!(lm.total_duration_ms, 1000);
        assert_eq!(lm.first_token_ms, Some(100));
        assert!((lm.tps - 11.1).abs() < 0.01);
    }

    #[tokio::test]
    async fn load_messages_handles_legacy_jsonl_without_thinking_or_metrics() {
        // Older JSONL records were written before `thinking`/`metrics` were
        // added to the struct. Loading them must succeed (serde `default`).
        let (pool, paths) = setup().await;
        let s = create(&pool, "Legacy", "llamacpp-local", "m", None)
            .await
            .unwrap();
        let dir = paths.sessions_dir.join(&s.id);
        tokio::fs::create_dir_all(&dir).await.unwrap();
        let path = messages_path(&paths, &s.id);
        // Hand-craft a pre-CR-2 JSONL line.
        tokio::fs::write(
            &path,
            b"{\"id\":\"m1\",\"role\":\"user\",\"content\":\"hi\",\"created_at\":1}\n",
        )
        .await
        .unwrap();
        let loaded = load_messages(&paths, &s.id).await.unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].content, "hi");
        assert!(loaded[0].thinking.is_none());
        assert!(loaded[0].metrics.is_none());
    }
}
