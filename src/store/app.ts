import { create } from "zustand";
import { backend, toAppError } from "../lib/backend";
import type { Unlisten } from "../lib/backend";
import { DEFAULT_SETTINGS } from "../lib/defaults";
import {
  defaultSelection,
  selectAll as computeSelectAll,
  togglePack as computeTogglePack,
  toggleRule as computeToggleRule,
} from "../lib/selection";
import type {
  AppContext,
  AppError,
  CleanProgress,
  CleanReport,
  CleanStarted,
  Pack,
  RuleScan,
  ScanHistoryEntry,
  ScanProgress,
  ScanReport,
  Settings,
  UpdateInfo,
  UpdateProgress,
} from "../types";

export type Phase = "idle" | "scanning" | "results" | "cleaning" | "summary";

export type UpdateStatus =
  | "idle"
  | "checking"
  | "up-to-date"
  | "available"
  | "downloading"
  | "installing"
  | "failed";

export interface AppState {
  ready: boolean;
  phase: Phase;
  context: AppContext | null;
  settings: Settings;
  report: ScanReport | null;
  progress: ScanProgress | null;
  cleanProgress: CleanProgress | null;
  cleanReport: CleanReport | null;
  selection: ReadonlySet<string>;
  expanded: ReadonlySet<Pack>;
  error: AppError | null;
  lastScan: ScanHistoryEntry | null;
  scanRunId: string | null;
  cleanRunId: string | null;
  cancelling: boolean;
  startingClean: boolean;
  updateStatus: UpdateStatus;
  updateInfo: UpdateInfo | null;
  updateProgress: UpdateProgress | null;
  updateError: AppError | null;
  updatePromptOpen: boolean;
  init: () => Promise<void>;
  startScan: () => Promise<void>;
  cancelScan: () => Promise<void>;
  startClean: () => Promise<void>;
  cancelClean: () => Promise<void>;
  updateSettings: (patch: Partial<Settings>) => Promise<void>;
  toggleRule: (ruleId: string) => void;
  togglePack: (pack: Pack) => void;
  selectAll: () => void;
  clearSelection: () => void;
  setPackExpanded: (pack: Pack, open: boolean) => void;
  clearError: () => void;
  goIdle: () => void;
  backToResults: () => void;
  checkUpdate: (options?: { silent?: boolean }) => Promise<void>;
  installUpdate: () => Promise<void>;
  promptUpdate: () => void;
  closeUpdatePrompt: () => void;
}

const emptyProgress = (): ScanProgress => ({
  runId: "",
  phase: "resolving",
  rulesTotal: 0,
  rulesDone: 0,
  bytesFound: 0,
  filesFound: 0,
  currentRuleId: null,
  elapsedMs: 0,
});

const emptyCleanProgress = (): CleanProgress => ({
  runId: "",
  phase: "preparing",
  rulesTotal: 0,
  rulesDone: 0,
  removedFiles: 0,
  freedBytes: 0,
  currentRuleId: null,
  elapsedMs: 0,
});

let initStarted = false;
const unsubscribes: Unlisten[] = [];

function historyEntry(report: ScanReport): ScanHistoryEntry {
  return {
    runId: report.runId,
    scannedAt: report.finishedAt,
    bytes: report.totals.bytes,
    files: report.totals.files,
    durationMs: report.durationMs,
    elevated: report.elevated,
  };
}

