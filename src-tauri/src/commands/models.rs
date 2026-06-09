use crate::error::Result;
use crate::state::AppState;
use crate::storage::db::DEFAULT_LLAMACPP_PROVIDER_ID;
use crate::storage::models as models_storage;
use crate::storage::models::LocalModel;
use serde::Serialize;
use std::path::PathBuf;
use tauri::Emitter;

#[tauri::command]
pub async fn list_local_models(state: tauri::State<'_, AppState>) -> Result<Vec<LocalModel>> {
    models_storage::list_local(&state.db).await
}

#[tauri::command]
pub async fn get_local_model(
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<Option<LocalModel>> {
    models_storage::get_local_by_id(&state.db, &id).await
}

#[tauri::command]
pub async fn delete_local_model(state: tauri::State<'_, AppState>, id: String) -> Result<()> {
    let removed = models_storage::delete_local(&state.db, &id).await?;
    if removed.is_none() {
        return Err(crate::error::AppError::NotFound(format!("model id={id}")));
    }
    Ok(())
}

#[tauri::command]
pub async fn register_model(
    state: tauri::State<'_, AppState>,
    app: tauri::AppHandle,
    provider_id: String,
    hf_repo: Option<String>,
    hf_file: Option<String>,
    file_path: String,
) -> Result<LocalModel> {
    let pid = if provider_id.trim().is_empty() {
        DEFAULT_LLAMACPP_PROVIDER_ID.to_string()
    } else {
        provider_id
    };
    let result = models_storage::create_or_get_local_model(
        &state.db,
        &pid,
        hf_repo.as_deref(),
        hf_file.as_deref(),
        &file_path,
    )
    .await?;
    let _ = app.emit(crate::events::LOCAL_MODELS_CHANGED, ());
    Ok(result.model)
}

#[derive(Debug, Clone, Serialize)]
pub struct ScanResult {
    pub scanned_dir: String,
    pub added: Vec<LocalModel>,
    pub already_known: Vec<String>,
    pub failed: Vec<ScanFailure>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ScanFailure {
    pub path: String,
    pub error: String,
}

/// Сканирует директорию моделей и регистрирует все найденные `.gguf` файлы,
/// которых ещё нет в БД. Уже зарегистрированные пропускаются (idempotent).
/// Также принимает список дополнительных путей (из drag-and-drop).
#[tauri::command]
pub async fn scan_models_dir(
    state: tauri::State<'_, AppState>,
    app: tauri::AppHandle,
    extra_paths: Option<Vec<String>>,
) -> Result<ScanResult> {
    let mut added = Vec::new();
    let mut already_known: Vec<String> = Vec::new();
    let mut failed = Vec::new();
    let mut to_scan: Vec<PathBuf> = Vec::new();

    // Папка моделей по умолчанию
    let models_dir = state.paths.models_dir.clone();
    to_scan.push(models_dir.clone());

    // Дополнительные пути (drag-and-drop файлов или папок)
    if let Some(paths) = extra_paths {
        for p in paths {
            to_scan.push(PathBuf::from(p));
        }
    }

    // Сканируем все пути параллельно
    let mut tasks = Vec::new();
    let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(4));
    for path in to_scan {
        let sem = sem.clone();
        tasks.push(tokio::spawn(async move {
            let _permit = sem.acquire().await.ok()?;
            scan_dir_for_gguf(&path).await
        }));
    }
    let mut all_files: Vec<PathBuf> = Vec::new();
    for t in tasks {
        if let Ok(Some(mut files)) = t.await {
            all_files.append(&mut files);
        }
    }

    // Регистрируем каждую модель
    for path in all_files {
        let path_str = path.to_string_lossy().to_string();
        match models_storage::create_or_get_local_model(
            &state.db,
            DEFAULT_LLAMACPP_PROVIDER_ID,
            None,
            None,
            &path_str,
        )
        .await
        {
            Ok(r) => {
                if r.is_new {
                    added.push(r.model);
                } else {
                    already_known.push(r.model.display_name);
                }
            }
            Err(e) => failed.push(ScanFailure {
                path: path_str.clone(),
                error: format!("{e}"),
            }),
        }
    }

    // Эмитим событие чтобы UI обновился
    let _ = app.emit(crate::events::LOCAL_MODELS_CHANGED, ());

    Ok(ScanResult {
        scanned_dir: models_dir.to_string_lossy().to_string(),
        added,
        already_known,
        failed,
    })
}

/// Рекурсивно находит `.gguf` файлы в директории (включая подпапки, depth-limited).
async fn scan_dir_for_gguf(dir: &std::path::Path) -> Option<Vec<PathBuf>> {
    let dir = dir.to_path_buf();
    let result = tokio::task::spawn_blocking(move || {
        let mut out = Vec::new();
        walk_dir_sync(&dir, &mut out, 0, 4);
        out
    })
    .await
    .ok()?;
    Some(result)
}

fn walk_dir_sync(dir: &std::path::Path, out: &mut Vec<PathBuf>, depth: u32, max_depth: u32) {
    if depth > max_depth {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            if path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("gguf"))
                .unwrap_or(false)
            {
                out.push(path);
            }
        } else if path.is_dir() {
            // Пропускаем скрытые папки (.git, .cache, и т.д.)
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if name.starts_with('.') {
                    continue;
                }
            }
            walk_dir_sync(&path, out, depth + 1, max_depth);
        }
    }
}
