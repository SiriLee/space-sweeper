// Wire types mirroring crates/core/src/model.rs.
// Keep this file boring: it is the contract between Rust and TypeScript.
// All field names are camelCase; all byte counts are reclaimable bytes.

export type Pack = "core" | "browser" | "dev" | "app" | "cloud" | "virt";
export const PACKS: readonly Pack[] = ["core", "browser", "dev", "app", "cloud", "virt"];

export type Scope = "user" | "machine";
export type Executor = "file" | "api_recycle";
export type Measure = "allocation" | "logical";
export type RuleState = "hit" | "empty" | "unscanned" | "absent" | "error";
export type PathState = "ok" | "missing" | "denied" | "partial";
export type ScanPhase = "resolving" | "scanning" | "finalizing";
export type CleanPhase = "preparing" | "cleaning" | "finalizing";

export type SkipCode =
  | "locked"
  | "denied"
  | "needs_admin"
  | "owner_running"
  | "reparse_point"
  | "cloud_placeholder"
  | "path_too_long"
  | "io_error"
  | "not_found"
  | "protected"
  | "cancelled"
  | "root_missing";

export interface AppError {
  code: string;
  message: string;
  detail?: string;
}

export interface ResolvedPath {
  pattern: string;
  path: string;
  state: PathState;
  bytes: number;
  files: number;
}

export interface RuleScan {
  ruleId: string;
  pack: Pack;
  domain: string;
  scope: Scope;
  executor: Executor;
  ageDays: number;
  state: RuleState;
  bytes: number;
  files: number;
  dirs: number;
  emptyDirs: number;
  denied: number;
  reparseSkipped: number;
  protectedSkipped: number;
  requiresAdmin: boolean;
  /** Diagnostic/sensitive item; never selected by default. */
  optIn: boolean;
  ownerRunning?: string | null;
  resolved: ResolvedPath[];
  newestWrite?: string | null;
  elapsedMs: number;
  error?: string | null;
}

export interface ScanTotals {
  bytes: number;
  files: number;
  dirs: number;
  emptyDirs: number;
  denied: number;
  reparseSkipped: number;
  protectedSkipped: number;
  ruleCount: number;
  hitRules: number;
  unscannedRules: number;
  absentRules: number;
}

export interface ScanWarning {
  code: string;
  ruleIds: string[];
  detail: string;
}

export interface ScanReport {
  schemaVersion: number;
  runId: string;
  startedAt: string;
  finishedAt: string;
  durationMs: number;
  elevated: boolean;
  rulesetVersion: number;
  totals: ScanTotals;
  rules: RuleScan[];
  volumes: VolumeInfo[];
  warnings: ScanWarning[];
  cancelled: boolean;
}

export interface ScanProgress {
  runId: string;
  phase: ScanPhase;
  rulesTotal: number;
  rulesDone: number;
  bytesFound: number;
  filesFound: number;
  currentRuleId?: string | null;
  elapsedMs: number;
}

export interface ScanStarted {
  runId: string;
}

export interface CleanStarted {
  runId: string;
  ruleIds: string[];
  bytes: number;
  files: number;
}

export interface CleanProgress {
  runId: string;
  phase: CleanPhase;
  rulesTotal: number;
  rulesDone: number;
  removedFiles: number;
  freedBytes: number;
  currentRuleId?: string | null;
  elapsedMs: number;
}

export interface SkipCount {
  code: SkipCode;
  count: number;
  bytes: number;
}

export interface SkipSample {
  code: SkipCode;
  path: string;
  detail?: string | null;
}

export interface CleanTotals {
  selectedBytes: number;
  selectedFiles: number;
  removedFiles: number;
  removedDirs: number;
  freedBytes: number;
  failed: number;
  skipped: number;
}

export interface RuleClean {
  ruleId: string;
  removedFiles: number;
  removedDirs: number;
  freedBytes: number;
  failed: number;
  skipped: number;
  skipCodes: SkipCode[];
}

export interface CleanReport {
  schemaVersion: number;
  runId: string;
  startedAt: string;
  finishedAt: string;
  durationMs: number;
  elevated: boolean;
  cancelled: boolean;
  totals: CleanTotals;
  rules: RuleClean[];
  skips: SkipCount[];
  samples: SkipSample[];
}

export interface VolumeInfo {
  id: string;
  label?: string | null;
  mountPoint: string;
  totalBytes: number;
  freeBytes: number;
  isSystem: boolean;
  kind: string;
}

export interface Settings {
  language: "system" | "zh-CN" | "en-US" | string;
  theme: "system" | "light" | "dark" | string;
  keepHistory: boolean;
  showSkipped: boolean;
}

export interface AppContext {
  appVersion: string;
  rulesetVersion: number;
  ruleCount: number;
  elevated: boolean;
  platform: string;
  volumes: VolumeInfo[];
  logsDir: string;
  dataDir: string;
  settings: Settings;
  /** False when this executable is a copy outside the registered installation. */
  installed: boolean;
}

/** An update announced by the release manifest. */
export interface UpdateInfo {
  /** Version of the announced release, for example `0.3.0`. */
  version: string;
  /** Version currently running; shown when the manifest is signed for another channel. */
  currentVersion: string;
  /** Release notes from the manifest, if the release provided any. */
  notes: string | null;
  /** RFC 3339 publish date from the manifest, if provided. */
  date: string | null;
}

/**
 * Progress of an update download. `phase` becomes `installing` once the
 * package is verified and the installer is about to take over: on Windows the
 * process exits at that point, so the UI must not wait for a promise to settle.
 */
export interface UpdateProgress {
  phase: "downloading" | "installing";
  downloaded: number;
  total: number | null;
}

export interface ScanHistoryEntry {
  runId: string;
  scannedAt: string;
  bytes: number;
  files: number;
  durationMs: number;
  elevated: boolean;
}
