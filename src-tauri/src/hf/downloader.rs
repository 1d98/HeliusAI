use crate::error::{AppError, Result};
use crate::events;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::SqlitePool;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use tokio::fs::{File, OpenOptions};
use tokio::io::{AsyncReadExt, AsyncWriteExt, BufWriter};
use tokio::sync::{Mutex, Semaphore};

pub const PROGRESS_INTERVAL_MS: u64 = 250;
pub const MAX_CONCURRENT_DOWNLOADS: usize = 2;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadRequest {
    pub id: String,
    pub hf_repo: String,
    pub hf_file: String,
    pub dest_path: PathBuf,
    pub hf_token: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadStatus {
    pub id: String,
    pub bytes_done: u64,
    pub bytes_total: Option<u64>,
    pub speed_bps: f64,
    pub state: DownloadState,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DownloadState {
    Queued,
    Downloading,
    Paused,
    Completed,
    Failed,
    Cancelled,
}

struct ActiveDownload {
    state: Arc<Mutex<DownloadState>>,
    cancel: Arc<AtomicBool>,
    pause: Arc<AtomicBool>,
    bytes_done: Arc<Mutex<u64>>,
    bytes_total: Arc<Mutex<Option<u64>>>,
    last_error: Arc<Mutex<Option<String>>>,
}

pub struct Downloader {
    http: reqwest::Client,
    semaphore: Arc<Semaphore>,
    active: Arc<Mutex<HashMap<String, ActiveDownload>>>,
    db: Option<SqlitePool>,
}

impl Downloader {
    pub fn new() -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(60 * 60))
            .user_agent("HeliusAI/0.1.0")
            .build()
            .expect("reqwest client");
        Self {
            http,
            semaphore: Arc::new(Semaphore::new(MAX_CONCURRENT_DOWNLOADS)),
            active: Arc::new(Mutex::new(Default::default())),
            db: None,
        }
    }

    pub fn with_db(mut self, db: SqlitePool) -> Self {
        self.db = Some(db);
        self
    }

    pub async fn enqueue(
        &self,
        app: AppHandle,
        req: DownloadRequest,
        resume_from: u64,
    ) -> Result<()> {
        let state = Arc::new(Mutex::new(DownloadState::Queued));
        let cancel = Arc::new(AtomicBool::new(false));
        let pause = Arc::new(AtomicBool::new(false));
        let bytes_done = Arc::new(Mutex::new(resume_from));
        let bytes_total: Arc<Mutex<Option<u64>>> = Arc::new(Mutex::new(None));
        let last_error: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));

        // Emit Queued immediately so UI shows the entry before any byte is fetched.
        emit_progress(&app, &req, resume_from, None, 0.0, DownloadState::Queued);

        {
            let mut active = self.active.lock().await;
            active.insert(
                req.id.clone(),
                ActiveDownload {
                    state: state.clone(),
                    cancel: cancel.clone(),
                    pause: pause.clone(),
                    bytes_done: bytes_done.clone(),
                    bytes_total: bytes_total.clone(),
                    last_error: last_error.clone(),
                },
            );
        }

        let http = self.http.clone();
        let sem = self.semaphore.clone();
        let active = self.active.clone();
        let db = self.db.clone();

        tauri::async_runtime::spawn(async move {
            let _permit = sem.acquire().await.expect("semaphore closed");
            let result = run_download(
                &http,
                &app,
                &req,
                resume_from,
                state.clone(),
                cancel.clone(),
                pause.clone(),
                bytes_done.clone(),
                bytes_total.clone(),
                last_error.clone(),
                db,
            )
            .await;
            {
                let mut active = active.lock().await;
                active.remove(&req.id);
            }
            if let Err(e) = result {
                tracing::error!("download {} failed: {e}", req.id);
            }
        });
        Ok(())
    }

    pub async fn pause(&self, id: &str) -> Result<()> {
        let state_clone = {
            let active = self.active.lock().await;
            match active.get(id) {
                Some(a) => {
                    let st = *a.state.lock().await;
                    if matches!(
                        st,
                        DownloadState::Completed | DownloadState::Cancelled | DownloadState::Failed
                    ) {
                        return Ok(());
                    }
                    a.pause.clone()
                }
                None => return Ok(()),
            }
        };
        state_clone.store(true, Ordering::SeqCst);
        let active = self.active.lock().await;
        if let Some(a) = active.get(id) {
            *a.state.lock().await = DownloadState::Paused;
        }
        Ok(())
    }

    pub async fn resume(&self, id: &str) -> Result<()> {
        let pause_clone = {
            let active = self.active.lock().await;
            match active.get(id) {
                Some(a) => a.pause.clone(),
                None => return Ok(()),
            }
        };
        pause_clone.store(false, Ordering::SeqCst);
        let active = self.active.lock().await;
        if let Some(a) = active.get(id) {
            *a.state.lock().await = DownloadState::Downloading;
        }
        Ok(())
    }

    pub async fn cancel(&self, id: &str) -> Result<()> {
        let cancel_clone = {
            let active = self.active.lock().await;
            match active.get(id) {
                Some(a) => a.cancel.clone(),
                None => return Ok(()),
            }
        };
        cancel_clone.store(true, Ordering::SeqCst);
        Ok(())
    }

    pub async fn status(&self, id: &str) -> Option<DownloadStatus> {
        let active = self.active.lock().await;
        let a = active.get(id)?;
        let bytes_done = *a.bytes_done.lock().await;
        let bytes_total = *a.bytes_total.lock().await;
        let state = *a.state.lock().await;
        let error = a.last_error.lock().await.clone();
        Some(DownloadStatus {
            id: id.to_string(),
            bytes_done,
            bytes_total,
            speed_bps: 0.0,
            state,
            error,
        })
    }
}

