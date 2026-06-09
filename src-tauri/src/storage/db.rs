use crate::error::Result;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
use sqlx::{Row, SqlitePool};
use std::path::Path;
use std::str::FromStr;
use std::time::Duration;

const DEFAULT_PROVIDER_NAME: &str = "Local";
pub const DEFAULT_LLAMACPP_PROVIDER_ID: &str = "llamacpp-local";
pub const OLLAMA_PROVIDER_ID: &str = "ollama-local";

pub async fn init<P: AsRef<Path>>(path: P) -> Result<SqlitePool> {
    let path_str = path.as_ref().as_os_str().to_string_lossy().to_string();
    let opts = SqliteConnectOptions::from_str(&format!("sqlite://{}", path_str))?
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .busy_timeout(Duration::from_secs(5))
        .foreign_keys(true);

    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(opts)
        .await?;

    sqlx::migrate!("./src/storage/migrations")
        .run(&pool)
        .await?;
    seed_default_provider(&pool).await?;

    Ok(pool)
}

pub async fn seed_default_provider(pool: &SqlitePool) -> Result<()> {
    let now = chrono::Utc::now().timestamp();
    let models_dir = crate::storage::paths::models_dir();
    let models_dir_str = models_dir.to_string_lossy().to_string();
    let config_json = serde_json::json!({
        "modelsDir": models_dir_str,
        "ctxSize": 4096,
        "gpuLayers": "auto"
    })
    .to_string();

    // Стабильный id чтобы фронт и local_models.provider_id совпадали.
    // Используем ON CONFLICT чтобы сид был идемпотентен при изменении config.
    sqlx::query(
        "INSERT INTO providers (id, kind, name, config_json, created_at) \
         VALUES (?, ?, ?, ?, ?) \
         ON CONFLICT(id) DO UPDATE SET config_json = excluded.config_json",
    )
    .bind(DEFAULT_LLAMACPP_PROVIDER_ID)
    .bind("llamacpp")
    .bind(DEFAULT_PROVIDER_NAME)
    .bind(&config_json)
    .bind(now)
    .execute(pool)
    .await?;

    tracing::info!(
        "seeded default provider id={}",
        DEFAULT_LLAMACPP_PROVIDER_ID
    );
    Ok(())
}

pub async fn count_providers(pool: &SqlitePool) -> Result<i64> {
    let row = sqlx::query("SELECT COUNT(*) AS c FROM providers")
        .fetch_one(pool)
        .await?;
    let c: i64 = row.try_get("c")?;
    Ok(c)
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
    async fn migrations_create_all_tables() {
        let pool = open_memory_pool().await;
        sqlx::migrate!("./src/storage/migrations")
            .run(&pool)
            .await
            .expect("migrations should run");

        let tables: Vec<String> = sqlx::query_scalar::<_, String>(
            "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name",
        )
        .fetch_all(&pool)
        .await
        .expect("query tables");

        for required in [
            "providers",
            "local_models",
            "downloads",
            "sessions",
            "mcp_servers",
            "tool_permissions",
            "settings",
        ] {
            assert!(
                tables.iter().any(|t| t == required),
                "missing table {} (got {:?})",
                required,
                tables
            );
        }
    }

    #[tokio::test]
    async fn seed_is_idempotent() {
        let pool = open_memory_pool().await;
        sqlx::migrate!("./src/storage/migrations")
            .run(&pool)
            .await
            .unwrap();

        seed_default_provider(&pool).await.unwrap();
        let after_first = count_providers(&pool).await.unwrap();
        assert_eq!(after_first, 2); // llamacpp-local + ollama-local

        seed_default_provider(&pool).await.unwrap();
        let after_second = count_providers(&pool).await.unwrap();
        assert_eq!(after_second, 2, "seed must be idempotent (ON CONFLICT)");
    }
}
