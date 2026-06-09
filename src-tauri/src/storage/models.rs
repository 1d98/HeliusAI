use crate::error::Result;
use crate::hf::parser::{detect, pretty_display_name, DetectedMetadata};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use std::path::{Path, PathBuf};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Provider {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub config_json: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct LocalModel {
    pub id: String,
    pub provider_id: String,
    pub display_name: String,
    pub family: Option<String>,
    pub hf_repo: Option<String>,
    pub hf_file: Option<String>,
    pub path: String,
    pub size_bytes: i64,
    pub quantization: Option<String>,
    pub context_length: i64,
    pub chat_template: Option<String>,
    pub capabilities_json: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Download {
    pub id: String,
    pub hf_repo: String,
    pub hf_file: String,
    pub dest_path: String,
    pub status: String,
    pub bytes_total: Option<i64>,
    pub bytes_done: i64,
    pub error: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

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

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct McpServer {
    pub id: String,
    pub name: String,
    pub transport: String,
    pub enabled: i64,
    pub config_json: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct ToolPermission {
    pub tool_id: String,
    pub scope: String,
    pub constraints_json: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Setting {
    pub key: String,
    pub value: String,
}

pub async fn create_download(
    db: &SqlitePool,
    hf_repo: &str,
    hf_file: &str,
    dest_path: &str,
) -> Result<Download> {
    let id = Uuid::now_v7().to_string();
    let now = chrono::Utc::now().timestamp();
    sqlx::query(
        "INSERT INTO downloads (id, hf_repo, hf_file, dest_path, status, bytes_done, created_at, updated_at) \
         VALUES (?, ?, ?, ?, 'queued', 0, ?, ?)",
    )
    .bind(&id)
    .bind(hf_repo)
    .bind(hf_file)
    .bind(dest_path)
    .bind(now)
    .bind(now)
    .execute(db)
    .await?;

    Ok(Download {
        id,
        hf_repo: hf_repo.to_string(),
        hf_file: hf_file.to_string(),
        dest_path: dest_path.to_string(),
        status: "queued".to_string(),
        bytes_total: None,
        bytes_done: 0,
        error: None,
        created_at: now,
        updated_at: now,
    })
}

pub async fn update_download_status(
    db: &SqlitePool,
    id: &str,
    status: &str,
    bytes_done: u64,
    bytes_total: Option<u64>,
    error: Option<&str>,
) -> Result<()> {
    let now = chrono::Utc::now().timestamp();
    sqlx::query(
        "UPDATE downloads \
         SET status = ?, bytes_done = ?, bytes_total = ?, error = ?, updated_at = ? \
         WHERE id = ?",
    )
    .bind(status)
    .bind(bytes_done as i64)
    .bind(bytes_total.map(|v| v as i64))
    .bind(error)
    .bind(now)
    .bind(id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn get_download(db: &SqlitePool, id: &str) -> Result<Option<Download>> {
    let row = sqlx::query_as::<_, Download>("SELECT * FROM downloads WHERE id = ?")
        .bind(id)
        .fetch_optional(db)
        .await?;
    Ok(row)
}

pub async fn get_resume_offset(db: &SqlitePool, id: &str) -> Result<u64> {
    Ok(get_download(db, id)
        .await?
        .map(|d| d.bytes_done.max(0) as u64)
        .unwrap_or(0))
}

pub async fn list_active_downloads(db: &SqlitePool) -> Result<Vec<Download>> {
    let rows = sqlx::query_as::<_, Download>(
        "SELECT * FROM downloads \
         WHERE status IN ('queued', 'downloading', 'paused') \
         ORDER BY created_at DESC",
    )
    .fetch_all(db)
    .await?;
    Ok(rows)
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ModelCapabilities {
    pub tools: bool,
    pub vision: bool,
    #[serde(rename = "jsonMode")]
    pub json_mode: bool,
    #[serde(rename = "parallelToolCalls")]
    pub parallel_tool_calls: bool,
}

pub async fn get_by_path(db: &SqlitePool, file_path: &str) -> Result<Option<LocalModel>> {
    let row = sqlx::query_as::<_, LocalModel>("SELECT * FROM local_models WHERE path = ?")
        .bind(file_path)
        .fetch_optional(db)
        .await?;
    Ok(row)
}

pub async fn get_local_by_id(db: &SqlitePool, id: &str) -> Result<Option<LocalModel>> {
    let row = sqlx::query_as::<_, LocalModel>("SELECT * FROM local_models WHERE id = ?")
        .bind(id)
        .fetch_optional(db)
        .await?;
    Ok(row)
}

pub async fn list_local(db: &SqlitePool) -> Result<Vec<LocalModel>> {
    let rows =
        sqlx::query_as::<_, LocalModel>("SELECT * FROM local_models ORDER BY display_name ASC")
            .fetch_all(db)
            .await?;
    Ok(rows)
}

/// Результат создания/получения локальной модели.
///
/// Позволяет callers различать "только что добавили в БД" (`is_new = true`)
/// от "уже было зарегистрировано ранее" (`is_new = false`), чтобы UI мог
/// корректно отображать счётчики `+N added` vs `M already known`.
#[derive(Debug, Clone)]
pub struct UpsertResult {
    pub model: LocalModel,
    pub is_new: bool,
}

pub async fn create_or_get_local_model(
    db: &SqlitePool,
    provider_id: &str,
    hf_repo: Option<&str>,
    hf_file: Option<&str>,
    file_path: &str,
) -> Result<UpsertResult> {
    if let Some(existing) = get_by_path(db, file_path).await? {
        return Ok(UpsertResult {
            model: existing,
            is_new: false,
        });
    }

    let path = Path::new(file_path);
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("model.gguf");

    let has_mmproj = match path.parent() {
        Some(parent) => match std::fs::read_dir(parent) {
            Ok(rd) => rd
                .flatten()
                .any(|e| e.file_name().to_string_lossy().ends_with(".mmproj")),
            Err(_) => false,
        },
        None => false,
    };

    let meta: DetectedMetadata = detect(hf_repo.unwrap_or(""), file_name, has_mmproj);

    let size_bytes = tokio::fs::metadata(file_path)
        .await
        .map(|m| m.len() as i64)
        .unwrap_or(0);

    let display_name = pretty_display_name(
        file_name,
        meta.family.as_deref(),
        meta.quantization.as_deref(),
    );

    let caps = ModelCapabilities {
        tools: meta.has_tools,
        vision: meta.is_vision,
        json_mode: true,
        parallel_tool_calls: false,
    };
    let caps_json = serde_json::to_string(&caps)?;
    let id = Uuid::now_v7().to_string();
    let context_length: i64 = 4096;

    sqlx::query(
        "INSERT INTO local_models (\
            id, provider_id, display_name, family, hf_repo, hf_file, path, size_bytes, \
            quantization, context_length, chat_template, capabilities_json\
         ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(provider_id)
    .bind(&display_name)
    .bind(&meta.family)
    .bind(hf_repo)
    .bind(hf_file)
    .bind(file_path)
    .bind(size_bytes)
    .bind(&meta.quantization)
    .bind(context_length)
    .bind(&meta.chat_template)
    .bind(&caps_json)
    .execute(db)
    .await?;

    Ok(UpsertResult {
        model: LocalModel {
            id,
            provider_id: provider_id.to_string(),
            display_name,
            family: meta.family,
            hf_repo: hf_repo.map(|s| s.to_string()),
            hf_file: hf_file.map(|s| s.to_string()),
            path: file_path.to_string(),
            size_bytes,
            quantization: meta.quantization,
            context_length,
            chat_template: meta.chat_template,
            capabilities_json: caps_json,
        },
        is_new: true,
    })
}

pub async fn delete_local(db: &SqlitePool, id: &str) -> Result<Option<PathBuf>> {
    let Some(model) = get_local_by_id(db, id).await? else {
        return Ok(None);
    };
    let path = PathBuf::from(&model.path);
    sqlx::query("DELETE FROM local_models WHERE id = ?")
        .bind(id)
        .execute(db)
        .await?;
    if path.exists() {
        if let Err(e) = tokio::fs::remove_file(&path).await {
            tracing::warn!("failed to remove model file {:?}: {e}", path);
        }
    }
    Ok(Some(path))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
    use std::str::FromStr;

    async fn open_memory_pool() -> SqlitePool {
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
    async fn download_crud_roundtrip() {
        let pool = open_memory_pool().await;
        sqlx::migrate!("./src/storage/migrations")
            .run(&pool)
            .await
            .unwrap();

        let created = create_download(&pool, "org/repo", "model.gguf", "/tmp/model.gguf")
            .await
            .unwrap();
        assert_eq!(created.status, "queued");
        assert_eq!(created.bytes_done, 0);
        assert!(created.bytes_total.is_none());

        let fetched = get_download(&pool, &created.id).await.unwrap();
        assert!(fetched.is_some());
        let fetched = fetched.unwrap();
        assert_eq!(fetched.hf_repo, "org/repo");
        assert_eq!(fetched.hf_file, "model.gguf");

        let offset = get_resume_offset(&pool, &created.id).await.unwrap();
        assert_eq!(offset, 0);

        update_download_status(&pool, &created.id, "downloading", 1024, Some(2048), None)
            .await
            .unwrap();

        let after = get_download(&pool, &created.id).await.unwrap().unwrap();
        assert_eq!(after.status, "downloading");
        assert_eq!(after.bytes_done, 1024);
        assert_eq!(after.bytes_total, Some(2048));

        let offset = get_resume_offset(&pool, &created.id).await.unwrap();
        assert_eq!(offset, 1024);

        update_download_status(
            &pool,
            &created.id,
            "cancelled",
            1024,
            Some(2048),
            Some("user"),
        )
        .await
        .unwrap();
        let after = get_download(&pool, &created.id).await.unwrap().unwrap();
        assert_eq!(after.status, "cancelled");
        assert_eq!(after.error.as_deref(), Some("user"));
    }

    #[tokio::test]
    async fn list_active_downloads_filters() {
        let pool = open_memory_pool().await;
        sqlx::migrate!("./src/storage/migrations")
            .run(&pool)
            .await
            .unwrap();

        let a = create_download(&pool, "a/b", "a.gguf", "/tmp/a.gguf")
            .await
            .unwrap();
        let _b = create_download(&pool, "c/d", "b.gguf", "/tmp/b.gguf")
            .await
            .unwrap();

        update_download_status(&pool, &a.id, "completed", 100, Some(100), None)
            .await
            .unwrap();

        let active = list_active_downloads(&pool).await.unwrap();
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].id, _b.id);
    }

    async fn seed_provider(pool: &SqlitePool) -> String {
        let id = Uuid::now_v7().to_string();
        let now = chrono::Utc::now().timestamp();
        sqlx::query(
            "INSERT INTO providers (id, kind, name, config_json, created_at) \
             VALUES (?, 'llamacpp', 'TestLocal', '{}', ?)",
        )
        .bind(&id)
        .bind(now)
        .execute(pool)
        .await
        .unwrap();
        id
    }

    #[tokio::test]
    async fn local_model_create_and_idempotent() {
        let pool = open_memory_pool().await;
        sqlx::migrate!("./src/storage/migrations")
            .run(&pool)
            .await
            .unwrap();
        let pid = seed_provider(&pool).await;

        let tmp = tempfile::tempdir().unwrap();
        let gguf_path = tmp.path().join("qwen2.5-7b-instruct-q5_k_m.gguf");
        std::fs::write(&gguf_path, b"GGUF\0\0\0").unwrap();

        let path_str = gguf_path.to_string_lossy().to_string();
        let first = create_or_get_local_model(
            &pool,
            &pid,
            Some("Qwen/Qwen2.5-7B-Instruct-GGUF"),
            Some("qwen2.5-7b-instruct-q5_k_m.gguf"),
            &path_str,
        )
        .await
        .unwrap();
        assert!(first.is_new);
        assert_eq!(first.model.family.as_deref(), Some("qwen2.5"));
        assert_eq!(first.model.quantization.as_deref(), Some("Q5_K_M"));
        assert!(first.model.display_name.contains("Instruct"));
        assert!(first.model.size_bytes > 0);

        let second = create_or_get_local_model(
            &pool,
            &pid,
            Some("Qwen/Qwen2.5-7B-Instruct-GGUF"),
            Some("qwen2.5-7b-instruct-q5_k_m.gguf"),
            &path_str,
        )
        .await
        .unwrap();
        assert!(!second.is_new);
        assert_eq!(
            first.model.id, second.model.id,
            "must be idempotent by path"
        );

        let list = list_local(&pool).await.unwrap();
        assert_eq!(list.len(), 1);
    }

    #[tokio::test]
    async fn create_or_get_is_new_flag() {
        let pool = open_memory_pool().await;
        sqlx::migrate!("./src/storage/migrations")
            .run(&pool)
            .await
            .unwrap();
        let pid = seed_provider(&pool).await;

        let tmp = tempfile::tempdir().unwrap();
        let gguf = tmp.path().join("test-new-model.gguf");
        std::fs::write(&gguf, b"GGUF\0\0\0").unwrap();
        let path_str = gguf.to_string_lossy().to_string();

        let r1 = create_or_get_local_model(&pool, &pid, None, None, &path_str)
            .await
            .unwrap();
        assert!(r1.is_new, "first call must create a new row");

        let r2 = create_or_get_local_model(&pool, &pid, None, None, &path_str)
            .await
            .unwrap();
        assert!(!r2.is_new, "second call with same path must hit existing");
        assert_eq!(r1.model.id, r2.model.id);
    }

    #[tokio::test]
    async fn local_model_vision_with_mmproj() {
        let pool = open_memory_pool().await;
        sqlx::migrate!("./src/storage/migrations")
            .run(&pool)
            .await
            .unwrap();
        let pid = seed_provider(&pool).await;

        let tmp = tempfile::tempdir().unwrap();
        let gguf = tmp.path().join("llava-v1.6-13b-q4_k_m.gguf");
        let mmproj = tmp.path().join("llava-v1.6-13b-q4_k_m.mmproj");
        std::fs::write(&gguf, b"GGUF").unwrap();
        std::fs::write(&mmproj, b"MMPROJ").unwrap();

        let result = create_or_get_local_model(
            &pool,
            &pid,
            Some("xtuner/llava-1.6-gguf"),
            Some("llava-v1.6-13b-q4_k_m.gguf"),
            &gguf.to_string_lossy(),
        )
        .await
        .unwrap();
        let caps: ModelCapabilities =
            serde_json::from_str(&result.model.capabilities_json).unwrap();
        assert!(caps.vision);
        assert!(result.model.display_name.contains("Llava"));
    }

    #[tokio::test]
    async fn local_model_delete_removes_db_and_file() {
        let pool = open_memory_pool().await;
        sqlx::migrate!("./src/storage/migrations")
            .run(&pool)
            .await
            .unwrap();
        let pid = seed_provider(&pool).await;

        let tmp = tempfile::tempdir().unwrap();
        let gguf = tmp.path().join("gemma-3-1b-it-q4_k_m.gguf");
        std::fs::write(&gguf, b"GGUF").unwrap();

        let result = create_or_get_local_model(
            &pool,
            &pid,
            Some("google/gemma-3-1b-it-GGUF"),
            Some("gemma-3-1b-it-q4_k_m.gguf"),
            &gguf.to_string_lossy(),
        )
        .await
        .unwrap();
        assert!(gguf.exists());

        let removed = delete_local(&pool, &result.model.id).await.unwrap();
        assert!(removed.is_some());
        assert!(!gguf.exists());
        assert!(get_local_by_id(&pool, &result.model.id)
            .await
            .unwrap()
            .is_none());
    }

    #[tokio::test]
    async fn local_model_delete_missing_returns_none() {
        let pool = open_memory_pool().await;
        sqlx::migrate!("./src/storage/migrations")
            .run(&pool)
            .await
            .unwrap();
        let removed = delete_local(&pool, "does-not-exist").await.unwrap();
        assert!(removed.is_none());
    }
}