export const useAppStore = create<AppState>((set, get) => ({
  ready: false,
  phase: "idle",
  context: null,
  settings: { ...DEFAULT_SETTINGS },
  report: null,
  progress: null,
  cleanProgress: null,
  cleanReport: null,
  selection: new Set<string>(),
  expanded: new Set<Pack>(),
  error: null,
  lastScan: null,
  scanRunId: null,
  cleanRunId: null,
  cancelling: false,
  startingClean: false,
  updateStatus: "idle",
  updateInfo: null,
  updateProgress: null,
  updateError: null,
  updatePromptOpen: false,

  async init() {
    if (initStarted) return;
    initStarted = true;
    try {
      const context = await backend.getAppContext();
      set({
        context,
        settings: { ...DEFAULT_SETTINGS, ...context.settings },
        ready: true,
      });
      await subscribeToBackend();
      const history = await backend.scanHistory().catch(() => []);
      set({ lastScan: history[0] ?? null });
      // One manifest request per launch, and only from the registered
      // installation: a stray copy would update into the default directory and
      // leave a second installation behind. Failure stays silent otherwise.
      if (context.installed) void get().checkUpdate({ silent: true });
    } catch (error) {
      set({ ready: true, error: toAppError(error) });
    }
  },

  async startScan() {
    const state = get();
    if (state.phase === "scanning" || state.phase === "cleaning") return;
    set({
      phase: "scanning",
      progress: { ...emptyProgress(), rulesTotal: state.context?.ruleCount ?? 0 },
      selection: new Set<string>(),
      expanded: new Set<Pack>(),
      cleanReport: null,
      cancelling: false,
      startingClean: false,
      error: null,
      scanRunId: null,
    });
    try {
      const started = await backend.scanStart();
      set({ scanRunId: started.runId });
    } catch (error) {
      const hasReport = get().report !== null;
      set({
        phase: hasReport ? "results" : "idle",
        progress: null,
        error: toAppError(error),
      });
    }
  },

  async cancelScan() {
    const { scanRunId, cancelling, phase } = get();
    if (phase !== "scanning" || !scanRunId || cancelling) return;
    set({ cancelling: true });
    try {
      await backend.scanCancel(scanRunId);
    } catch (error) {
      set({ cancelling: false, error: toAppError(error) });
    }
  },

  async startClean() {
    const { report, selection, phase, startingClean } = get();
    if (!report || startingClean || phase === "cleaning" || phase === "scanning") return;
    if (selection.size === 0) {
      set({ error: { code: "no_selection", message: "No rules selected" } });
      return;
    }
    set({ startingClean: true, error: null });
    try {
      const started: CleanStarted = await backend.cleanStart([...selection]);
      set({
        phase: "cleaning",
        cleanRunId: started.runId,
        cleanProgress: {
          ...emptyCleanProgress(),
          runId: started.runId,
          rulesTotal: started.ruleIds.length,
        },
        startingClean: false,
        cancelling: false,
      });
    } catch (error) {
      set({ startingClean: false, error: toAppError(error) });
    }
  },

  async cancelClean() {
    const { cleanRunId, cancelling, phase } = get();
    if (phase !== "cleaning" || !cleanRunId || cancelling) return;
    set({ cancelling: true });
    try {
      await backend.cleanCancel(cleanRunId);
    } catch (error) {
      set({ cancelling: false, error: toAppError(error) });
    }
  },

  async updateSettings(patch) {
    const next: Settings = { ...get().settings, ...patch };
    set({ settings: next });
    try {
      const saved = await backend.setSettings(next);
      set({ settings: { ...next, ...saved } });
    } catch (error) {
      set({ error: toAppError(error) });
    }
  },

  toggleRule(ruleId) {
    const { report, selection } = get();
    const rule = report?.rules.find((item) => item.ruleId === ruleId);
    if (!report || !rule) return;
    set({ selection: computeToggleRule(selection, rule, report.elevated) });
  },

  togglePack(pack) {
    const { report, selection } = get();
    if (!report) return;
    set({ selection: computeTogglePack(report.rules, selection, pack, report.elevated) });
  },

  selectAll() {
    const { report } = get();
    if (!report) return;
    set({ selection: computeSelectAll(report.rules, report.elevated) });
  },

  clearSelection() {
    set({ selection: new Set<string>() });
  },

  setPackExpanded(pack, open) {
    const next = new Set(get().expanded);
    if (open) next.add(pack);
    else next.delete(pack);
    set({ expanded: next });
  },

  clearError() {
    set({ error: null });
  },

  goIdle() {
    set({
      phase: "idle",
      report: null,
      selection: new Set<string>(),
      expanded: new Set<Pack>(),
      progress: null,
      cleanProgress: null,
      cleanReport: null,
      scanRunId: null,
      cleanRunId: null,
      cancelling: false,
      startingClean: false,
      error: null,
    });
  },

  backToResults() {
    if (!get().report) return;
    set({ phase: "results", cleanProgress: null, cancelling: false });
  },

  async checkUpdate(options) {
    if (!get().context?.installed) return;
    const { updateStatus } = get();
    if (
      updateStatus === "checking" ||
      updateStatus === "downloading" ||
      updateStatus === "installing"
    ) {
      return;
    }
    set({ updateStatus: "checking", updateError: null });
    try {
      const info = await backend.checkUpdate();
      if (!info) {
        set({ updateStatus: "up-to-date", updateInfo: null, updateProgress: null });
        return;
      }
      set({
        updateStatus: "available",
        updateInfo: info,
        updateProgress: null,
      });
    } catch (error) {
      if (options?.silent) {
        set({ updateStatus: "idle", updateInfo: null, updateProgress: null });
      } else {
        set({ updateStatus: "failed", updateError: toAppError(error), updateProgress: null });
      }
    }
  },

  async installUpdate() {
    const { updateInfo, updateStatus, phase } = get();
    if (!get().context?.installed) return;
    if (!updateInfo) return;
    if (updateStatus === "downloading" || updateStatus === "installing") return;
    // A running scan or cleanup must not be killed by the installer.
    if (phase === "scanning" || phase === "cleaning") return;
    set({
      updatePromptOpen: false,
      updateError: null,
      updateStatus: "downloading",
      updateProgress: { phase: "downloading", downloaded: 0, total: null },
    });
    try {
      await backend.installUpdate((progress) => {
        set({
          updateProgress: progress,
          updateStatus: progress.phase === "installing" ? "installing" : "downloading",
        });
      });
      // On Windows the process exits while the installer runs, so reaching this
      // line means the platform kept the app alive and a restart is pending.
      set({ updateStatus: "installing" });
    } catch (error) {
      set({
        updateStatus: "failed",
        updateError: toAppError(error),
        updateProgress: null,
      });
    }
  },

  promptUpdate() {
    const { updateInfo, phase } = get();
    if (!updateInfo) return;
    if (phase === "scanning" || phase === "cleaning") return;
    // Downloads and installs run in the background; re-open the dialog to show
    // their state after the user has dismissed the confirmation.
    set({ updatePromptOpen: true });
  },

  closeUpdatePrompt() {
    set({ updatePromptOpen: false });
  },
}));

