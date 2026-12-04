import rulesJson from "../../generated/rules.json";
import { version as appVersion } from "../../../package.json";
import type {
  AppContext,
  AppError,
  CleanProgress,
  CleanReport,
  CleanStarted,
  CleanTotals,
  Executor,
  Pack,
  PathState,
  ResolvedPath,
  RuleClean,
  RuleScan,
  ScanHistoryEntry,
  ScanPhase,
  ScanProgress,
  ScanReport,
  ScanStarted,
  Scope,
  Settings,
  SkipCode,
  SkipCount,
  SkipSample,
  UpdateInfo,
  UpdateProgress,
  VolumeInfo,
} from "../../types";
import { DEFAULT_SETTINGS } from "../defaults";
import type { Backend, Unlisten } from "./types";
import { backendError } from "./types";

// ---------------------------------------------------------------------------
// Generated ruleset metadata
// ---------------------------------------------------------------------------

interface GeneratedRule {
  id: string;
  pack: Pack;
  domain: string;
  scope: Scope;
  executor: Executor;
  ageDays: number;
  paths: string[];
  keep: string[];
  ownerProcess: string[];
  requiresAdmin: boolean;
  optIn: boolean;
}

const GENERATED_RULES = (rulesJson as { version: number; rules: GeneratedRule[] }).rules;
const MB = 1024 * 1024;

/**
 * The browser preview has no updater backend. Loading the page with
 * `?update=0.3.0` fakes an available release so the update UI can be reviewed
 * (and screenshotted) without a Windows build.
 */
const MOCK_UPDATE_VERSION =
  typeof window === "undefined"
    ? null
    : new URLSearchParams(window.location.search).get("update");

// ---------------------------------------------------------------------------
// Demo patient: a plausible developer workstation
// ---------------------------------------------------------------------------

const MOCK_HOME = "C:\\Users\\demo";

const ENV: Record<string, string> = {
  LOCALAPPDATA: `${MOCK_HOME}\\AppData\\Local`,
  APPDATA: `${MOCK_HOME}\\AppData\\Roaming`,
  TEMP: `${MOCK_HOME}\\AppData\\Local\\Temp`,
  TMP: `${MOCK_HOME}\\AppData\\Local\\Temp`,
  USERPROFILE: MOCK_HOME,
  SystemRoot: "C:\\Windows",
  ProgramData: "C:\\ProgramData",
};

function resolveMockPath(pattern: string): string {
  let resolved = pattern.replace(/%([A-Za-z0-9_]+)%/g, (match, name: string) => ENV[name] ?? match);
  if (!/^[A-Za-z]:\\/.test(resolved)) {
    if (resolved.startsWith("$Recycle.Bin")) resolved = `C:\\${resolved}`;
    else if (resolved.startsWith("steamapps")) resolved = `D:\\SteamLibrary\\${resolved}`;
    else resolved = `${MOCK_HOME}\\Documents\\${resolved}`;
  }
  return resolved
    .replace(/\\\*\*$/, "")
    .replace(/\\\*\\/g, "\\Default\\")
    .replace(/\*/g, "sample");
}

interface RuleOverride {
  bytes?: number;
  files?: number;
  state?: RuleScan["state"];
  ownerRunning?: string;
  denied?: number;
  protectedSkipped?: number;
  reparseSkipped?: number;
  emptyDirs?: number;
}

/**
 * Representative sizes per requirement: core ≈2.8 GB, browser 447 MB,
 * dev 1.1 GB, app 620 MB, cloud 84 MB, virt 1.2 GB. Three rules are blocked
 * by a running owner process and two system rules are unscanned.
 */
