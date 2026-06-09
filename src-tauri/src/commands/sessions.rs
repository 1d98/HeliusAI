use crate::error::Result;
use crate::state::AppState;
use crate::storage::paths::AppPaths;
use crate::storage::sessions as sessions_storage;
use crate::storage::sessions::{ChatMessage, Session};
use tauri::AppHandle;
use tauri::Emitter;

#[tauri::command]
pub async fn list_sessions(
    state: tauri::State<'_, AppState>,
    include_archived: bool,
) -> Result<Vec<Session>> {
    sessions_storage::list(&state.db, include_archived).await
}

#[tauri::command]
pub async fn get_session(state: tauri::State<'_, AppState>, id: String) -> Result<Option<Session>> {
    sessions_storage::get(&state.db, &id).await
}

#[tauri::command]
pub async fn create_session(
    state: tauri::State<'_, AppState>,
    app: AppHandle,
    title: String,
    provider_id: String,
    model_id: String,
    system_prompt: Option<String>,
) -> Result<Session> {
    let session = sessions_storage::create(
        &state.db,
        &title,
        &provider_id,
        &model_id,
        system_prompt.as_deref(),
    )
    .await?;
    let _ = app.emit(crate::events::SESSIONS_CHANGED, ());
    Ok(session)
}

#[tauri::command]
pub async fn update_session(
    state: tauri::State<'_, AppState>,
    app: AppHandle,
    id: String,
    title: Option<String>,
    system_prompt: Option<String>,
) -> Result<()> {
    sessions_storage::update(&state.db, &id, title.as_deref(), system_prompt.as_deref()).await?;
    let _ = app.emit(crate::events::SESSIONS_CHANGED, ());
    Ok(())
}

#[tauri::command]
pub async fn pin_session(
    state: tauri::State<'_, AppState>,
    app: AppHandle,
    id: String,
    pinned: bool,
) -> Result<()> {
    sessions_storage::set_pinned(&state.db, &id, pinned).await?;
    let _ = app.emit(crate::events::SESSIONS_CHANGED, ());
    Ok(())
}

#[tauri::command]
pub async fn archive_session(
    state: tauri::State<'_, AppState>,
    app: AppHandle,
    id: String,
    archived: bool,
) -> Result<()> {
    sessions_storage::set_archived(&state.db, &id, archived).await?;
    let _ = app.emit(crate::events::SESSIONS_CHANGED, ());
    Ok(())
}

#[tauri::command]
pub async fn delete_session(
    state: tauri::State<'_, AppState>,
    app: AppHandle,
    id: String,
) -> Result<()> {
    sessions_storage::delete(&state.db, &id).await?;
    let _ = app.emit(crate::events::SESSIONS_CHANGED, ());
    Ok(())
}

#[tauri::command]
pub async fn list_messages(
    state: tauri::State<'_, AppState>,
    session_id: String,
) -> Result<Vec<ChatMessage>> {
    let paths: &AppPaths = &state.paths;
    sessions_storage::load_messages(paths, &session_id).await
}

#[tauri::command]
pub async fn append_message(
    state: tauri::State<'_, AppState>,
    session_id: String,
    message: ChatMessage,
) -> Result<()> {
    let paths: &AppPaths = &state.paths;
    sessions_storage::append_message(&state.db, paths, &session_id, &message).await
}
