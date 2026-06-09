use crate::error::Result;
use crate::state::AppState;

#[tauri::command]
pub async fn settings_get(
    state: tauri::State<'_, AppState>,
    key: String,
) -> Result<Option<String>> {
    let row: Option<(String,)> = sqlx::query_as("SELECT value FROM settings WHERE key = ?")
        .bind(&key)
        .fetch_optional(&state.db)
        .await?;
    Ok(row.map(|(v,)| v))
}

#[tauri::command]
pub async fn settings_set(
    state: tauri::State<'_, AppState>,
    key: String,
    value: String,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO settings (key, value) VALUES (?, ?) \
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
    )
    .bind(&key)
    .bind(&value)
    .execute(&state.db)
    .await?;
    Ok(())
}
