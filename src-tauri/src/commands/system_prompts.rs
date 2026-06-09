use crate::error::Result;
use crate::state::AppState;
use crate::storage::system_prompts::{
    self, NewSystemPromptPreset, SystemPromptPreset as DbPreset, UpdateSystemPromptPreset,
};
use serde::Serialize;

#[derive(Serialize)]
pub struct PresetView {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub body: String,
    pub created_at: i64,
    pub updated_at: i64,
}

impl From<DbPreset> for PresetView {
    fn from(p: DbPreset) -> Self {
        Self {
            id: p.id,
            name: p.name,
            description: p.description,
            body: p.body,
            created_at: p.created_at,
            updated_at: p.updated_at,
        }
    }
}

#[tauri::command]
pub async fn list_system_prompts(
    state: tauri::State<'_, AppState>,
) -> Result<Vec<PresetView>> {
    let rows = system_prompts::list(&state.db).await?;
    Ok(rows.into_iter().map(PresetView::from).collect())
}

#[tauri::command]
pub async fn add_system_prompt(
    state: tauri::State<'_, AppState>,
    name: String,
    description: Option<String>,
    body: String,
) -> Result<PresetView> {
    let created = system_prompts::create(
        &state.db,
        NewSystemPromptPreset {
            name,
            description,
            body,
        },
    )
    .await?;
    Ok(created.into())
}

#[tauri::command]
pub async fn update_system_prompt(
    state: tauri::State<'_, AppState>,
    id: String,
    name: String,
    description: Option<String>,
    body: String,
) -> Result<PresetView> {
    let updated = system_prompts::update(
        &state.db,
        UpdateSystemPromptPreset {
            id,
            name,
            description,
            body,
        },
    )
    .await?;
    Ok(updated.into())
}

#[tauri::command]
pub async fn delete_system_prompt(state: tauri::State<'_, AppState>, id: String) -> Result<()> {
    system_prompts::delete(&state.db, &id).await
}