const OVERRIDES: Record<string, RuleOverride> = {
  "SYS-TEMP-USER": {
    bytes: 2150 * MB,
    files: 21340,
    denied: 37,
    protectedSkipped: 12,
    reparseSkipped: 4,
    emptyDirs: 96,
  },
  "WIN-CRASH-WER-USER": { bytes: 128 * MB, files: 412, protectedSkipped: 2 },
  "WIN-CRASH-USERDUMPS": { bytes: 256 * MB, files: 6 },
  "WIN-CACHE-THUMB": { bytes: 160 * MB, files: 780 },
  "WIN-CACHE-INET": { bytes: 96 * MB, files: 1204 },
  "WIN-CACHE-ICON": { bytes: 32 * MB, files: 96 },
  "WIN-CACHE-THUMBDEL": { bytes: 24 * MB, files: 42, emptyDirs: 3 },
  "SYS-TEMP-MACHINE": { state: "unscanned", denied: 1 },
  "WIN-UPD-DOWNLOAD": { state: "unscanned", denied: 1 },

  "BR-CHROME-CACHE": { bytes: 256 * MB, files: 8940, ownerRunning: "chrome.exe" },
  "BR-EDGE-CACHE": { bytes: 120 * MB, files: 4200, denied: 12, protectedSkipped: 3 },
  "BR-FF-CACHE": { bytes: 48 * MB, files: 1560 },
  "BR-FF-STARTUP": { bytes: 15 * MB, files: 320 },
  "BR-FF-CRASH": { bytes: 8 * MB, files: 140 },

  "DEV-VSC-CACHE": { bytes: 768 * MB, files: 18220, ownerRunning: "Code.exe" },
  "DEV-VS-CMC": { bytes: 204 * MB, files: 3890, protectedSkipped: 5 },
  "DEV-GRADLE-DAEMON": { bytes: 96 * MB, files: 640, reparseSkipped: 2 },
  "DEV-DOTNET-TEMP": { bytes: 60 * MB, files: 1520, protectedSkipped: 8 },

  "APP-SLACK": { bytes: 160 * MB, files: 3120 },
  "APP-DISCORD": { bytes: 140 * MB, files: 2650 },
  "APP-ZOOM": { bytes: 96 * MB, files: 1800 },
  "APP-OFFICE-ROAM": { bytes: 72 * MB, files: 1120 },
  "APP-OBS-LOG": { bytes: 28 * MB, files: 260 },
  "APP-STEAM-DL": { bytes: 64 * MB, files: 88 },
  "UWP-TEMPSTATE": { bytes: 40 * MB, files: 620 },
  "UWP-AC-TEMP": { bytes: 20 * MB, files: 310, denied: 2 },

  "CLOUD-ONEDRIVE-LOG": { bytes: 60 * MB, files: 1840, ownerRunning: "OneDrive.exe" },
  "CLOUD-GDRIVE-LOG": { bytes: 16 * MB, files: 410 },
  "CLOUD-DROPBOX-LOG": { bytes: 8 * MB, files: 220 },

  "VIRT-VBOX-LOG": { bytes: 1228 * MB, files: 32, protectedSkipped: 1 },
};

const ABSENT_RULES = new Set([
  "WIN-UPD-BT",
  "WIN-UPD-WS",
  "WIN-UPD-REAGENT",
  "WIN-LOG-IIS",
  "WIN-CRASH-MEMORY",
  "WIN-POL-RECYCLE",
  "APP-BNET",
  "DEV-CHOCO",
]);

function buildRule(meta: GeneratedRule, index: number): RuleScan {
  const override = OVERRIDES[meta.id] ?? {};
  const state = override.state ?? (override.bytes ? "hit" : ABSENT_RULES.has(meta.id) ? "absent" : "empty");
  const bytes = state === "hit" ? override.bytes ?? 0 : 0;
  const files = state === "hit" ? override.files ?? 0 : 0;
  const resolvedState: PathState =
    state === "unscanned" ? "denied" : state === "absent" || state === "error" ? "missing" : "ok";
  const resolved: ResolvedPath[] = meta.paths.map((pattern, pathIndex) => ({
    pattern,
    path: resolveMockPath(pattern),
    state: resolvedState,
    bytes: pathIndex === 0 ? bytes : 0,
    files: pathIndex === 0 ? files : 0,
  }));
  const newestWrite =
    state === "hit"
      ? new Date(Date.now() - (meta.ageDays + 6) * 86_400_000).toISOString()
      : null;
  return {
    ruleId: meta.id,
    pack: meta.pack,
    domain: meta.domain,
    scope: meta.scope,
    executor: meta.executor,
    ageDays: meta.ageDays,
    state,
    bytes,
    files,
    dirs: files > 0 ? Math.max(1, Math.round(files / 12)) : 0,
    emptyDirs: override.emptyDirs ?? (files > 0 ? Math.round(files / 300) : 0),
    denied: override.denied ?? 0,
    reparseSkipped: override.reparseSkipped ?? 0,
    protectedSkipped: override.protectedSkipped ?? 0,
    requiresAdmin: meta.requiresAdmin,
    optIn: meta.optIn,
    ownerRunning: override.ownerRunning ?? null,
    resolved,
    newestWrite,
    elapsedMs: 8 + (index % 37) * 4,
    error: null,
  };
}