function handleScanDone(report: ScanReport): void {
  const context = useAppStore.getState().context;
  useAppStore.setState({
    phase: "results",
    report,
    progress: null,
    selection: defaultSelection(report),
    expanded: new Set<Pack>(),
    scanRunId: null,
    cancelling: false,
    cleanReport: null,
    lastScan: historyEntry(report),
    context: context ? { ...context, volumes: report.volumes } : context,
  });
}

function handleScanError(error: AppError): void {
  useAppStore.setState({
    error,
    progress: null,
    scanRunId: null,
    cancelling: false,
    phase: useAppStore.getState().report ? "results" : "idle",
  });
}

function handleCleanDone(report: CleanReport): void {
  useAppStore.setState({
    phase: "summary",
    cleanReport: report,
    cleanProgress: null,
    cleanRunId: null,
    cancelling: false,
  });
}

function handleCleanError(error: AppError): void {
  useAppStore.setState({
    phase: useAppStore.getState().report ? "results" : "idle",
    error,
    cleanProgress: null,
    cleanRunId: null,
    cancelling: false,
    startingClean: false,
  });
}

async function subscribeToBackend(): Promise<void> {
  const unsubs = await Promise.all([
    backend.onScanProgress((progress) => {
      const state = useAppStore.getState();
      if (state.phase === "scanning") {
        useAppStore.setState({ progress, scanRunId: progress.runId || state.scanRunId });
      }
    }),
    backend.onScanDone(handleScanDone),
    backend.onScanError(handleScanError),
    backend.onCleanProgress((progress) => {
      if (useAppStore.getState().phase === "cleaning") {
        useAppStore.setState({ cleanProgress: progress });
      }
    }),
    backend.onCleanDone(handleCleanDone),
    backend.onCleanError(handleCleanError),
  ]);
  unsubscribes.push(...unsubs);
}

export function useRule(ruleId: string | null | undefined): RuleScan | null {
  return useAppStore((state) =>
    ruleId ? (state.report?.rules.find((rule) => rule.ruleId === ruleId) ?? null) : null,
  );
}
