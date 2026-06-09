use crate::error::{AppError, Result};
use crate::mcp::manager::McpStatus;
use crate::mcp::types::{McpServer, McpServerConfig, McpTransport};
use crate::state::AppState;
use serde::Serialize;
use tauri::State;

#[derive(Serialize)]
pub struct McpServerView {
    pub id: String,
    pub name: String,
    pub transport: McpTransport,
    pub enabled: bool,
    pub config: McpServerConfig,
    pub status: McpStatusView,
    pub created_at: i64,
}

#[derive(Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum McpStatusView {
    Idle,
    Connecting,
    Connected { tool_count: usize },
    Failed { message: String },
    Disabled,
}

impl From<McpStatus> for McpStatusView {
    fn from(s: McpStatus) -> Self {
        match s {
            McpStatus::Idle => Self::Idle,
            McpStatus::Connecting => Self::Connecting,
            McpStatus::Connected { tool_count } => Self::Connected { tool_count },
            McpStatus::Failed { message } => Self::Failed { message },
            McpStatus::Disabled => Self::Disabled,
        }
    }
}

fn transport_to_str(t: McpTransport) -> &'static str {
    match t {
        McpTransport::Stdio => "stdio",
        McpTransport::Sse => "sse",
        McpTransport::Http => "http",
    }
}

fn parse_transport(s: &str) -> Result<McpTransport> {
    match s {
        "stdio" => Ok(McpTransport::Stdio),
        "sse" => Ok(McpTransport::Sse),
        "http" => Ok(McpTransport::Http),
        other => Err(AppError::Invalid(format!("unknown transport: {other}"))),
    }
}

#[tauri::command]
pub async fn list_mcp_servers(state: State<'_, AppState>) -> Result<Vec<McpServerView>> {
    let rows: Vec<(String, String, String, i64, String, i64)> = sqlx::query_as(
        "SELECT id, name, transport, enabled, config_json, created_at \
         FROM mcp_servers ORDER BY name",
    )
    .fetch_all(&state.db)
    .await?;
    let statuses = state.mcp.status_snapshot().await;
    let mut out = Vec::new();
    for (id, name, transport, enabled, config_json, created_at) in rows {
        let Ok(transport_enum) = parse_transport(&transport) else {
            tracing::warn!("MCP: skipping row with unknown transport '{transport}'");
            continue;
        };
        // If the stored config is broken, fall back to defaults so
        // the UI still renders the row (and the user can delete it).
        let config: McpServerConfig =
            serde_json::from_str(&config_json).unwrap_or_default();
        let status = statuses
            .get(&name)
            .cloned()
            .unwrap_or(if enabled != 0 {
                McpStatus::Idle
            } else {
                McpStatus::Disabled
            });
        out.push(McpServerView {
            id,
            name,
            transport: transport_enum,
            enabled: enabled != 0,
            config,
            status: status.into(),
            created_at,
        });
    }
    Ok(out)
}

#[tauri::command]
pub async fn add_mcp_server(
    state: State<'_, AppState>,
    name: String,
    transport: String,
    config: McpServerConfig,
) -> Result<McpServerView> {
    let transport_enum = parse_transport(&transport)?;
    let id = uuid::Uuid::now_v7().to_string();
    let now = chrono::Utc::now().timestamp();
    let config_json = serde_json::to_string(&config)
        .map_err(|e| AppError::Internal(format!("serialize config: {e}")))?;
    sqlx::query(
        "INSERT INTO mcp_servers (id, name, transport, enabled, config_json, created_at) \
         VALUES (?, ?, ?, 1, ?, ?)",
    )
    .bind(&id)
    .bind(&name)
    .bind(transport_to_str(transport_enum))
    .bind(&config_json)
    .bind(now)
    .execute(&state.db)
    .await?;

    let server = McpServer {
        id,
        name: name.clone(),
        transport: transport_enum,
        enabled: true,
        config,
        created_at: now,
    };
    state
        .mcp
        .connect_one(server.clone(), &state.tools)
        .await?;

    Ok(McpServerView {
        id: server.id,
        name: server.name.clone(),
        transport: server.transport,
        enabled: true,
        config: server.config,
        // Best-effort snapshot; the actual status will catch up
        // when `connect_one` finishes (Connected or Failed).
        status: state
            .mcp
            .status_snapshot()
            .await
            .get(&server.name)
            .cloned()
            .unwrap_or(McpStatus::Connecting)
            .into(),
        created_at: server.created_at,
    })
}

#[tauri::command]
pub async fn remove_mcp_server(state: State<'_, AppState>, name: String) -> Result<()> {
    state.mcp.disconnect(&name, &state.tools).await?;
    sqlx::query("DELETE FROM mcp_servers WHERE name = ?")
        .bind(&name)
        .execute(&state.db)
        .await?;
    Ok(())
}

async fn load_server_row(state: &State<'_, AppState>, name: &str) -> Result<McpServer> {
    let row: Option<(String, String, i64, String, i64)> = sqlx::query_as(
        "SELECT id, transport, enabled, config_json, created_at \
         FROM mcp_servers WHERE name = ?",
    )
    .bind(name)
    .fetch_optional(&state.db)
    .await?;
    let (id, transport, _enabled, config_json, created_at) = row.ok_or_else(|| {
        AppError::NotFound(format!("MCP server {name}"))
    })?;
    let transport_enum = parse_transport(&transport)?;
    let config: McpServerConfig = serde_json::from_str(&config_json).unwrap_or_default();
    Ok(McpServer {
        id,
        name: name.to_string(),
        transport: transport_enum,
        enabled: true,
        config,
        created_at,
    })
}

#[tauri::command]
pub async fn reconnect_mcp_server(state: State<'_, AppState>, name: String) -> Result<()> {
    let server = load_server_row(&state, &name).await?;
    state.mcp.connect_one(server, &state.tools).await?;
    Ok(())
}

#[tauri::command]
pub async fn toggle_mcp_server(
    state: State<'_, AppState>,
    name: String,
    enabled: bool,
) -> Result<()> {
    sqlx::query("UPDATE mcp_servers SET enabled = ? WHERE name = ?")
        .bind(if enabled { 1 } else { 0 })
        .bind(&name)
        .execute(&state.db)
        .await?;
    if enabled {
        let server = load_server_row(&state, &name).await?;
        state.mcp.connect_one(server, &state.tools).await?;
    } else {
        state.mcp.disconnect(&name, &state.tools).await?;
    }
    Ok(())
}
