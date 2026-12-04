import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type {
  AppContext,
  AppError,
  CleanProgress,
  CleanReport,
  CleanStarted,
  ScanHistoryEntry,
  ScanProgress,
  ScanReport,
  ScanStarted,
  Settings,
} from "../../types";
import type { Backend, Unlisten } from "./types";

const EVENTS = {
  scanProgress: "scan-progress",
  scanDone: "scan-done",
  scanError: "scan-error",
  cleanProgress: "clean-progress",
  cleanDone: "clean-done",
  cleanError: "clean-error",
} as const;

function subscribe<T>(event: string, handler: (payload: T) => void): Promise<Unlisten> {
  return listen<T>(event, (incoming) => handler(incoming.payload));
}

export const tauriBackend: Backend = {
  isTauri: true,

  getAppContext: () => invoke<AppContext>("get_app_context"),
  scanStart: () => invoke<ScanStarted>("scan_start"),
  scanCancel: (runId) => invoke<void>("scan_cancel", { runId }),
  cleanStart: (ruleIds) => invoke<CleanStarted>("clean_start", { ruleIds }),
  cleanCancel: (runId) => invoke<void>("clean_cancel", { runId }),
  getSettings: () => invoke<Settings>("get_settings"),
  setSettings: (settings) => invoke<Settings>("set_settings", { settings }),
  openLogsDir: () => invoke<void>("open_logs_dir"),
  relaunchElevated: () => invoke<void>("relaunch_elevated"),

  scanHistory: async (): Promise<ScanHistoryEntry[]> => {
    try {
      return await invoke<ScanHistoryEntry[]>("scan_history");
    } catch {
      // History is optional for v1; the UI degrades gracefully without it.
      return [];
    }
  },

  onScanProgress: (handler) => subscribe<ScanProgress>(EVENTS.scanProgress, handler),
  onScanDone: (handler) => subscribe<ScanReport>(EVENTS.scanDone, handler),
  onScanError: (handler) => subscribe<AppError>(EVENTS.scanError, handler),
  onCleanProgress: (handler) => subscribe<CleanProgress>(EVENTS.cleanProgress, handler),
  onCleanDone: (handler) => subscribe<CleanReport>(EVENTS.cleanDone, handler),
  onCleanError: (handler) => subscribe<AppError>(EVENTS.cleanError, handler),
};
