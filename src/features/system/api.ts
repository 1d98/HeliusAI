import { tauri } from '@/lib/tauri';

export const systemApi = {
  info: () => tauri.getAppInfo(),
  isFirstRun: () => tauri.checkFirstRun(),
  markFirstRunDone: () => tauri.setFirstRunDone(),
};
