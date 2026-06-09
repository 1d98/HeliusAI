import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

export interface ModelCapabilities {
  tools: boolean;
  vision: boolean;
  jsonMode: boolean;
  parallelToolCalls: boolean;
}

export interface LocalModel {
  id: string;
  provider_id: string;
  display_name: string;
  family: string | null;
  hf_repo: string | null;
  hf_file: string | null;
  path: string;
  size_bytes: number;
  quantization: string | null;
  context_length: number;
  chat_template: string | null;
  capabilities_json: string;
}

export interface HfModelSummary {
  id: string;
  author?: string;
  downloads: number;
  likes: number;
  last_modified: string;
  tags: string[];
  pipeline_tag: string | null;
  library_name: string | null;
  trending_score?: number;
  gated?: boolean;
}

export interface HfSearchResponse {
  models: HfModelSummary[];
  next_cursor: string | null;
}

export interface HfFileEntry {
  rfilename: string;
  size: number | null;
  oid: string | null;
  lfs: { oid: string | null; size: number | null } | null;
}

export type DownloadState =
  | 'queued'
  | 'starting'
  | 'downloading'
  | 'paused'
  | 'completed'
  | 'failed'
  | 'cancelled';

export interface DownloadStatus {
  id: string;
  bytes_done: number;
  bytes_total: number | null;
  speed_bps: number;
  state: DownloadState;
  error: string | null;
}

export const modelsApi = {
  list: () => invoke<LocalModel[]>('list_local_models'),
  get: (id: string) => invoke<LocalModel | null>('get_local_model', { id }),
  delete: (id: string) => invoke<void>('delete_local_model', { id }),
  register: (
    providerId: string,
    hfRepo: string | null,
    hfFile: string | null,
    filePath: string,
  ) =>
    invoke<LocalModel>('register_model', {
      providerId,
      hfRepo,
      hfFile,
      filePath,
    }),
  scanDir: (extraPaths: string[] | null) =>
    invoke<{
      scanned_dir: string;
      added: LocalModel[];
      already_known: string[];
      failed: { path: string; error: string }[];
    }>('scan_models_dir', { extraPaths }),
};

export const hfApi = {
  search: (opts: {
    query?: string;
    library?: string;
    sort?: string;
    cursor?: string;
    limit?: number;
  }) => invoke<HfSearchResponse>('hf_search', opts),
  files: (repo: string) => invoke<HfFileEntry[]>('hf_model_files', { repo }),
};

export const downloadApi = {
  start: (params: {
    id: string;
    hfRepo: string;
    hfFile: string;
    destPath: string;
    hfToken?: string;
    resumeFrom?: number;
  }) =>
    invoke<void>('start_download', {
      id: params.id,
      hfRepo: params.hfRepo,
      hfFile: params.hfFile,
      destPath: params.destPath,
      hfToken: params.hfToken ?? null,
      resumeFrom: params.resumeFrom ?? null,
    }),
  pause: (id: string) => invoke<void>('pause_download', { id }),
  resume: (id: string) => invoke<void>('resume_download', { id }),
  cancel: (id: string) => invoke<void>('cancel_download', { id }),
  status: (id: string) => invoke<DownloadStatus | null>('download_status', { id }),
};

export function onDownloadProgress(
  handler: (status: DownloadStatus) => void,
): Promise<UnlistenFn> {
  return listen<DownloadStatus>('download://progress', (e) => handler(e.payload));
}