#[allow(clippy::too_many_arguments)]
async fn run_download(
    http: &reqwest::Client,
    app: &AppHandle,
    req: &DownloadRequest,
    resume_from: u64,
    state: Arc<Mutex<DownloadState>>,
    cancel: Arc<AtomicBool>,
    pause: Arc<AtomicBool>,
    bytes_done_ref: Arc<Mutex<u64>>,
    bytes_total_ref: Arc<Mutex<Option<u64>>>,
    last_error_ref: Arc<Mutex<Option<String>>>,
    db: Option<SqlitePool>,
) -> Result<()> {
    let url = format!(
        "https://huggingface.co/{}/resolve/main/{}",
        req.hf_repo, req.hf_file
    );
    let part_path = part_path_for(&req.dest_path);

    if let Some(parent) = req.dest_path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }

    if resume_from > 0 && !part_path.exists() {
        tracing::warn!(
            "resume_from={} but part file missing at {}, starting fresh",
            resume_from,
            part_path.display()
        );
    }
    let effective_resume = if resume_from > 0 && part_path.exists() {
        resume_from
    } else {
        0
    };

    let mut builder = http.get(&url);
    if let Some(tok) = &req.hf_token {
        builder = builder.bearer_auth(tok);
    }
    if effective_resume > 0 {
        builder = builder.header(reqwest::header::RANGE, format!("bytes={effective_resume}-"));
    }

    let resp = builder
        .send()
        .await
        .map_err(|e| AppError::Internal(format!("GET {url}: {e}")))?;
    let status = resp.status();
    if !status.is_success() && status != reqwest::StatusCode::PARTIAL_CONTENT {
        return Err(AppError::Internal(format!("GET {url}: {status}")));
    }

    let bytes_total: Option<u64> = if status == reqwest::StatusCode::PARTIAL_CONTENT {
        resp.headers()
            .get(reqwest::header::CONTENT_RANGE)
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.rsplit('/').next())
            .and_then(|s| s.parse().ok())
            .or(resp.content_length())
    } else {
        resp.content_length()
    };
    *bytes_total_ref.lock().await = bytes_total;

    let file = if effective_resume > 0 {
        OpenOptions::new().append(true).open(&part_path).await?
    } else {
        File::create(&part_path).await?
    };
    let mut writer = BufWriter::new(file);
    let mut stream = resp.bytes_stream();

    let mut bytes_done = effective_resume;
    *bytes_done_ref.lock().await = bytes_done;
    let mut last_emit = Instant::now();
    let mut last_emit_bytes = bytes_done;
    let start = Instant::now();

    *state.lock().await = DownloadState::Downloading;
    emit_progress(
        app,
        req,
        bytes_done,
        bytes_total,
        0.0,
        DownloadState::Downloading,
    );

    loop {
        if cancel.load(Ordering::SeqCst) {
            drop(writer);
            let _ = tokio::fs::remove_file(&part_path).await;
            *state.lock().await = DownloadState::Cancelled;
            *last_error_ref.lock().await = Some("cancelled".to_string());
            emit_progress(
                app,
                req,
                bytes_done,
                bytes_total,
                0.0,
                DownloadState::Cancelled,
            );
            return Ok(());
        }
        if pause.load(Ordering::SeqCst) {
            *state.lock().await = DownloadState::Paused;
            emit_progress(
                app,
                req,
                bytes_done,
                bytes_total,
                0.0,
                DownloadState::Paused,
            );
            for _ in 0..30 {
                if cancel.load(Ordering::SeqCst) {
                    break;
                }
                if !pause.load(Ordering::SeqCst) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            if cancel.load(Ordering::SeqCst) {
                continue;
            }
            *state.lock().await = DownloadState::Downloading;
            last_emit = Instant::now();
            last_emit_bytes = bytes_done;
        }
        match stream.next().await {
            Some(Ok(chunk)) => {
                writer.write_all(&chunk).await?;
                bytes_done += chunk.len() as u64;
                *bytes_done_ref.lock().await = bytes_done;
                let now = Instant::now();
                if now.duration_since(last_emit) >= Duration::from_millis(PROGRESS_INTERVAL_MS) {
                    let elapsed = now.duration_since(last_emit).as_secs_f64().max(0.001);
                    let speed = bytes_done.saturating_sub(last_emit_bytes) as f64 / elapsed;
                    emit_progress(
                        app,
                        req,
                        bytes_done,
                        bytes_total,
                        speed,
                        DownloadState::Downloading,
                    );
                    last_emit = now;
                    last_emit_bytes = bytes_done;
                }
                if let Some(total) = bytes_total {
                    if bytes_done >= total {
                        break;
                    }
                }
            }
            Some(Err(e)) => {
                let msg = format!("stream: {e}");
                *last_error_ref.lock().await = Some(msg.clone());
                return Err(AppError::Internal(msg));
            }
            None => break,
        }
    }
    writer.flush().await?;
    drop(writer);

    if let Err(e) = tokio::fs::rename(&part_path, &req.dest_path).await {
        let msg = format!("rename part -> dest: {e}");
        *last_error_ref.lock().await = Some(msg.clone());
        return Err(AppError::Io(e));
    }

    let sha256_path = sha256_path_for(&req.dest_path);
    if sha256_path.exists() {
        if let Err(e) = verify_sha256(&req.dest_path, &sha256_path).await {
            let _ = tokio::fs::rename(&req.dest_path, &part_path).await;
            let msg = format!("sha256 verify: {e}");
            *last_error_ref.lock().await = Some(msg.clone());
            return Err(AppError::Internal(msg));
        }
        let _ = tokio::fs::remove_file(&sha256_path).await;
    }

    let total_elapsed = start.elapsed().as_secs_f64().max(0.001);
    let total_speed = bytes_done as f64 / total_elapsed;
    *state.lock().await = DownloadState::Completed;
    emit_progress(
        app,
        req,
        bytes_done,
        bytes_total,
        total_speed,
        DownloadState::Completed,
    );

    // Register the model in the local library so it appears in UI.
    if let Some(db) = db {
        // Determine provider: use default llamacpp-local, or read from app state if available.
        let provider_id = "llamacpp-local".to_string();
        let dest = req.dest_path.to_string_lossy().to_string();
        let hf_repo = req.hf_repo.clone();
        let hf_file = req.hf_file.clone();
        match crate::storage::models::create_or_get_local_model(
            &db,
            &provider_id,
            Some(&hf_repo),
            Some(&hf_file),
            &dest,
        )
        .await
        {
            Ok(r) => {
                if r.is_new {
                    tracing::info!(
                        "registered new local model {} ({})",
                        r.model.id,
                        r.model.display_name
                    );
                } else {
                    tracing::debug!(
                        "model already registered {} ({})",
                        r.model.id,
                        r.model.display_name
                    );
                }
                let _ = app.emit(crate::events::LOCAL_MODELS_CHANGED, ());
            }
            Err(e) => {
                tracing::error!("failed to register model {}: {e}", dest);
            }
        }
    }

    tracing::info!(
        "download {} completed: {} bytes in {:?}",
        req.id,
        bytes_done,
        start.elapsed()
    );
    Ok(())
}

