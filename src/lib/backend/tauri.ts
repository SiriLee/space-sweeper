import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { check, type Update } from "@tauri-apps/plugin-updater";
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
  UpdateInfo,
  UpdateProgress,
} from "../../types";
import { backendError, type Backend, type Unlisten } from "./types";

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

/** The update manifest is a small JSON file; a slow network must not hang the UI. */
const CHECK_TIMEOUT_MS = 20_000;
/** Installers are ~10 MB over GitHub's CDN; give slow links room to finish. */
const DOWNLOAD_TIMEOUT_MS = 10 * 60_000;

/**
 * `check()` returns a resource-backed handle held by the Rust side. Keeping it
 * here (instead of in the store) keeps the Zustand state serializable and
 * guarantees the previous handle is closed before a new check replaces it.
 */
let pendingUpdate: Update | null = null;

async function discardPendingUpdate(): Promise<void> {
  const update = pendingUpdate;
  pendingUpdate = null;
  await update?.close().catch(() => {});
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

  checkUpdate: async (): Promise<UpdateInfo | null> => {
    await discardPendingUpdate();
    const update = await check({ timeout: CHECK_TIMEOUT_MS });
    if (!update) return null;
    pendingUpdate = update;
    return {
      version: update.version,
      currentVersion: update.currentVersion,
      notes: update.body ?? null,
      date: update.date ?? null,
    };
  },

  installUpdate: async (onProgress: (progress: UpdateProgress) => void): Promise<void> => {
    const update = pendingUpdate;
    if (!update) throw backendError("internal", "No update is pending");

    let downloaded = 0;
    let total: number | null = null;
    await update.downloadAndInstall(
      (event) => {
        switch (event.event) {
          case "Started":
            total = event.data.contentLength ?? null;
            onProgress({ phase: "downloading", downloaded, total });
            break;
          case "Progress":
            downloaded += event.data.chunkLength;
            onProgress({ phase: "downloading", downloaded, total });
            break;
          case "Finished":
            // Signature verified; the Windows installer is spawned next and
            // the process exits, so this is the last event we will observe.
            pendingUpdate = null;
            onProgress({ phase: "installing", downloaded, total });
            break;
        }
      },
      { timeout: DOWNLOAD_TIMEOUT_MS },
    );
  },

  onScanProgress: (handler) => subscribe<ScanProgress>(EVENTS.scanProgress, handler),
  onScanDone: (handler) => subscribe<ScanReport>(EVENTS.scanDone, handler),
  onScanError: (handler) => subscribe<AppError>(EVENTS.scanError, handler),
  onCleanProgress: (handler) => subscribe<CleanProgress>(EVENTS.cleanProgress, handler),
  onCleanDone: (handler) => subscribe<CleanReport>(EVENTS.cleanDone, handler),
  onCleanError: (handler) => subscribe<AppError>(EVENTS.cleanError, handler),
};
