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

export type Unlisten = () => void;

/**
 * The only backend surface the UI is allowed to depend on. Tauri and browser
 * implementations must keep the event names and payload shapes identical.
 */
export interface Backend {
  readonly isTauri: boolean;
  getAppContext(): Promise<AppContext>;
  scanStart(): Promise<ScanStarted>;
  scanCancel(runId: string): Promise<void>;
  cleanStart(ruleIds: string[]): Promise<CleanStarted>;
  cleanCancel(runId: string): Promise<void>;
  getSettings(): Promise<Settings>;
  setSettings(settings: Settings): Promise<Settings>;
  openLogsDir(): Promise<void>;
  relaunchElevated(): Promise<void>;
  scanHistory(): Promise<ScanHistoryEntry[]>;
  /**
   * Resolves to `null` when the running build is current. Throws when the
   * manifest cannot be fetched or fails validation, which the UI reports as
   * "could not check" rather than "up to date".
   */
  checkUpdate(): Promise<UpdateInfo | null>;
  /**
   * Downloads, verifies and installs the pending update. On Windows the app
   * exits before this promise settles; callers must treat `installing` as final.
   */
  installUpdate(onProgress: (progress: UpdateProgress) => void): Promise<void>;
  onScanProgress(handler: (progress: ScanProgress) => void): Promise<Unlisten>;
  onScanDone(handler: (report: ScanReport) => void): Promise<Unlisten>;
  onScanError(handler: (error: AppError) => void): Promise<Unlisten>;
  onCleanProgress(handler: (progress: CleanProgress) => void): Promise<Unlisten>;
  onCleanDone(handler: (report: CleanReport) => void): Promise<Unlisten>;
  onCleanError(handler: (error: AppError) => void): Promise<Unlisten>;
}

export function toAppError(error: unknown): AppError {
  if (typeof error === "object" && error !== null) {
    const candidate = error as { code?: unknown; message?: unknown; detail?: unknown };
    if (typeof candidate.code === "string" && candidate.code.length > 0) {
      return {
        code: candidate.code,
        message: typeof candidate.message === "string" ? candidate.message : candidate.code,
        detail: typeof candidate.detail === "string" ? candidate.detail : undefined,
      };
    }
    if (typeof candidate.message === "string") {
      return { code: "unknown", message: candidate.message };
    }
  }
  if (typeof error === "string" && error.length > 0) {
    return { code: "unknown", message: error };
  }
  return { code: "unknown", message: "unknown" };
}

export function backendError(code: string, message: string, detail?: string): AppError {
  return { code, message, detail };
}
