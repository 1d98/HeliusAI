use crate::error::Result;
use crate::hf::downloader::{DownloadRequest, DownloadStatus, Downloader};
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{AppHandle, State};

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn start_download(
    app: AppHandle,
    downloader: State<'_, Arc<Downloader>>,
    id: String,
    hf_repo: String,
    hf_file: String,
    dest_path: String,
    hf_token: Option<String>,
    resume_from: Option<u64>,
) -> Result<()> {
    let req = DownloadRequest {
        id,
        hf_repo,
        hf_file,
        dest_path: PathBuf::from(dest_path),
        hf_token,
    };
    let downloader = downloader.inner().clone();
    downloader.enqueue(app, req, resume_from.unwrap_or(0)).await
}

#[tauri::command]
pub async fn pause_download(downloader: State<'_, Arc<Downloader>>, id: String) -> Result<()> {
    downloader.inner().pause(&id).await
}

#[tauri::command]
pub async fn resume_download(downloader: State<'_, Arc<Downloader>>, id: String) -> Result<()> {
    downloader.inner().resume(&id).await
}

#[tauri::command]
pub async fn cancel_download(downloader: State<'_, Arc<Downloader>>, id: String) -> Result<()> {
    downloader.inner().cancel(&id).await
}

#[tauri::command]
pub async fn download_status(
    downloader: State<'_, Arc<Downloader>>,
    id: String,
) -> Result<Option<DownloadStatus>> {
    Ok(downloader.inner().status(&id).await)
}
