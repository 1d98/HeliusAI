use crate::error::Result;
use crate::state::AppState;
use crate::tools::permissions::{PermissionDecision, ToolPermissions};
use serde::Serialize;

#[derive(Serialize)]
pub struct PermissionView {
    pub tool_id: String,
    pub scope: String,
    pub constraints: serde_json::Value,
}

#[tauri::command]
pub async fn list_tool_permissions(
    state: tauri::State<'_, AppState>,
) -> Result<Vec<PermissionView>> {
    let rows: Vec<(String, String, Option<String>)> =
        sqlx::query_as("SELECT tool_id, scope, constraints_json FROM tool_permissions")
            .fetch_all(&state.db)
            .await?;
    let out = rows
        .into_iter()
        .map(|(id, scope, constraints)| {
            let constraints = constraints
                .as_deref()
                .and_then(|s| serde_json::from_str(s).ok())
                .unwrap_or(serde_json::Value::Null);
            PermissionView {
                tool_id: id,
                scope,
                constraints,
            }
        })
        .collect();
    Ok(out)
}

#[tauri::command]
pub async fn set_tool_permission(
    state: tauri::State<'_, AppState>,
    tool_id: String,
    scope: String,
    constraints: Option<serde_json::Value>,
) -> Result<()> {
    let scope = match scope.as_str() {
        "always" => PermissionDecision::Always,
        "ask" => PermissionDecision::Ask,
        "deny" => PermissionDecision::Deny,
        other => {
            return Err(crate::error::AppError::Invalid(format!(
                "unknown scope '{other}'"
            )))
        }
    };
    ToolPermissions {
        tool_id,
        scope,
        constraints: constraints.unwrap_or(serde_json::Value::Null),
    }
    .set(&state.db)
    .await
}

#[tauri::command]
pub async fn delete_tool_permission(
    state: tauri::State<'_, AppState>,
    tool_id: String,
) -> Result<()> {
    ToolPermissions::delete(&state.db, &tool_id).await
}

#[tauri::command]
pub async fn reset_tool_permissions(state: tauri::State<'_, AppState>) -> Result<()> {
    sqlx::query("DELETE FROM tool_permissions")
        .execute(&state.db)
        .await?;
    Ok(())
}
