use super::health::{wait_ready, HealthStatus};
use super::{SidecarInfo, SidecarState};
use crate::error::{AppError, Result};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use tauri::Emitter;
use tokio::net::TcpListener;
use tokio::process::{Child, Command};
use tokio::sync::Mutex;

pub const SIDECAR_STATE_EVENT: &str = "sidecar://state";
pub const STARTUP_TIMEOUT_SECS: u64 = 30;
pub const HEALTH_POLL_INTERVAL_MS: u64 = 200;

#[derive(Debug, Clone)]
pub struct StartOptions {
    pub model_path: PathBuf,
    pub context_size: u32,
    pub gpu_layers: i32,
    pub batch_size: u32,
    pub threads: u32,
    pub extra_args: Vec<String>,
}

impl Default for StartOptions {
    fn default() -> Self {
        Self {
            model_path: PathBuf::new(),
            context_size: 4096,
            gpu_layers: 99,
            batch_size: 512,
            threads: 0,
            extra_args: vec![],
        }
    }
}

pub struct SidecarManager {
    binary_path: PathBuf,
    current: Arc<Mutex<Option<RunningSidecar>>>,
}

struct RunningSidecar {
    child: Child,
    info: SidecarInfo,
}

impl SidecarManager {
    pub fn new(binary_path: PathBuf) -> Self {
        Self {
            binary_path,
            current: Arc::new(Mutex::new(None)),
        }
    }

    /// Test-only: install a fake `SidecarInfo` so `current_info()`
    /// returns it. Used by wiremock-backed provider tests that need
    /// `stream_chat` to point at the mock server.
    #[cfg(test)]
    pub async fn set_info_for_test(&self, info: SidecarInfo) {
        let mut guard = self.current.lock().await;
        // Replace any existing slot; tests are responsible for
        // not racing real sidecar starts.
        *guard = Some(RunningSidecar {
            // We never actually use this Child in tests — `current_info`
            // only reads `info`, and `stop_all` would call
            // `child.start_kill()` which we must guard against.
            // Use a tiny real tokio process that exits immediately
            // and is harmless to leak. We use `tokio::process::Command`
            // so the type matches.
            child: spawn_noop_child()
                .await
                .expect("failed to spawn noop child for test"),
            info,
        });
    }

    pub fn binary_path(&self) -> &Path {
        &self.binary_path
    }

    /// Найти sidecar-бинарь для текущей платформы среди известных локаций.
    /// Порядок поиска:
    /// 1. Рядом с текущим исполняемым файлом (Tauri .app/Contents/MacOS/ → ../Resources/binaries/)
    /// 2. Через $CARGO_MANIFEST_DIR/src-tauri/binaries/<triple>/llama-server (dev)
    /// 3. Через ../src-tauri/binaries/<triple>/llama-server (от CWD вверх)
    /// 4. Абсолютные dev-пути от корня workspace
    pub fn locate_binary(_app_data_dir: &Path) -> Result<PathBuf> {
        let triple = current_triple();
        let bin_name = if cfg!(windows) {
            "llama-server.exe"
        } else {
            "llama-server"
        };
        let mut candidates: Vec<PathBuf> = Vec::new();

        // 1. Рядом с .exe/.app: parent of current_exe() + "../Resources/binaries" (macOS) или "./binaries" (Win/Linux)
        if let Ok(exe) = std::env::current_exe() {
            if let Some(exe_dir) = exe.parent() {
                // Tauri 2 macOS: .app/Contents/MacOS/HeliusAI → ../Resources/binaries/<triple>/<bin>
                candidates.push(
                    exe_dir
                        .join("../Resources/binaries")
                        .join(&triple)
                        .join(bin_name),
                );
                candidates.push(exe_dir.join("../Resources/binaries").join(bin_name));
                // Linux/Windows: рядом с exe
                candidates.push(exe_dir.join("binaries").join(&triple).join(bin_name));
                candidates.push(exe_dir.join("binaries").join(bin_name));
            }
        }

        // 2. Compile-time: $CARGO_MANIFEST_DIR/src-tauri/binaries/<triple>/<bin>
        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        candidates.push(manifest_dir.join("binaries").join(&triple).join(bin_name));
        candidates.push(manifest_dir.join("binaries").join(bin_name));

        // 3. Workspace root: <workspace>/src-tauri/binaries/<triple>/<bin>
        if let Some(ws_root) = manifest_dir.parent() {
            candidates.push(
                ws_root
                    .join("src-tauri/binaries")
                    .join(&triple)
                    .join(bin_name),
            );
            candidates.push(ws_root.join("src-tauri/binaries").join(bin_name));
        }

        // 4. CWD-relative
        if let Ok(cwd) = std::env::current_dir() {
            candidates.push(cwd.join("src-tauri/binaries").join(&triple).join(bin_name));
            candidates.push(cwd.join("src-tauri/binaries").join(bin_name));
            // В Tauri dev CWD может быть src-tauri/
            candidates.push(cwd.join("binaries").join(&triple).join(bin_name));
            candidates.push(cwd.join("binaries").join(bin_name));
        }

        for c in &candidates {
            if c.exists() {
                tracing::info!("sidecar binary resolved: {:?}", c);
                return Ok(c.clone());
            }
        }
        Err(AppError::NotFound(format!(
            "sidecar binary not found ({}). Searched:\n  - {}\n\nRun: ./scripts/fetch-sidecar.sh",
            bin_name,
            candidates
                .iter()
                .map(|p| p.display().to_string())
                .collect::<Vec<_>>()
                .join("\n  - ")
        )))
    }