fn part_path_for(dest: &Path) -> PathBuf {
    let mut s = dest.as_os_str().to_owned();
    s.push(".part");
    PathBuf::from(s)
}

fn sha256_path_for(dest: &Path) -> PathBuf {
    let mut s = dest.as_os_str().to_owned();
    s.push(".sha256");
    PathBuf::from(s)
}

fn emit_progress(
    app: &AppHandle,
    req: &DownloadRequest,
    bytes_done: u64,
    bytes_total: Option<u64>,
    speed_bps: f64,
    state: DownloadState,
) {
    let payload = DownloadStatus {
        id: req.id.clone(),
        bytes_done,
        bytes_total,
        speed_bps,
        state,
        error: None,
    };
    let _ = app.emit(events::DOWNLOAD_PROGRESS, payload);
}

async fn verify_sha256(file: &Path, sha256_file: &Path) -> Result<()> {
    let contents = tokio::fs::read_to_string(sha256_file).await?;
    let expected = contents
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_lowercase();
    let expected_bytes =
        hex::decode(&expected).map_err(|e| AppError::Internal(format!("sha256 hex: {e}")))?;
    let mut hasher = Sha256::new();
    let mut f = File::open(file).await?;
    let mut buf = vec![0u8; 1024 * 1024];
    loop {
        let n = f.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let actual = hasher.finalize();
    if actual.as_slice() != expected_bytes.as_slice() {
        return Err(AppError::Internal(format!(
            "sha256 mismatch: expected {}, got {}",
            expected,
            hex::encode(actual.as_slice())
        )));
    }
    Ok(())
}

impl Default for Downloader {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::{part_path_for, sha256_path_for, verify_sha256, DownloadState};
    use sha2::{Digest, Sha256};
    use std::path::PathBuf;

    #[test]
    fn part_path_appends_part() {
        let p = PathBuf::from("/tmp/model.gguf");
        assert_eq!(part_path_for(&p), PathBuf::from("/tmp/model.gguf.part"));
    }

    #[test]
    fn sha256_path_appends_sha256() {
        let p = PathBuf::from("/tmp/model.gguf");
        assert_eq!(sha256_path_for(&p), PathBuf::from("/tmp/model.gguf.sha256"));
    }

    #[tokio::test]
    async fn verify_sha256_matches() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("f.bin");
        tokio::fs::write(&file, b"hello world").await.unwrap();

        let mut h = Sha256::new();
        h.update(b"hello world");
        let digest = h.finalize();
        let hex_str = format!("{}  f.bin\n", hex::encode(digest.as_slice()));
        let sha = tmp.path().join("f.bin.sha256");
        tokio::fs::write(&sha, &hex_str).await.unwrap();

        verify_sha256(&file, &sha).await.unwrap();
    }

    #[tokio::test]
    async fn verify_sha256_mismatch_errors() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("f.bin");
        tokio::fs::write(&file, b"hello world").await.unwrap();
        let sha = tmp.path().join("f.bin.sha256");
        tokio::fs::write(
            &sha,
            "0000000000000000000000000000000000000000000000000000000000000000 f.bin\n",
        )
        .await
        .unwrap();
        let result = verify_sha256(&file, &sha).await;
        assert!(result.is_err());
    }

    #[test]
    fn download_state_serialization_lowercase() {
        assert_eq!(
            serde_json::to_string(&DownloadState::Downloading).unwrap(),
            "\"downloading\""
        );
        assert_eq!(
            serde_json::to_string(&DownloadState::Paused).unwrap(),
            "\"paused\""
        );
        assert_eq!(
            serde_json::to_string(&DownloadState::Completed).unwrap(),
            "\"completed\""
        );
    }

    #[tokio::test]
    async fn pause_resume_cancel_no_deadlock() {
        use crate::hf::downloader::Downloader;
        use std::time::Duration;
        let downloader = Downloader::new();
        // Эти вызовы на несуществующем id не должны зависнуть.
        // Если бы cancel/pause/resume держали self.active Mutex пока лочат
        // вложенный sub-state Mutex — была бы гонка с run_download.
        let _ = tokio::time::timeout(Duration::from_secs(2), downloader.pause("nonexistent"))
            .await
            .expect("pause deadlocked");
        let _ = tokio::time::timeout(Duration::from_secs(2), downloader.cancel("nonexistent"))
            .await
            .expect("cancel deadlocked");
        let _ = tokio::time::timeout(Duration::from_secs(2), downloader.resume("nonexistent"))
            .await
            .expect("resume deadlocked");
    }
}
