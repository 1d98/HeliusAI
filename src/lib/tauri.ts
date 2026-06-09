import { invoke } from '@tauri-apps/api/core';

export interface AppInfo {
  version: string;
  data_dir: string;
  db_path: string;
  models_dir: string;
  sessions_dir: string;
}

export interface AppPaths {
  dataDir: string;
  dbPath: string;
  modelsDir: string;
  sessionsDir: string;
  cacheDir: string;
  logsDir: string;
}

export const tauri = {
  getAppInfo: () => invoke<AppInfo>('get_app_info'),
  checkFirstRun: () => invoke<boolean>('check_first_run'),
  setFirstRunDone: () => invoke<void>('set_first_run_done'),
  settingsGet: (key: string) => invoke<string | null>('settings_get', { key }),
  settingsSet: (key: string, value: string) => invoke<void>('settings_set', { key, value }),
};