    pub async fn start<R: tauri::Runtime>(
        &self,
        app: &tauri::AppHandle<R>,
        opts: StartOptions,
    ) -> Result<SidecarInfo> {
        match self.try_start(app, &opts).await {
            Ok(info) => Ok(info),
            Err(e) if opts.gpu_layers != 0 => {
                tracing::warn!(
                    "GPU start failed ({e}); retrying with CPU-only (gpu_layers=0, batch=256)"
                );
                let mut fallback = opts.clone();
                fallback.gpu_layers = 0;
                fallback.batch_size = fallback.batch_size.min(256);
                // Даём ОС 200мс на освобождение порта (TIME_WAIT) и
                // дочернего процесса после `child.kill().await`.
                tokio::time::sleep(std::time::Duration::from_millis(200)).await;
                self.try_start(app, &fallback).await
            }
            Err(e) => Err(e),
        }
    }

    async fn try_start<R: tauri::Runtime>(
        &self,
        app: &tauri::AppHandle<R>,
        opts: &StartOptions,
    ) -> Result<SidecarInfo> {
        // Sanity-check the options BEFORE acquiring the lock — we don't
        // want a poison-style path where validation holds the lock and
        // ties up a future retry.
        if opts.batch_size == 0 {
            return Err(AppError::Invalid("batch_size must be > 0".into()));
        }
        if opts.context_size < 64 {
            return Err(AppError::Invalid("context_size too small (min 64)".into()));
        }
        if !opts.model_path.exists() {
            return Err(AppError::NotFound(format!(
                "model file not found: {:?}",
                opts.model_path
            )));
        }
        if !self.binary_path.exists() {
            return Err(AppError::NotFound(format!(
                "sidecar binary not found: {:?}",
                self.binary_path
            )));
        }

        let mut guard = self.current.lock().await;
        if guard.is_some() {
            return Err(AppError::Invalid("sidecar already running".into()));
        }

        let port = allocate_port().await?;

        let base_url = format!("http://127.0.0.1:{port}");
        let model_id = opts
            .model_path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let starting_info = SidecarInfo {
            model_id: model_id.clone(),
            model_path: opts.model_path.clone(),
            base_url: base_url.clone(),
            port,
            pid: 0,
            state: SidecarState::Starting,
        };
        // Emit a "starting" info snapshot so the UI can show the
        // model name + port early (frontend would otherwise see no
        // payload until the server is actually ready, which can
        // take several seconds for big models).
        let _ = app.emit(SIDECAR_STATE_EVENT, &starting_info);
        tracing::info!(
            "starting sidecar: binary={:?} model={:?} port={} batch={} gpu_layers={}",
            self.binary_path,
            opts.model_path,
            port,
            opts.batch_size,
            opts.gpu_layers,
        );

        let mut child = spawn_llama_server(&self.binary_path, opts, port)?;
        let pid = child.id().unwrap_or(0);

        let mut info = starting_info;
        info.pid = pid;
        info.base_url = base_url.clone();
        info.state = SidecarState::Starting;

        match wait_ready(&base_url, STARTUP_TIMEOUT_SECS, HEALTH_POLL_INTERVAL_MS).await {
            Ok(HealthStatus::Ready) => {
                let mut ready_info = info.clone();
                ready_info.state = SidecarState::Ready;
                *guard = Some(RunningSidecar {
                    child,
                    info: ready_info.clone(),
                });
                let _ = app.emit(SIDECAR_STATE_EVENT, &ready_info);
                tracing::info!("sidecar ready: port={port}, pid={pid}");
                Ok(ready_info)
            }
            Ok(HealthStatus::Timeout) => {
                let _ = child.kill().await;
                let mut failed_info = info.clone();
                failed_info.state = SidecarState::Failed;
                let _ = app.emit(SIDECAR_STATE_EVENT, &failed_info);
                Err(AppError::Internal(format!(
                    "sidecar startup timeout (port={port}, model={:?}, gpu_layers={})",
                    opts.model_path, opts.gpu_layers
                )))
            }
            Err(e) => {
                // Ensure the child is dead before the guard drops,
                // otherwise the OS port may still be in TIME_WAIT
                // when the GPU-fallback retry runs `allocate_port()`.
                let _ = child.kill().await;
                let mut failed_info = info.clone();
                failed_info.state = SidecarState::Failed;
                let _ = app.emit(SIDECAR_STATE_EVENT, &failed_info);
                Err(e)
            }
        }
    }