function buildRules(): RuleScan[] {
  return GENERATED_RULES.map((meta, index) => buildRule(meta, index));
}

// ---------------------------------------------------------------------------
// Volumes / context / settings
// ---------------------------------------------------------------------------

function demoVolumes(): VolumeInfo[] {
  return [
    {
      id: "C:",
      label: "System",
      mountPoint: "C:\\",
      totalBytes: 512_110_190_592,
      freeBytes: 67_108_864_000,
      isSystem: true,
      kind: "fixed",
    },
    {
      id: "D:",
      label: "Data",
      mountPoint: "D:\\",
      totalBytes: 1_000_204_886_016,
      freeBytes: 512_110_190_592,
      isSystem: false,
      kind: "fixed",
    },
  ];
}

const SETTINGS_KEY = "space-sweeper.settings";
const HISTORY_KEY = "space-sweeper.history";

function readStorage<T extends object>(key: string, fallback: T): T {
  try {
    const raw = typeof localStorage === "undefined" ? null : localStorage.getItem(key);
    if (!raw) return fallback;
    return { ...fallback, ...(JSON.parse(raw) as T) };
  } catch {
    return fallback;
  }
}

function readHistory(): ScanHistoryEntry[] {
  try {
    const raw = typeof localStorage === "undefined" ? null : localStorage.getItem(HISTORY_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw) as ScanHistoryEntry[];
    return Array.isArray(parsed) ? parsed : [];
  } catch {
    return [];
  }
}

function writeHistory(entries: ScanHistoryEntry[]): void {
  try {
    localStorage.setItem(HISTORY_KEY, JSON.stringify(entries.slice(0, 30)));
  } catch {
    // Private browsing may block storage; mock still works for the current run.
  }
}

function currentSettings(): Settings {
  return readStorage<Settings>(SETTINGS_KEY, DEFAULT_SETTINGS);
}

function persistSettings(settings: Settings): void {
  try {
    localStorage.setItem(SETTINGS_KEY, JSON.stringify(settings));
  } catch {
    // Ignore storage failures in preview mode.
  }
}

// ---------------------------------------------------------------------------
// Report builders
// ---------------------------------------------------------------------------

function buildScanReport(
  rules: RuleScan[],
  runId: string,
  startedAt: string,
  startedMs: number,
  cancelled: boolean,
): ScanReport {
  const totals = {
    bytes: rules.reduce((sum, rule) => sum + rule.bytes, 0),
    files: rules.reduce((sum, rule) => sum + rule.files, 0),
    dirs: rules.reduce((sum, rule) => sum + rule.dirs, 0),
    emptyDirs: rules.reduce((sum, rule) => sum + rule.emptyDirs, 0),
    denied: rules.reduce((sum, rule) => sum + rule.denied, 0),
    reparseSkipped: rules.reduce((sum, rule) => sum + rule.reparseSkipped, 0),
    protectedSkipped: rules.reduce((sum, rule) => sum + rule.protectedSkipped, 0),
    ruleCount: rules.length,
    hitRules: rules.filter((rule) => rule.state === "hit").length,
    unscannedRules: rules.filter((rule) => rule.state === "unscanned").length,
    absentRules: rules.filter((rule) => rule.state === "absent").length,
  };
  return {
    schemaVersion: 1,
    runId,
    startedAt,
    finishedAt: new Date().toISOString(),
    durationMs: Math.max(0, Date.now() - startedMs),
    elevated: false,
    rulesetVersion: rulesJson.version,
    totals,
    rules,
    volumes: demoVolumes(),
    warnings: [],
    cancelled,
  };
}

