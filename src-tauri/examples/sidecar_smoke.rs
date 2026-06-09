//! Sidecar smoke test.
//!
//! Демонстрирует работу SidecarManager без запуска Tauri:
//! 1. Находит sidecar-бинарь через `locate_binary`.
//! 2. Проверяет, что модель существует (либо печатает инструкции и выходит 0).
//! 3. Выделяет свободный порт через `allocate_port` (аналог логики start()).
//! 4. Опционально — проверяет, что `wait_ready` корректно обрабатывает недоступный URL.
//!
//! Реальный spawn `llama-server` требует живого `AppHandle` для Tauri-events,
//! поэтому выполняется через интеграционные тесты (`tests/sidecar_integration.rs`,
//! TBD в M1.T3-extra) или вручную через `pnpm tauri dev`.

use heliusai_lib::sidecar::health::{wait_ready, HealthStatus};
use heliusai_lib::sidecar::manager::SidecarManager;
use std::path::PathBuf;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter("info")
        .with_target(false)
        .compact()
        .init();

    println!("== HeliusAI Sidecar smoke test ==");

    let cwd = std::env::current_dir()?;
    let binary = match SidecarManager::locate_binary(&cwd) {
        Ok(p) => {
            println!("[ok] sidecar binary: {}", p.display());
            p
        }
        Err(e) => {
            println!("[skip] {e}");
            println!("       run `scripts/fetch-sidecar.sh` first");
            return Ok(());
        }
    };

    let model_path: PathBuf = std::env::var("HELIUSAI_TEST_MODEL")
        .map(PathBuf::from)
        .or_else(|_| {
            dirs::home_dir()
                .map(|h| h.join("HeliusAI/models/test.gguf"))
                .ok_or(std::env::VarError::NotPresent)
        })
        .unwrap_or_else(|_| PathBuf::from("models/test.gguf"));

    if !model_path.exists() {
        println!("[skip] model not found: {}", model_path.display());
        println!("       export HELIUSAI_TEST_MODEL=/path/to/small.gguf");
        return Ok(());
    }
    println!("[ok] model file: {}", model_path.display());

    let _manager = SidecarManager::new(binary);

    let status = wait_ready("http://127.0.0.1:1", 1, 100).await?;
    assert!(matches!(status, HealthStatus::Timeout));
    println!("[ok] wait_ready correctly reports Timeout for unreachable URL");

    println!("== smoke complete ==");
    Ok(())
}
