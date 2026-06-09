import { invoke } from '@tauri-apps/api/core';

export interface ModelCapabilities {
  tools: boolean;
  vision: boolean;
  json_mode: boolean;
  parallel_tool_calls: boolean;
}

export interface ModelDescriptor {
  id: string;
  display_name: string;
  capabilities: ModelCapabilities;
  context_length: number | null;
  /**
   * True when the model only supports embedding (no chat/completion).
   * The chat picker uses this to hide embedding-only models (e.g.
   * `embeddinggemma`). Defaults to `false` when the provider does not
   * report per-model capabilities.
   */
  is_embedding_only?: boolean;
}

export interface ProviderInfo {
  id: string;
  kind: string;
  name: string;
  models: ModelDescriptor[];
  capabilities: ModelCapabilities;
}

export type SidecarState = 'starting' | 'ready' | 'failed' | 'stopped';

export interface SidecarInfo {
  model_id: string;
  model_path: string;
  base_url: string;
  port: number;
  pid: number;
  state: SidecarState;
}

export const providersApi = {
  list: () => invoke<ProviderInfo[]>('list_providers'),
  listModels: (providerId: string) =>
    invoke<ModelDescriptor[]>('list_provider_models', { providerId }),

  startSidecar: (modelPath: string, contextSize?: number, gpuLayers?: number) =>
    invoke<SidecarInfo>('start_sidecar', { modelPath, contextSize, gpuLayers }),
  startSidecarWithOptions: (
    modelPath: string,
    contextSize: number,
    gpuLayers: number,
    batchSize: number,
    threads: number,
    extraArgs: string[],
  ) =>
    invoke<SidecarInfo>('start_sidecar', {
      modelPath,
      contextSize,
      gpuLayers,
      batchSize,
      threads,
      extraArgs,
    }),
  stopSidecar: () => invoke<void>('stop_sidecar'),
  sidecarStatus: () => invoke<SidecarInfo | null>('sidecar_status'),
};