function rememberHistory(report: ScanReport): void {
  if (!currentSettings().keepHistory) return;
  const entry: ScanHistoryEntry = {
    runId: report.runId,
    scannedAt: report.finishedAt,
    bytes: report.totals.bytes,
    files: report.totals.files,
    durationMs: report.durationMs,
    elevated: report.elevated,
  };
  writeHistory([entry, ...readHistory().filter((item) => item.runId !== entry.runId)]);
}

// ---------------------------------------------------------------------------
// Event plumbing
// ---------------------------------------------------------------------------

type Handler<T> = (payload: T) => void;

function channel<T>() {
  const listeners = new Set<Handler<T>>();
  return {
    emit(payload: T) {
      for (const listener of listeners) {
        try {
          listener(payload);
        } catch {
          // A broken listener must not stop the simulation.
        }
      }
    },
    subscribe(handler: Handler<T>): Promise<Unlisten> {
      listeners.add(handler);
      return Promise.resolve(() => listeners.delete(handler));
    },
  };
}

const scanProgressChannel = channel<ScanProgress>();
const scanDoneChannel = channel<ScanReport>();
const scanErrorChannel = channel<AppError>();
const cleanProgressChannel = channel<CleanProgress>();
const cleanDoneChannel = channel<CleanReport>();
const cleanErrorChannel = channel<AppError>();

// ---------------------------------------------------------------------------
// Scan simulation
// ---------------------------------------------------------------------------

const SCAN_DURATION_MS = 2500;
const CLEAN_DURATION_MS = 2000;
const TICK_MS = 100;

interface ScanRun {
  runId: string;
  startedAt: number;
  startedIso: string;
  rules: RuleScan[];
  totalBytes: number;
  totalFiles: number;
  timer: ReturnType<typeof setInterval> | null;
  rulesDone: number;
}

interface CleanPlan {
  rule: RuleScan;
  removedFiles: number;
  removedDirs: number;
  freedBytes: number;
  failed: number;
  skipped: number;
  skipCodes: SkipCode[];
}

interface CleanRun {
  runId: string;
  startedAt: number;
  startedIso: string;
  plans: CleanPlan[];
  totalRemoved: number;
  totalFreed: number;
  totalSkipped: number;
  totalFailed: number;
  completed: number;
  timer: ReturnType<typeof setInterval> | null;
}

let activeScan: ScanRun | null = null;
let activeClean: CleanRun | null = null;
let lastReport: ScanReport | null = null;

function scanProgressFor(run: ScanRun): ScanProgress {
  const elapsed = Date.now() - run.startedAt;
  const ratio = Math.min(1, elapsed / SCAN_DURATION_MS);
  let phase: ScanPhase = "resolving";
  if (ratio >= 0.16 && ratio < 0.9) phase = "scanning";
  else if (ratio >= 0.9) phase = "finalizing";
  const scanningRatio = Math.min(1, Math.max(0, (ratio - 0.16) / 0.74));
  const rulesDone =
    phase === "resolving"
      ? 0
      : Math.min(run.rules.length, Math.floor(scanningRatio * run.rules.length));
  const currentIndex = Math.min(run.rules.length - 1, Math.max(0, rulesDone));
  return {
    runId: run.runId,
    phase,
    rulesTotal: run.rules.length,
    rulesDone: phase === "finalizing" ? run.rules.length : rulesDone,
    bytesFound: Math.round(run.totalBytes * scanningRatio),
    filesFound: Math.round(run.totalFiles * scanningRatio),
    currentRuleId: run.rules[currentIndex]?.ruleId ?? null,
    elapsedMs: elapsed,
  };
}

function finishScan(run: ScanRun, cancelled: boolean): void {
  if (run.timer) clearInterval(run.timer);
  run.timer = null;
  if (activeScan === run) activeScan = null;
  const completed = cancelled
    ? run.rules.slice(0, Math.max(0, run.rulesDone))
    : run.rules;
  const report = buildScanReport(
    completed,
    run.runId,
    run.startedIso,
    run.startedAt,
    cancelled,
  );
  lastReport = report;
  rememberHistory(report);
  scanDoneChannel.emit(report);
}

