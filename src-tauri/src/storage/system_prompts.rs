use crate::error::{AppError, Result};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use uuid::Uuid;

/// User-defined system prompt preset (M7+).
///
/// Built-in presets (default/coder/translator/analyzer) live in code;
/// only *custom* presets are persisted here. The frontend merges the
/// two lists when rendering the picker.
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct SystemPromptPreset {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub body: String,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NewSystemPromptPreset {
    pub name: String,
    pub description: Option<String>,
    pub body: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateSystemPromptPreset {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub body: String,
}

fn validate_name(name: &str) -> Result<()> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(AppError::Invalid("preset name cannot be empty".into()));
    }
    if trimmed.len() > 64 {
        return Err(AppError::Invalid("preset name too long (max 64)".into()));
    }
    Ok(())
}

fn validate_body(body: &str) -> Result<()> {
    if body.trim().is_empty() {
        return Err(AppError::Invalid("preset body cannot be empty".into()));
    }
    if body.len() > 32_768 {
        return Err(AppError::Invalid(
            "preset body too long (max 32 KiB)".into(),
        ));
    }
    Ok(())
}

pub async fn list(pool: &SqlitePool) -> Result<Vec<SystemPromptPreset>> {
    let rows = sqlx::query_as::<_, SystemPromptPreset>(
        "SELECT id, name, description, body, created_at, updated_at \
         FROM system_prompts ORDER BY updated_at DESC",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

pub async fn get(pool: &SqlitePool, id: &str) -> Result<Option<SystemPromptPreset>> {
    let row = sqlx::query_as::<_, SystemPromptPreset>(
        "SELECT id, name, description, body, created_at, updated_at \
         FROM system_prompts WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(row)
}

pub async fn create(pool: &SqlitePool, input: NewSystemPromptPreset) -> Result<SystemPromptPreset> {
    validate_name(&input.name)?;
    validate_body(&input.body)?;
    let id = Uuid::now_v7().to_string();
    let now = Utc::now().timestamp();
    let description = input
        .description
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let result = sqlx::query(
        "INSERT INTO system_prompts (id, name, description, body, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(input.name.trim())
    .bind(description)
    .bind(&input.body)
    .bind(now)
    .bind(now)
    .execute(pool)
    .await;
    if let Err(e) = result {
        if let sqlx::Error::Database(dbe) = &e {
            if dbe.code().as_deref() == Some("2067") || dbe.message().contains("UNIQUE") {
                return Err(AppError::Invalid(format!(
                    "preset with name '{}' already exists",
                    input.name.trim()
                )));
            }
        }
        return Err(e.into());
    }
    Ok(SystemPromptPreset {
        id,
        name: input.name.trim().to_string(),
        description: description.map(str::to_string),
        body: input.body,
        created_at: now,
        updated_at: now,
    })
}

pub async fn update(
    pool: &SqlitePool,
    input: UpdateSystemPromptPreset,
) -> Result<SystemPromptPreset> {
    validate_name(&input.name)?;
    validate_body(&input.body)?;
    let description = input
        .description
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let now = Utc::now().timestamp();
    let result = sqlx::query(
        "UPDATE system_prompts SET name = ?, description = ?, body = ?, updated_at = ? \
         WHERE id = ?",
    )
    .bind(input.name.trim())
    .bind(description)
    .bind(&input.body)
    .bind(now)
    .bind(&input.id)
    .execute(pool)
    .await;
    if let Err(e) = result {
        if let sqlx::Error::Database(dbe) = &e {
            if dbe.code().as_deref() == Some("2067") || dbe.message().contains("UNIQUE") {
                return Err(AppError::Invalid(format!(
                    "preset with name '{}' already exists",
                    input.name.trim()
                )));
            }
        }
        return Err(e.into());
    }
    get(pool, &input.id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("preset {}", input.id)))
}

pub async fn delete(pool: &SqlitePool, id: &str) -> Result<()> {
    let affected = sqlx::query("DELETE FROM system_prompts WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await?
        .rows_affected();
    if affected == 0 {
        return Err(AppError::NotFound(format!("preset {id}")));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::sqlite::SqlitePoolOptions;

    async fn fresh_pool() -> SqlitePool {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("in-memory sqlite");
        sqlx::migrate!("./src/storage/migrations")
            .run(&pool)
            .await
            .expect("migrations");
        pool
    }

    fn sample(name: &str, body: &str) -> NewSystemPromptPreset {
        NewSystemPromptPreset {
            name: name.to_string(),
            description: Some("desc".to_string()),
            body: body.to_string(),
        }
    }

    #[tokio::test]
    async fn create_list_update_delete_roundtrip() {
        let pool = fresh_pool().await;

        let created = create(
            &pool,
            sample(
                "My reviewer",
                "Act as a code reviewer with strict standards.",
            ),
        )
        .await
        .expect("create");
        assert_eq!(created.name, "My reviewer");
        assert_eq!(created.description.as_deref(), Some("desc"));

        let all = list(&pool).await.expect("list");
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].id, created.id);

        let updated = update(
            &pool,
            UpdateSystemPromptPreset {
                id: created.id.clone(),
                name: "My reviewer v2".into(),
                description: None,
                body: "Act as a strict code reviewer.".into(),
            },
        )
        .await
        .expect("update");
        assert_eq!(updated.name, "My reviewer v2");
        assert!(updated.description.is_none());
        assert!(updated.updated_at >= created.updated_at);

        delete(&pool, &created.id).await.expect("delete");
        assert!(list(&pool).await.expect("list2").is_empty());
        assert!(delete(&pool, &created.id).await.is_err());
    }

    #[tokio::test]
    async fn rejects_empty_name_and_body() {
        let pool = fresh_pool().await;
        let err = create(&pool, sample("", "body")).await.unwrap_err();
        assert!(err.to_string().to_lowercase().contains("name"));

        let err = create(&pool, sample("ok", "")).await.unwrap_err();
        assert!(err.to_string().to_lowercase().contains("body"));
    }

    #[tokio::test]
    async fn rejects_duplicate_name() {
        let pool = fresh_pool().await;
        create(&pool, sample("dup", "one")).await.expect("first");
        let err = create(&pool, sample("dup", "two")).await.unwrap_err();
        assert!(err.to_string().to_lowercase().contains("already exists"));
    }
}