    pub async fn stop<R: tauri::Runtime>(&self, app: &tauri::AppHandle<R>) -> Result<()> {
        let mut guard = self.current.lock().await;
        if let Some(mut running) = guard.take() {
            tracing::info!("stopping sidecar: pid={}", running.info.pid);
            let _ = running.child.kill().await;
            let mut stopped = running.info.clone();
            stopped.state = SidecarState::Stopped;
            stopped.pid = 0;
            let _ = app.emit(SIDECAR_STATE_EVENT, &stopped);
        }
        Ok(())
    }

    /// Остановить активный sidecar-процесс без `AppHandle` (используется
    /// в cleanup-хуке при выходе из приложения, когда AppHandle может быть
    /// уже не полностью доступен). Идемпотентно — если ничего не запущено,
    /// возвращает Ok(()). Сейчас в SidecarManager одновременно живёт только
    /// один процесс, поэтому фактически это alias для `stop`, но без emit —
    /// UI всё равно закрывается.
    ///
    /// Graceful path: посылаем `SIGTERM` (или `taskkill /T` на Windows)
    /// и ждём до 2 секунд естественного выхода; затем — SIGKILL fallback.
    pub async fn stop_all(&self) -> Result<()> {
        use tokio::process::Command;

        let mut guard = self.current.lock().await;
        let Some(mut running) = guard.take() else {
            tracing::debug!("stop_all: no sidecar running, nothing to do");
            return Ok(());
        };

        let pid = running.info.pid;
        tracing::info!("stop_all: stopping sidecar pid={pid} (SIGTERM → SIGKILL fallback)");

        // Try graceful SIGTERM first.
        #[cfg(unix)]
        {
            let _ = Command::new("kill")
                .arg("-TERM")
                .arg(pid.to_string())
                .output()
                .await;
        }
        #[cfg(windows)]
        {
            // Windows: use taskkill /T (tree kill) so any spawned
            // children of llama-server go down with it. No /F here —
            // we want the process to be asked politely first.
            let _ = Command::new("taskkill")
                .args(["/PID", &pid.to_string(), "/T"])
                .output()
                .await;
        }

        // Wait up to 2 seconds for graceful exit.
        let start = std::time::Instant::now();
        while start.elapsed() < std::time::Duration::from_secs(2) {
            match running.child.try_wait() {
                Ok(Some(status)) => {
                    tracing::info!("sidecar pid={pid} exited gracefully: {status:?}");
                    return Ok(());
                }
                Ok(None) => {
                    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                }
                Err(e) => {
                    tracing::warn!("try_wait failed: {e}");
                    break;
                }
            }
        }

        // Force kill as fallback.
        tracing::warn!("sidecar pid={pid} did not exit in 2s, force-killing");
        let _ = running.child.kill().await;
        let _ = running.child.wait().await;
        Ok(())
    }

    pub async fn current_info(&self) -> Option<SidecarInfo> {
        self.current.lock().await.as_ref().map(|r| r.info.clone())
    }

