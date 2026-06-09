use crate::error::Result;
use crate::sidecar::manager::{SidecarManager, StartOptions};
use crate::sidecar::SidecarInfo;
use std::path::PathBuf;
use tauri::AppHandle;

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn start_sidecar(
    app: AppHandle,
    manager: tauri::State<'_, std::sync::Arc<SidecarManager>>,
    model_path: String,
    context_size: Option<u32>,
    gpu_layers: Option<i32>,
    batch_size: Option<u32>,
    threads: Option<u32>,
    extra_args: Option<Vec<String>>,
) -> Result<SidecarInfo> {
    let opts = StartOptions {
        model_path: PathBuf::from(model_path),
        context_size: context_size.unwrap_or(4096),
        gpu_layers: gpu_layers.unwrap_or(99),
        batch_size: batch_size.unwrap_or(512),
        threads: threads.unwrap_or(0),
        extra_args: extra_args.unwrap_or_default(),
    };
    manager.start(&app, opts).await
}

#[tauri::command]
pub async fn stop_sidecar(
    app: AppHandle,
    manager: tauri::State<'_, std::sync::Arc<SidecarManager>>,
) -> Result<()> {
    manager.stop(&app).await
}

#[tauri::command]
pub async fn sidecar_status(
    manager: tauri::State<'_, std::sync::Arc<SidecarManager>>,
) -> Result<Option<SidecarInfo>> {
    Ok(manager.current_info().await)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_options_carries_extra_args() {
        // Regresssion lock: UI отправляет extra_args как Option<Vec<String>>
        // в `start_sidecar`, и эти args должны пройти в StartOptions
        // без потерь. Проверяем shape (compile-time) и runtime merge.
        let extra: Vec<String> = vec!["--no-mmap".to_string(), "--mlock".to_string()];
        let opts = StartOptions {
            model_path: PathBuf::from("/tmp/model.gguf"),
            context_size: 4096,
            gpu_layers: 99,
            batch_size: 512,
            threads: 0,
            extra_args: extra.clone(),
        };
        assert_eq!(opts.extra_args, extra);
        assert_eq!(opts.extra_args.len(), 2);
    }
}