function tickScan(run: ScanRun): void {
  const progress = scanProgressFor(run);
  run.rulesDone = progress.rulesDone;
  scanProgressChannel.emit(progress);
  if (Date.now() - run.startedAt >= SCAN_DURATION_MS) finishScan(run, false);
}

function startScan(): ScanStarted {
  if (activeScan || activeClean) {
    throw backendError("busy", "Another scan or cleanup is already running");
  }
  const rules = buildRules();
  const startedAt = Date.now();
  const run: ScanRun = {
    runId: `mock-scan-${startedAt.toString(36)}`,
    startedAt,
    startedIso: new Date(startedAt).toISOString(),
    rules,
    totalBytes: rules.reduce((sum, rule) => sum + rule.bytes, 0),
    totalFiles: rules.reduce((sum, rule) => sum + rule.files, 0),
    timer: null,
    rulesDone: 0,
  };
  activeScan = run;
  scanProgressChannel.emit(scanProgressFor(run));
  run.timer = setInterval(() => tickScan(run), TICK_MS);
  return { runId: run.runId };
}

function cancelScan(runId: string): void {
  if (!activeScan || activeScan.runId !== runId) return;
  const run = activeScan;
  if (run.timer) clearInterval(run.timer);
  run.timer = null;
  setTimeout(() => finishScan(run, true), 180);
}

// ---------------------------------------------------------------------------
// Clean simulation
// ---------------------------------------------------------------------------

function buildCleanPlan(rule: RuleScan, index: number): CleanPlan {
  const skipFromOwner = rule.denied > 0 ? 4 : 0;
  const skipFromPattern = index % 3 === 0 ? 3 : 0;
  const skipped = Math.min(rule.files, skipFromOwner + skipFromPattern);
  const failed = rule.files > 8 && index % 5 === 0 ? 1 : 0;
  const removedFiles = Math.max(0, rule.files - skipped - failed);
  const freedBytes = rule.files > 0 ? Math.round((rule.bytes * removedFiles) / rule.files) : 0;
  const skipCodes: SkipCode[] = [];
  if (skipFromOwner > 0) skipCodes.push("locked");
  if (skipFromPattern > 0) skipCodes.push(index % 2 === 0 ? "denied" : "protected");
  return {
    rule,
    removedFiles,
    removedDirs: rule.dirs,
    freedBytes,
    failed,
    skipped,
    skipCodes,
  };
}

function buildCleanReport(run: CleanRun, cancelled: boolean): CleanReport {
  const completed = cancelled ? run.plans.slice(0, Math.max(0, run.completed)) : run.plans;
  const rules: RuleClean[] = completed.map((plan) => ({
    ruleId: plan.rule.ruleId,
    removedFiles: plan.removedFiles,
    removedDirs: plan.removedDirs,
    freedBytes: plan.freedBytes,
    failed: plan.failed,
    skipped: plan.skipped,
    skipCodes: plan.skipCodes,
  }));
  // Selection stays the full original selection even when the run is cancelled;
  // only removed/freed counters reflect the completed work.
  const selectedBytes = run.plans.reduce((sum, plan) => sum + plan.rule.bytes, 0);
  const selectedFiles = run.plans.reduce((sum, plan) => sum + plan.rule.files, 0);
  const totals: CleanTotals = {
    selectedBytes,
    selectedFiles,
    removedFiles: completed.reduce((sum, plan) => sum + plan.removedFiles, 0),
    removedDirs: completed.reduce((sum, plan) => sum + plan.removedDirs, 0),
    freedBytes: completed.reduce((sum, plan) => sum + plan.freedBytes, 0),
    failed: completed.reduce((sum, plan) => sum + plan.failed, 0),
    skipped: completed.reduce((sum, plan) => sum + plan.skipped, 0),
  };
  const skipMap = new Map<SkipCode, SkipCount>();
  const samples: SkipSample[] = [];
  for (const plan of completed) {
    if (plan.skipped === 0 || plan.skipCodes.length === 0) continue;
    // Distribute the skipped count exactly across the reason codes so the
    // summary's "skipped" total always equals the sum of the reason rows.
    const baseCount = Math.floor(plan.skipped / plan.skipCodes.length);
    const countRemainder = plan.skipped % plan.skipCodes.length;
    const skipBytes = Math.max(0, plan.rule.bytes - plan.freedBytes);
    const baseBytes = Math.floor(skipBytes / plan.skipCodes.length);
    const byteRemainder = skipBytes % plan.skipCodes.length;
    for (const [codeIndex, code] of plan.skipCodes.entries()) {
      const count = baseCount + (codeIndex < countRemainder ? 1 : 0);
      if (count === 0) continue;
      const bytes = baseBytes + (codeIndex < byteRemainder ? 1 : 0);
      const existing = skipMap.get(code) ?? { code, count: 0, bytes: 0 };
      existing.count += count;
      existing.bytes += bytes;
      skipMap.set(code, existing);
    }
    if (samples.length < 20) {
      const base = plan.rule.resolved[0]?.path ?? `${MOCK_HOME}\\AppData\\Local\\Temp`;
      for (const [index, code] of plan.skipCodes.entries()) {
        if (samples.length >= 20) break;
        samples.push({
          code,
          path: `${base}\\sample-${plan.rule.ruleId.toLowerCase()}-${index + 1}.tmp`,
          detail: null,
        });
      }
    }
  }
  const skips = [...skipMap.values()].sort((a, b) => b.count - a.count || b.bytes - a.bytes);
  return {
    schemaVersion: 1,
    runId: run.runId,
    startedAt: run.startedIso,
    finishedAt: new Date().toISOString(),
    durationMs: Math.max(0, Date.now() - run.startedAt),
    elevated: false,
    cancelled,
    totals,
    rules,
    skips,
    samples,
  };
}