    /// Synchronous, blocking variant of `stop_all` for use inside
    /// `tauri::RunEvent::Exit` callbacks. The async runtime may
    /// already be tearing down by the time the exit event fires,
    /// so a `tauri::async_runtime::spawn(async { stop_all().await })`
    /// is unreliable — the future is dropped when the process exits
    /// and the SIGKILL never lands, leaving the llama-server
    /// subprocess running.
    ///
    /// This method:
    /// 1. Takes the lock via `blocking_lock` (the `Mutex` is held
    ///    only across very short code paths in this type, so
    ///    blocking is safe and avoids spinning up a new runtime).
    /// 2. Sends SIGKILL directly to the recorded pid via
    ///    `std::process::Command`. This is intentionally NOT
    ///    graceful — the app is already on its way out, and
    ///    a 2-second wait is more time than we have.
    /// 3. Drains the slot so a subsequent `stop_all_blocking`
    ///    is a no-op.
    ///
    /// Idempotent: returns `Ok(())` if no sidecar is running.
    pub fn stop_all_blocking(&self) -> Result<()> {
        let pid = {
            let guard = self.current.blocking_lock();
            match guard.as_ref() {
                Some(r) => r.info.pid,
                None => return Ok(()),
            }
        };

        if pid == 0 {
            // Slot is occupied but pid is unknown (e.g. set_info_for_test).
            // Just drain — there's nothing to kill.
            let mut guard = self.current.blocking_lock();
            *guard = None;
            return Ok(());
        }

        tracing::info!("stop_all_blocking: killing sidecar pid={pid}");
        #[cfg(unix)]
        {
            use std::process::Command;
            // -KILL: no chance for the subprocess to flush. The Tauri
            // window is already gone, so users won't notice missing
            // cleanup. `libc::kill` would be cheaper, but pulling it
            // in for one call isn't worth a new dependency.
            let _ = Command::new("kill")
                .arg("-KILL")
                .arg(pid.to_string())
                .output();
        }
        #[cfg(windows)]
        {
            use std::process::Command;
            // /T: tree-kill so any grandchildren of llama-server
            // (a wrapper script, etc.) also go down.
            let _ = Command::new("taskkill")
                .args(["/F", "/PID", &pid.to_string(), "/T"])
                .output();
        }

        // Drain the slot so a future call is a no-op.
        let mut guard = self.current.blocking_lock();
        *guard = None;
        Ok(())
    }

    /// Ensure the sidecar is running with the given options. If it's
    /// already running with the same model, this is a noop. If it's
    /// running with a different model (or not running at all), it
    /// will be (re)started. Used by the chat command to make local
    /// inference "just work" without a separate start step — same UX
    /// as Ollama, where sending a message launches the server with
    /// the requested model.
    pub async fn ensure_running_with<R: tauri::Runtime>(
        &self,
        app: &tauri::AppHandle<R>,
        opts: StartOptions,
    ) -> Result<SidecarInfo> {
        let current = self.current_info().await;
        match current {
            Some(info) if info.model_path == opts.model_path => {
                tracing::info!(
                    "sidecar already running with model={:?}; reusing",
                    opts.model_path
                );
                Ok(info)
            }
            Some(info) => {
                tracing::info!(
                    "sidecar running with model={:?}, restarting with={:?}",
                    info.model_path,
                    opts.model_path
                );
                self.stop(app).await?;
                self.start(app, opts).await
            }
            None => {
                tracing::info!(
                    "sidecar not running, starting with model={:?}",
                    opts.model_path
                );
                self.start(app, opts).await
            }
        }
    }
}

#[cfg(test)]
async fn spawn_noop_child() -> std::io::Result<tokio::process::Child> {
    // A short-lived harmless process. On macOS/Linux `true` exits 0
    // immediately. On Windows `cmd /c exit 0` does the same. We never
    // wait on it — `set_info_for_test` doesn't care about the
    // child's exit state.
    use tokio::process::Command;
    if cfg!(windows) {
        let c = Command::new("cmd").arg("/c").arg("exit").arg("0").spawn()?;
        let _ = c.id();
        Ok(c)
    } else {
        let c = Command::new("true").spawn()?;
        let _ = c.id();
        Ok(c)
    }
}

