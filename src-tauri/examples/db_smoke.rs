use heliusai_lib::storage;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    storage::paths::ensure_data_dir()?;
    let db_path = storage::paths::db_path();
    println!("db path: {:?}", db_path);

    let pool = storage::db::init(&db_path).await?;
    let count = storage::db::count_providers(&pool).await?;
    println!("Provider count: {}", count);

    let rows = sqlx::query_as::<_, (String, String)>("SELECT id, name FROM providers")
        .fetch_all(&pool)
        .await?;
    for (id, name) in rows {
        println!("  - {} ({})", name, id);
    }

    Ok(())
}
