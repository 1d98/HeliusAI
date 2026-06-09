use heliusai_lib::state::AppState;
use heliusai_lib::storage;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .with_target(false)
        .compact()
        .init();

    let paths = storage::paths::AppPaths::new();
    paths.ensure_all()?;
    let pool = storage::db::init(&paths.db_path).await?;
    let state = AppState::new(pool, paths);

    println!("version:        {}", state.version);
    println!("data_dir:       {}", state.paths.data_dir.to_string_lossy());
    println!("db_path:        {}", state.paths.db_path.to_string_lossy());
    println!(
        "models_dir:     {}",
        state.paths.models_dir.to_string_lossy()
    );
    println!(
        "sessions_dir:   {}",
        state.paths.sessions_dir.to_string_lossy()
    );
    println!(
        "cache_dir:      {}",
        state.paths.cache_dir.to_string_lossy()
    );
    println!("logs_dir:       {}", state.paths.logs_dir.to_string_lossy());

    Ok(())
}
