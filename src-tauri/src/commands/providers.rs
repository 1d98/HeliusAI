use crate::error::{AppError, Result};
use crate::providers::llamacpp::LlamacppProvider;
use crate::providers::ollama::OllamaProvider;
use crate::providers::trait_def::{ModelDescriptor, Provider, ProviderInfo};
use std::sync::Arc;
use tauri::State;

pub struct ProvidersRegistry {
    pub llamacpp: Arc<LlamacppProvider>,
    pub ollama: Arc<OllamaProvider>,
}

impl ProvidersRegistry {
    pub fn new(sidecar: Arc<crate::sidecar::manager::SidecarManager>) -> Self {
        Self {
            llamacpp: Arc::new(LlamacppProvider::new(sidecar)),
            ollama: Arc::new(OllamaProvider::with_default_url()),
        }
    }
}

#[tauri::command]
pub async fn list_providers(
    registry: State<'_, Arc<ProvidersRegistry>>,
) -> Result<Vec<ProviderInfo>> {
    Ok(vec![
        registry.llamacpp.info().clone(),
        registry.ollama.info().clone(),
    ])
}

#[tauri::command]
pub async fn list_provider_models(
    registry: State<'_, Arc<ProvidersRegistry>>,
    provider_id: String,
) -> Result<Vec<ModelDescriptor>> {
    match provider_id.as_str() {
        "llamacpp-local" | "llamacpp" => registry
            .llamacpp
            .list_models()
            .await
            .map_err(AppError::Internal),
        "ollama-local" | "ollama" => registry
            .ollama
            .list_models()
            .await
            .map_err(AppError::Internal),
        other => Err(AppError::NotFound(format!("unknown provider: {other}"))),
    }
}