function cleanProgressFor(run: CleanRun): CleanProgress {
  const elapsed = Date.now() - run.startedAt;
  const ratio = Math.min(1, elapsed / CLEAN_DURATION_MS);
  let phase: CleanProgress["phase"] = "preparing";
  if (ratio >= 0.1 && ratio < 0.92) phase = "cleaning";
  else if (ratio >= 0.92) phase = "finalizing";
  const work = Math.min(1, Math.max(0, (ratio - 0.1) / 0.82));
  const rulesDone =
    phase === "preparing"
      ? 0
      : Math.min(run.plans.length, Math.floor(work * run.plans.length));
  const currentIndex = Math.min(run.plans.length - 1, Math.max(0, rulesDone));
  return {
    runId: run.runId,
    phase,
    rulesTotal: run.plans.length,
    rulesDone: phase === "finalizing" ? run.plans.length : rulesDone,
    removedFiles: Math.round(run.totalRemoved * work),
    freedBytes: Math.round(run.totalFreed * work),
    currentRuleId: run.plans[currentIndex]?.rule.ruleId ?? null,
    elapsedMs: elapsed,
  };
}

function finishClean(run: CleanRun, cancelled: boolean): void {
  if (run.timer) clearInterval(run.timer);
  run.timer = null;
  if (activeClean === run) activeClean = null;
  cleanDoneChannel.emit(buildCleanReport(run, cancelled));
}

function tickClean(run: CleanRun): void {
  const progress = cleanProgressFor(run);
  run.completed = progress.rulesDone;
  cleanProgressChannel.emit(progress);
  if (Date.now() - run.startedAt >= CLEAN_DURATION_MS) finishClean(run, false);
}

