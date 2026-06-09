pub mod health;
pub mod manager;

use serde::Serialize;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize)]
pub struct SidecarInfo {
    pub model_id: String,
    pub model_path: PathBuf,
    pub base_url: String,
    pub port: u16,
    pub pid: u32,
    pub state: SidecarState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SidecarState {
    Starting,
    Ready,
    Failed,
    Stopped,
}