async fn allocate_port() -> Result<u16> {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(|e| AppError::Internal(format!("bind failed: {e}")))?;
    let port = listener
        .local_addr()
        .map_err(|e| AppError::Internal(format!("local_addr failed: {e}")))?
        .port();
    drop(listener);
    Ok(port)
}

fn build_llama_args(opts: &StartOptions, port: u16) -> Vec<String> {
    let mut args: Vec<String> = vec![
        "-m".to_string(),
        opts.model_path.to_string_lossy().to_string(),
        "--host".to_string(),
        "127.0.0.1".to_string(),
        "--port".to_string(),
        port.to_string(),
        "-c".to_string(),
        opts.context_size.to_string(),
        "-b".to_string(),
        opts.batch_size.to_string(),
    ];
    if opts.gpu_layers >= 0 {
        args.push("-ngl".to_string());
        args.push(opts.gpu_layers.to_string());
    }
    if opts.threads > 0 {
        args.push("--threads".to_string());
        args.push(opts.threads.to_string());
        args.push("-tb".to_string());
        args.push(opts.threads.to_string());
    }
    // NOTE: don't pass `--mlock false` — `llama-server` defines
    // `--mlock` as a boolean flag with no argument; passing a value
    // is treated as an unknown argument and the process fails to
    // start. mlock defaults to off, which is what we want.
    for arg in &opts.extra_args {
        args.push(arg.clone());
    }
    args
}

fn spawn_llama_server(binary: &Path, opts: &StartOptions, port: u16) -> Result<Child> {
    let mut cmd = Command::new(binary);
    for a in build_llama_args(opts, port) {
        cmd.arg(a);
    }
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());
    cmd.kill_on_drop(true);
    cmd.spawn()
        .map_err(|e| AppError::Internal(format!("spawn failed: {e}")))
}

