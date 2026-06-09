use crate::error::Result;
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PermissionDecision {
    /// The user granted the tool permanent permission — bypass the
    /// approval dialog for this tool.
    Always,
    /// Ask the user each time the tool is called.
    Ask,
    /// The user explicitly forbade the tool — fail without showing
    /// a dialog.
    Deny,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolPermissions {
    pub tool_id: String,
    pub scope: PermissionDecision,
    /// Optional JSON constraints (allowed_paths, max_bytes, etc.).
    /// Interpretation is tool-specific.
    #[serde(default)]
    pub constraints: serde_json::Value,
}

impl ToolPermissions {
    pub async fn get(db: &SqlitePool, tool_id: &str) -> Result<Option<Self>> {
        let row: Option<(String, String, Option<String>)> = sqlx::query_as(
            "SELECT tool_id, scope, constraints_json FROM tool_permissions WHERE tool_id = ?",
        )
        .bind(tool_id)
        .fetch_optional(db)
        .await?;
        let Some((id, scope, constraints)) = row else {
            return Ok(None);
        };
        let scope = match scope.as_str() {
            "always" => PermissionDecision::Always,
            "ask" => PermissionDecision::Ask,
            "deny" => PermissionDecision::Deny,
            other => {
                return Err(crate::error::AppError::Internal(format!(
                    "unknown permission scope '{other}'"
                )))
            }
        };
        let constraints = constraints
            .as_deref()
            .map(serde_json::from_str)
            .transpose()
            .map_err(|e| {
                crate::error::AppError::Internal(format!("invalid constraints_json: {e}"))
            })?
            .unwrap_or(serde_json::Value::Null);
        Ok(Some(Self {
            tool_id: id,
            scope,
            constraints,
        }))
    }

    pub async fn set(&self, db: &SqlitePool) -> Result<()> {
        let scope = match self.scope {
            PermissionDecision::Always => "always",
            PermissionDecision::Ask => "ask",
            PermissionDecision::Deny => "deny",
        };
        let constraints =
            serde_json::to_string(&self.constraints).unwrap_or_else(|_| "null".to_string());
        sqlx::query(
            "INSERT INTO tool_permissions (tool_id, scope, constraints_json) \
             VALUES (?, ?, ?) \
             ON CONFLICT(tool_id) DO UPDATE SET \
             scope = excluded.scope, \
             constraints_json = excluded.constraints_json",
        )
        .bind(&self.tool_id)
        .bind(scope)
        .bind(&constraints)
        .execute(db)
        .await?;
        Ok(())
    }

    pub async fn delete(db: &SqlitePool, tool_id: &str) -> Result<()> {
        sqlx::query("DELETE FROM tool_permissions WHERE tool_id = ?")
            .bind(tool_id)
            .execute(db)
            .await?;
        Ok(())
    }
}

/// Returns the permission decision for `tool_id` from the DB.
/// - If a row exists -> return that decision.
/// - If no row -> default to `Ask`.
pub async fn check(db: &SqlitePool, tool_id: &str) -> Result<PermissionDecision> {
    match ToolPermissions::get(db, tool_id).await? {
        Some(p) => Ok(p.scope),
        None => Ok(PermissionDecision::Ask),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
    use std::str::FromStr;

    async fn open_memory_pool() -> SqlitePool {
        let opts = SqliteConnectOptions::from_str("sqlite::memory:")
            .unwrap()
            .journal_mode(SqliteJournalMode::Wal);
        SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(opts)
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn default_decision_is_ask() {
        let pool = open_memory_pool().await;
        sqlx::migrate!("./src/storage/migrations")
            .run(&pool)
            .await
            .unwrap();
        let d = check(&pool, "read_file").await.unwrap();
        assert_eq!(d, PermissionDecision::Ask);
    }

    #[tokio::test]
    async fn set_then_get() {
        let pool = open_memory_pool().await;
        sqlx::migrate!("./src/storage/migrations")
            .run(&pool)
            .await
            .unwrap();
        ToolPermissions {
            tool_id: "read_file".into(),
            scope: PermissionDecision::Always,
            constraints: json!({"allowed_paths": ["/Users/me/notes"]}),
        }
        .set(&pool)
        .await
        .unwrap();
        let p = ToolPermissions::get(&pool, "read_file")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(p.scope, PermissionDecision::Always);
        assert_eq!(p.constraints, json!({"allowed_paths": ["/Users/me/notes"]}));
    }

    #[tokio::test]
    async fn set_overwrites_existing() {
        let pool = open_memory_pool().await;
        sqlx::migrate!("./src/storage/migrations")
            .run(&pool)
            .await
            .unwrap();
        ToolPermissions {
            tool_id: "shell".into(),
            scope: PermissionDecision::Ask,
            constraints: json!(null),
        }
        .set(&pool)
        .await
        .unwrap();
        ToolPermissions {
            tool_id: "shell".into(),
            scope: PermissionDecision::Deny,
            constraints: json!(null),
        }
        .set(&pool)
        .await
        .unwrap();
        assert_eq!(
            check(&pool, "shell").await.unwrap(),
            PermissionDecision::Deny
        );
    }

    #[tokio::test]
    async fn delete_removes_permission() {
        let pool = open_memory_pool().await;
        sqlx::migrate!("./src/storage/migrations")
            .run(&pool)
            .await
            .unwrap();
        ToolPermissions {
            tool_id: "read_file".into(),
            scope: PermissionDecision::Deny,
            constraints: json!(null),
        }
        .set(&pool)
        .await
        .unwrap();
        ToolPermissions::delete(&pool, "read_file").await.unwrap();
        assert_eq!(
            check(&pool, "read_file").await.unwrap(),
            PermissionDecision::Ask
        );
    }
}
