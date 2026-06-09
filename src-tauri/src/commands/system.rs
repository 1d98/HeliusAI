use crate::error::Result;
use crate::state::AppState;
use serde::Serialize;

#[derive(Serialize)]
pub struct AppInfo {
    pub version: String,
    pub data_dir: String,
    pub db_path: String,
    pub models_dir: String,
    pub sessions_dir: String,
}

#[tauri::command]
pub async fn get_app_info(state: tauri::State<'_, AppState>) -> Result<AppInfo> {
    Ok(AppInfo {
        version: state.version.to_string(),
        data_dir: state.paths.data_dir.to_string_lossy().to_string(),
        db_path: state.paths.db_path.to_string_lossy().to_string(),
        models_dir: state.paths.models_dir.to_string_lossy().to_string(),
        sessions_dir: state.paths.sessions_dir.to_string_lossy().to_string(),
    })
}

#[tauri::command]
pub async fn check_first_run(state: tauri::State<'_, AppState>) -> Result<bool> {
    let row: Option<(String,)> =
        sqlx::query_as("SELECT value FROM settings WHERE key = 'first_run_done'")
            .fetch_optional(&state.db)
            .await?;
    Ok(row.is_none())
}

#[tauri::command]
pub async fn set_first_run_done(state: tauri::State<'_, AppState>) -> Result<()> {
    sqlx::query(
        "INSERT INTO settings (key, value) VALUES ('first_run_done', '1') \
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
    )
    .execute(&state.db)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::paths::AppPaths;
    use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
    use std::str::FromStr;

    async fn open_memory_pool() -> sqlx::SqlitePool {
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
    async fn app_info_reflects_state() {
        let pool = open_memory_pool().await;
        sqlx::migrate!("./src/storage/migrations")
            .run(&pool)
            .await
            .unwrap();

        let tmp = tempfile::tempdir().unwrap();
        let paths = AppPaths {
            data_dir: tmp.path().join("data"),
            db_path: tmp.path().join("data").join("db.sqlite"),
            models_dir: tmp.path().join("data").join("models"),
            sessions_dir: tmp.path().join("data").join("sessions"),
            cache_dir: tmp.path().join("data").join("cache"),
            logs_dir: tmp.path().join("data").join("logs"),
        };
        paths.ensure_all().unwrap();

        let state = AppState::new(pool, paths.clone());
        let info = build_app_info(&state);

        assert!(!info.version.is_empty(), "version should be present");
        assert_eq!(info.data_dir, paths.data_dir.to_string_lossy());
        assert_eq!(info.db_path, paths.db_path.to_string_lossy());
        assert_eq!(info.models_dir, paths.models_dir.to_string_lossy());
        assert_eq!(info.sessions_dir, paths.sessions_dir.to_string_lossy());
    }

    #[tokio::test]
    async fn first_run_flag_toggles() {
        let pool = open_memory_pool().await;
        sqlx::migrate!("./src/storage/migrations")
            .run(&pool)
            .await
            .unwrap();

        let tmp = tempfile::tempdir().unwrap();
        let paths = AppPaths {
            data_dir: tmp.path().join("data"),
            db_path: tmp.path().join("data").join("db.sqlite"),
            models_dir: tmp.path().join("data").join("models"),
            sessions_dir: tmp.path().join("data").join("sessions"),
            cache_dir: tmp.path().join("data").join("cache"),
            logs_dir: tmp.path().join("data").join("logs"),
        };
        paths.ensure_all().unwrap();
        let state = AppState::new(pool, paths);

        let before = check_first_run(&state.db).await;
        assert!(before, "fresh DB must report first run");

        set_first_run_done_in(&state.db).await;
        let after = check_first_run(&state.db).await;
        assert!(!after, "after marking done, must report not-first-run");
    }

    fn build_app_info(state: &AppState) -> AppInfo {
        AppInfo {
            version: state.version.to_string(),
            data_dir: state.paths.data_dir.to_string_lossy().to_string(),
            db_path: state.paths.db_path.to_string_lossy().to_string(),
            models_dir: state.paths.models_dir.to_string_lossy().to_string(),
            sessions_dir: state.paths.sessions_dir.to_string_lossy().to_string(),
        }
    }

    async fn check_first_run(db: &sqlx::SqlitePool) -> bool {
        let row: Option<(String,)> =
            sqlx::query_as("SELECT value FROM settings WHERE key = 'first_run_done'")
                .fetch_optional(db)
                .await
                .unwrap();
        row.is_none()
    }

    async fn set_first_run_done_in(db: &sqlx::SqlitePool) {
        sqlx::query(
            "INSERT INTO settings (key, value) VALUES ('first_run_done', '1') \
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        )
        .execute(db)
        .await
        .unwrap();
    }
}