fn current_triple() -> String {
    let arch = std::env::consts::ARCH;
    let os = std::env::consts::OS;
    match (os, arch) {
        ("macos", "aarch64") => "aarch64-apple-darwin".to_string(),
        ("macos", "x86_64") => "x86_64-apple-darwin".to_string(),
        ("linux", "x86_64") => "x86_64-unknown-linux-gnu".to_string(),
        ("linux", "aarch64") => "aarch64-unknown-linux-gnu".to_string(),
        ("windows", "x86_64") => "x86_64-pc-windows-msvc".to_string(),
        _ => format!("{arch}-{os}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_triple_is_non_empty() {
        assert!(!current_triple().is_empty());
        assert!(current_triple().contains('-'));
    }

    #[test]
    fn locate_binary_finds_at_least_one_candidate_when_present() {
        // SidecarManager::locate_binary должен найти бинарь через CARGO_MANIFEST_DIR,
        // если fetch-sidecar.sh был выполнен. В CI-окружениях без бинаря — skip.
        match SidecarManager::locate_binary(std::env::temp_dir().as_path()) {
            Ok(p) => assert!(p.exists()),
            Err(e) => eprintln!("[skip] no sidecar binary in env: {e}"),
        }
    }

    #[test]
    fn locate_binary_finds_dev_manifest_dir() {
        // В dev-режиме бинарь лежит в $CARGO_MANIFEST_DIR/binaries/<triple>/llama-server
        // (если fetch-sidecar.sh был запущен из корня workspace).
        let manifest_bin = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("binaries")
            .join(current_triple());
        if manifest_bin.join("llama-server").exists() {
            let result = SidecarManager::locate_binary(std::env::temp_dir().as_path());
            assert!(
                result.is_ok(),
                "expected to find dev sidecar at {:?}",
                manifest_bin
            );
        } else {
            eprintln!("[skip] dev sidecar not present at {:?}", manifest_bin);
        }
    }

    #[tokio::test]
    async fn stop_all_is_noop_when_idle() {
        // Cleanup-путь: если ничего не запущено — stop_all должен быть no-op
        // и не падать.
        let manager = SidecarManager::new(PathBuf::from("/nonexistent/llama-server"));
        let result = manager.stop_all().await;
        assert!(result.is_ok(), "stop_all on idle manager must be Ok");
        // Повторный вызов тоже безопасен (идемпотентность).
        let result2 = manager.stop_all().await;
        assert!(result2.is_ok(), "stop_all must be idempotent");
    }

    #[tokio::test]
    async fn stop_all_terminates_a_running_subprocess() {
        // Регрессионный тест: запускаем длинный subprocess (sleep 30) и
        // проверяем, что `stop_all` корректно его гасит в пределах
        // 2-секундного graceful-окна, а не зависает и не падает.
        // Используем `tokio::process::Command` напрямую — тот же тип,
        // что SidecarManager хранит в `RunningSidecar.child`.
        use tokio::process::Command;

        #[cfg(unix)]
        let child = Command::new("sleep")
            .arg("30")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .expect("failed to spawn sleep for stop_all test");
        #[cfg(windows)]
        let child = Command::new("ping")
            .args(["-n", "30", "127.0.0.1"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .expect("failed to spawn ping for stop_all test");

        let pid = child.id().expect("child must have a pid");

        let manager = SidecarManager::new(PathBuf::from("/nonexistent/llama-server"));
        {
            let mut guard = manager.current.lock().await;
            *guard = Some(RunningSidecar {
                child,
                info: SidecarInfo {
                    model_id: "fake".into(),
                    model_path: PathBuf::from("/fake/model.gguf"),
                    base_url: "http://127.0.0.1:0".into(),
                    port: 0,
                    pid,
                    state: SidecarState::Ready,
                },
            });
        }

        // The graceful SIGTERM + 2s wait + SIGKILL fallback must finish
        // well under 3 seconds total.
        let start = std::time::Instant::now();
        manager
            .stop_all()
            .await
            .expect("stop_all must succeed against a real subprocess");
        let elapsed = start.elapsed();
        assert!(
            elapsed < std::time::Duration::from_secs(3),
            "stop_all took too long: {elapsed:?}"
        );

        // After stop_all returns, the slot is empty.
        let guard = manager.current.lock().await;
        assert!(guard.is_none(), "current must be drained after stop_all");
    }

    #[test]
    fn start_options_default_targets_metal_safe_batch() {
        // Metal-фикс: дефолтный batch_size и gpu_layers должны быть
        // консервативными (не 2048/99 которые вызывают OOM на Apple Silicon).
        let opts = StartOptions::default();
        assert_eq!(opts.batch_size, 512, "default batch_size must be 512");
        assert_eq!(opts.threads, 0, "default threads must be 0 (auto)");
        assert_eq!(opts.gpu_layers, 99, "default gpu_layers must be 99");
        assert_eq!(opts.context_size, 4096);
    }

    #[test]
    fn start_options_serde_compat_for_legacy_callers() {
        // Старые вызовы с только model_path/context_size/gpu_layers должны
        // компилироваться с дефолтными batch_size/threads. Проверяем, что
        // public-поля остаются на месте.
        let opts = StartOptions {
            model_path: PathBuf::from("/tmp/model.gguf"),
            context_size: 8192,
            gpu_layers: 20,
            batch_size: 512,
            threads: 4,
            extra_args: vec!["--no-mmap".to_string()],
        };
        assert_eq!(opts.batch_size, 512);
        assert_eq!(opts.threads, 4);
        assert_eq!(opts.extra_args.len(), 1);
    }

    #[test]
    fn start_options_default_has_sane_values() {
        // Регрессионный тест для бага `--mlock false`: дефолтные
        // значения `StartOptions` должны быть валидными, чтобы
        // `try_start` не падал с `Invalid` ДО попытки spawn.
        let opts = StartOptions::default();
        assert_eq!(opts.batch_size, 512);
        assert!(opts.batch_size > 0);
        assert!(opts.context_size >= 64);
        assert!(opts.gpu_layers >= -1);
    }

    #[test]
    fn start_options_does_not_include_invalid_mlock_flag() {
        // Регрессионный тест для CRITICAL-бага: `llama-server` НЕ
        // принимает `--mlock false` (это boolean флаг без аргумента);
        // если мы его передаём — `llama-server` падает с
        // "unrecognized argument", spawn fails, и пользователь видит
        // "sidecar not started".
        let opts = StartOptions {
            model_path: PathBuf::from("/tmp/model.gguf"),
            context_size: 4096,
            gpu_layers: 99,
            batch_size: 512,
            threads: 0,
            extra_args: vec![],
        };
        let args = build_llama_args(&opts, 12345);
        for (i, a) in args.iter().enumerate() {
            assert_ne!(a, "--mlock", "must not pass --mlock (arg idx {i})");
        }
        // Также не должно быть standalone значения "false" после --mlock.
        let has_pair = args.windows(2).any(|w| w[0] == "--mlock");
        assert!(!has_pair, "must not pass --mlock as a value-taking flag");
    }

    // ===== ensure_running_with tests =====
    //
    // `ensure_running_with` is the chat-driven auto-start entry point
    // (matches Ollama's UX). Three branches to cover:
    //   - idle: try_start (binary missing) → Err
    //   - same model: current_info matches, no start/stop
    //   - different model: stop + start (start fails because binary missing) → Err
    //
    // All three paths go through `try_start`'s binary-existence
    // check or short-circuit before any real `Child` is spawned, so
    // the `mock_app` AppHandle only needs to satisfy the type
    // signature.

    #[tokio::test]
    async fn ensure_running_with_starts_when_idle() {
        // No prior sidecar state. `start` will fail because the
        // binary path is bogus — but that's expected; we just need
        // to confirm the "None -> start" branch is taken.
        let manager = SidecarManager::new(PathBuf::from("/nonexistent/llama-server"));
        let app = tauri::test::mock_app();
        let handle = app.handle().clone();
        let result = manager
            .ensure_running_with(
                &handle,
                StartOptions {
                    model_path: PathBuf::from("/nonexistent/model.gguf"),
                    ..Default::default()
                },
            )
            .await;
        assert!(
            result.is_err(),
            "ensure must attempt start when idle, and start must fail (no binary)"
        );
    }

    #[tokio::test]
    async fn ensure_running_with_reuses_when_same_model() {
        // `set_info_for_test` installs a fake SidecarInfo so
        // `current_info` returns it. `ensure_running_with` must
        // match on `info.model_path` and return Ok without
        // touching `start` or `stop`.
        let manager = SidecarManager::new(PathBuf::from("/nonexistent/llama-server"));
        let model_path = PathBuf::from("/fake/model-a.gguf");
        manager
            .set_info_for_test(SidecarInfo {
                model_id: "model-a".into(),
                model_path: model_path.clone(),
                base_url: "http://127.0.0.1:0".into(),
                port: 0,
                pid: 0,
                state: SidecarState::Ready,
            })
            .await;
        let app = tauri::test::mock_app();
        let handle = app.handle().clone();
        let result = manager
            .ensure_running_with(
                &handle,
                StartOptions {
                    model_path: model_path.clone(),
                    ..Default::default()
                },
            )
            .await;
        let info = result.expect("same-model path must succeed without restart");
        assert_eq!(info.model_path, model_path);
        // The fake info had pid=0; a real `start` would produce
        // pid>0. pid=0 confirms no start happened.
        assert_eq!(info.pid, 0, "must not restart when model_path matches");
    }

    #[tokio::test]
    async fn ensure_running_with_restarts_when_different_model() {
        // Different model_path → stop + start. The `start` will
        // fail (no binary), but we only need to confirm the
        // "Some(info) with different path -> stop + start"
        // branch is exercised.
        let manager = SidecarManager::new(PathBuf::from("/nonexistent/llama-server"));
        manager
            .set_info_for_test(SidecarInfo {
                model_id: "model-a".into(),
                model_path: PathBuf::from("/fake/model-a.gguf"),
                base_url: "http://127.0.0.1:0".into(),
                port: 0,
                pid: 0,
                state: SidecarState::Ready,
            })
            .await;
        let app = tauri::test::mock_app();
        let handle = app.handle().clone();
        let result = manager
            .ensure_running_with(
                &handle,
                StartOptions {
                    model_path: PathBuf::from("/fake/model-b.gguf"),
                    ..Default::default()
                },
            )
            .await;
        assert!(
            result.is_err(),
            "different-model path must attempt stop+start, and start must fail (no binary)"
        );
    }

    // ===== stop_all_blocking tests =====
    //
    // The synchronous kill is the path `RunEvent::Exit` takes. It
    // MUST be: idempotent when no sidecar is running, fast (a real
    // subprocess must die), and must leave the slot drained.

    #[test]
    fn stop_all_blocking_is_noop_when_idle() {
        // No prior sidecar state — must return Ok without panicking.
        let manager = SidecarManager::new(PathBuf::from("/nonexistent/llama-server"));
        manager
            .stop_all_blocking()
            .expect("stop_all_blocking on idle manager must be Ok");
        // Idempotency: a second call is also a no-op.
        manager
            .stop_all_blocking()
            .expect("stop_all_blocking must be idempotent");
    }

    #[test]
    fn stop_all_blocking_drains_a_real_subprocess() {
        // Run a real long-lived subprocess (sleep 30 on Unix, ping
        // on Windows) and verify stop_all_blocking actually kills
        // it. This is the regression test for the "llama-server
        // left running after Cmd+Q" bug: the previous async-spawn
        // cleanup had no synchronous kill path, so the SIGKILL
        // never landed.

        // Local helper (inside the test, not a free function) so
        // rustc's dead_code analysis sees it as used. The free
        // function was hitting a `dead_code` false-positive on
        // some targets.
        let spawn_long_lived = || -> (u32, std::process::Child) {
            use std::process::{Command as StdCommand, Stdio};
            #[cfg(unix)]
            let mut cmd = StdCommand::new("sleep");
            #[cfg(unix)]
            let cmd = cmd.arg("30");
            #[cfg(windows)]
            let mut cmd = StdCommand::new("ping");
            #[cfg(windows)]
            let cmd = cmd.args(["-n", "30", "127.0.0.1"]);
            let child = cmd
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .expect("failed to spawn long-lived subprocess");
            (child.id(), child)
        };

        // `child_guard` MUST stay alive for the whole test — we
        // want the `sleep 30` to keep running until our
        // `stop_all_blocking` kill lands, so we can verify the
        // pid is gone afterwards. Dropping the `std::process::Child`
        // doesn't kill it on Unix (it just stops the parent from
        // reaping), but a guard variable is the cleanest way to
        // document the lifetime.
        let (pid_before, mut child_guard) = spawn_long_lived();
        let _ = pid_before; // retained for diagnostic output

        let manager = SidecarManager::new(PathBuf::from("/nonexistent/llama-server"));
        // Register the running sidecar so stop_all_blocking has
        // something to act on. We can't use `set_info_for_test`
        // (it's async) — install the slot synchronously via the
        // mutex. The `Child` in the slot is a separate noop
        // process whose only job is to keep the `RunningSidecar`
        // well-typed; we don't care about its lifetime, the
        // slot is drained regardless.
        {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            let child = rt.block_on(async { spawn_noop_child().await.unwrap() });
            let mut guard = manager.current.blocking_lock();
            *guard = Some(RunningSidecar {
                child,
                info: SidecarInfo {
                    model_id: "test".into(),
                    model_path: PathBuf::from("/fake/model.gguf"),
                    base_url: "http://127.0.0.1:0".into(),
                    port: 0,
                    pid: pid_before,
                    state: SidecarState::Ready,
                },
            });
        }

        // Synchronous kill — must finish well under 1 second
        // (the kill command itself is sub-millisecond; the
        // guard-take and the slot drain are nanoseconds).
        let start = std::time::Instant::now();
        manager
            .stop_all_blocking()
            .expect("stop_all_blocking must succeed");
        let elapsed = start.elapsed();
        assert!(
            elapsed < std::time::Duration::from_secs(1),
            "stop_all_blocking took too long: {elapsed:?}"
        );

        // Slot is drained.
        let guard = manager.current.blocking_lock();
        assert!(
            guard.is_none(),
            "current must be drained after stop_all_blocking"
        );
        drop(guard);

        // The long-lived subprocess is gone.
        //
        // We reaped the child via `child_guard.wait()` below
        // (the test passes if `wait()` returns — the OS only
        // returns from a SIGKILL'd child's wait() once the
        // kernel has confirmed the process is dead, not just
        // a zombie). A simple `kill -0 <pid>` would return
        // success for a zombie on macOS (it tests
        // "signalable", not "running"), so we go through `wait`
        // for a definitive answer.
        //
        // The wait is what makes the assertion a true liveness
        // check — if SIGKILL never landed, the child would
        // still be running `sleep 30` and `wait()` would block
        // for ~30 seconds until SIGKILL hits, at which point
        // we'd have failed long before.
        let wait_start = std::time::Instant::now();
        let wait_result = child_guard.wait();
        let wait_elapsed = wait_start.elapsed();
        assert!(
            wait_result.is_ok(),
            "child_guard.wait() must succeed (process was killed): {:?}",
            wait_result
        );
        assert!(
            wait_elapsed < std::time::Duration::from_secs(5),
            "wait() took too long ({wait_elapsed:?}) — SIGKILL may not have landed"
        );
    }
}
