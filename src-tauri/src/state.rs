use sqlx::SqlitePool;
use std::path::PathBuf;
use std::sync::Arc;

use crate::hf::api::HfClient;
use crate::hf::downloader::Downloader;
use crate::mcp::McpManager;
use crate::sidecar::manager::SidecarManager;
use crate::storage::paths::AppPaths;
use crate::tools::ToolRegistry;

#[derive(Clone)]
pub struct AppState {
    pub db: SqlitePool,
    pub paths: Arc<AppPaths>,
    pub version: &'static str,
    pub sidecar: Arc<SidecarManager>,
    pub hf_client: Arc<HfClient>,
    pub downloader: Arc<Downloader>,
    /// Available chat-loop tools. Populated in `lib::run()` after the
    /// built-in toolset is registered. The chat command reads
    /// `tools.list()` to populate the `tools` field of `ChatRequest`
    /// and dispatches incoming tool calls through `dispatch()`.
    pub tools: Arc<ToolRegistry>,
    /// MCP server lifecycle. Owns `McpClient`s for each connected
    /// server and registers their tools into `tools` at startup
    /// (and on user-driven connect/reconnect).
    pub mcp: Arc<McpManager>,
}

impl AppState {
    pub fn new_with_sidecar(
        db: SqlitePool,
        paths: AppPaths,
        sidecar: Arc<SidecarManager>,
        hf_client: Arc<HfClient>,
        downloader: Arc<Downloader>,
        tools: Arc<ToolRegistry>,
        mcp: Arc<McpManager>,
    ) -> Self {
        Self {
            db,
            paths: Arc::new(paths),
            version: env!("CARGO_PKG_VERSION"),
            sidecar,
            hf_client,
            downloader,
            tools,
            mcp,
        }
    }

    pub fn new(db: SqlitePool, paths: AppPaths) -> Self {
        let sidecar_path =
            SidecarManager::locate_binary(&paths.data_dir).unwrap_or_else(|_| PathBuf::from(""));
        let sidecar = Arc::new(SidecarManager::new(sidecar_path));
        let hf_client = Arc::new(HfClient::new());
        let downloader = Arc::new(Downloader::new());
        let tools = Arc::new(ToolRegistry::new());
        let mcp = Arc::new(McpManager::new(db.clone()));
        Self::new_with_sidecar(db, paths, sidecar, hf_client, downloader, tools, mcp)
    }
}

pub fn data_dir_path() -> PathBuf {
    AppPaths::new().data_dir
}
