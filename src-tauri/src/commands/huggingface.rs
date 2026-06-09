use crate::error::Result;
use crate::hf::api::SearchOpts;
use crate::state::AppState;

#[tauri::command]
pub async fn hf_search(
    state: tauri::State<'_, AppState>,
    query: Option<String>,
    library: Option<String>,
    sort: Option<String>,
    cursor: Option<String>,
    limit: Option<u32>,
) -> Result<crate::hf::api::SearchResponse> {
    let client = state.hf_client.clone();
    client
        .search(SearchOpts {
            query,
            library,
            sort,
            direction: Some(-1),
            limit: Some(limit.unwrap_or(20)),
            cursor,
            full: Some(true),
            config: None,
        })
        .await
}

#[tauri::command]
pub async fn hf_model_files(
    state: tauri::State<'_, AppState>,
    repo: String,
) -> Result<Vec<crate::hf::api::FileEntry>> {
    let client = state.hf_client.clone();
    client.model_files(&repo).await
}