function startClean(ruleIds: string[]): CleanStarted {
  if (activeScan || activeClean) {
    throw backendError("busy", "Another scan or cleanup is already running");
  }
  if (!lastReport) throw backendError("no_scan", "No scan result available");
  if (ruleIds.length === 0) throw backendError("no_selection", "No rules selected");
  const report = lastReport;
  const selectedRules = ruleIds
    .map((ruleId) => report.rules.find((rule) => rule.ruleId === ruleId))
    .filter((rule): rule is RuleScan => rule !== undefined);
  if (selectedRules.length === 0) throw backendError("no_selection", "No known rules selected");
  const plans = selectedRules.map((rule, index) => buildCleanPlan(rule, index));
  const startedAt = Date.now();
  const run: CleanRun = {
    runId: `mock-clean-${startedAt.toString(36)}`,
    startedAt,
    startedIso: new Date(startedAt).toISOString(),
    plans,
    totalRemoved: plans.reduce((sum, plan) => sum + plan.removedFiles, 0),
    totalFreed: plans.reduce((sum, plan) => sum + plan.freedBytes, 0),
    totalSkipped: plans.reduce((sum, plan) => sum + plan.skipped, 0),
    totalFailed: plans.reduce((sum, plan) => sum + plan.failed, 0),
    completed: 0,
    timer: null,
  };
  activeClean = run;
  cleanProgressChannel.emit(cleanProgressFor(run));
  run.timer = setInterval(() => tickClean(run), TICK_MS);
  const bytes = selectedRules.reduce((sum, rule) => sum + rule.bytes, 0);
  const files = selectedRules.reduce((sum, rule) => sum + rule.files, 0);
  return { runId: run.runId, ruleIds: selectedRules.map((rule) => rule.ruleId), bytes, files };
}

function cancelClean(runId: string): void {
  if (!activeClean || activeClean.runId !== runId) return;
  const run = activeClean;
  if (run.timer) clearInterval(run.timer);
  run.timer = null;
  setTimeout(() => finishClean(run, true), 160);
}

// ---------------------------------------------------------------------------
// Backend implementation
// ---------------------------------------------------------------------------

export const mockBackend: Backend = {
  isTauri: false,

  async getAppContext(): Promise<AppContext> {
    return {
      appVersion,
      rulesetVersion: rulesJson.version,
      ruleCount: GENERATED_RULES.length,
      elevated: false,
      platform: "win32",
      volumes: demoVolumes(),
      logsDir: "C:\\Users\\demo\\AppData\\Local\\SpaceSweeper\\logs",
      dataDir: "C:\\Users\\demo\\AppData\\Roaming\\SpaceSweeper",
      settings: currentSettings(),
      installed: true,
    };
  },

  async scanStart(): Promise<ScanStarted> {
    return startScan();
  },

  async scanCancel(runId: string): Promise<void> {
    cancelScan(runId);
  },

  async cleanStart(ruleIds: string[]): Promise<CleanStarted> {
    return startClean(ruleIds);
  },

  async cleanCancel(runId: string): Promise<void> {
    cancelClean(runId);
  },

  async getSettings(): Promise<Settings> {
    return currentSettings();
  },

  async setSettings(settings: Settings): Promise<Settings> {
    persistSettings(settings);
    return settings;
  },

  async openLogsDir(): Promise<void> {
    throw backendError("platform", "The browser preview cannot open the logs folder");
  },

  async relaunchElevated(): Promise<void> {
    throw backendError("platform", "The browser preview cannot request administrator rights");
  },

  async scanHistory(): Promise<ScanHistoryEntry[]> {
    return currentSettings().keepHistory ? readHistory() : [];
  },

  async checkUpdate(): Promise<UpdateInfo | null> {
    if (!MOCK_UPDATE_VERSION) return null;
    return {
      version: MOCK_UPDATE_VERSION,
      currentVersion: appVersion,
      notes: "Browser preview: this release note is generated by the mock backend.",
      date: new Date().toISOString(),
    };
  },

  async installUpdate(onProgress: (progress: UpdateProgress) => void): Promise<void> {
    if (!MOCK_UPDATE_VERSION) {
      throw backendError("platform", "The browser preview cannot install updates");
    }
    const total = 12 * MB;
    for (let sent = 0; sent < total; sent += MB) {
      onProgress({ phase: "downloading", downloaded: sent, total });
      await new Promise((resolve) => setTimeout(resolve, 40));
    }
    onProgress({ phase: "installing", downloaded: total, total });
  },

  onScanProgress: (handler) => scanProgressChannel.subscribe(handler),
  onScanDone: (handler) => scanDoneChannel.subscribe(handler),
  onScanError: (handler) => scanErrorChannel.subscribe(handler),
  onCleanProgress: (handler) => cleanProgressChannel.subscribe(handler),
  onCleanDone: (handler) => cleanDoneChannel.subscribe(handler),
  onCleanError: (handler) => cleanErrorChannel.subscribe(handler),
};
