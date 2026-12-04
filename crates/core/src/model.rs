//! Wire and domain models shared by the engine, the CLI, the Tauri shell, and
//! the web UI. Every type that crosses the IPC boundary serializes camelCase,
//! while the on-disk rule catalogue uses snake_case.
//!
//! Invariants:
//! - The UI never receives a path it may delete. Cleaning is addressed by
//!   `rule_id` only; the engine re-resolves paths from the catalogue.
//! - Byte counts are "reclaimable" (older than the rule threshold, not kept by
//!   a `keep` pattern, not a reparse point). Denied entries are never reported
//!   as zero-byte success; they are counted separately.
//! - Every rule in a report carries its pack and domain so an older UI can
//!   group a newer ruleset without a hardcoded catalogue.

use serde::{Deserialize, Serialize};

/// Top-level grouping shown in the UI. Kept intentionally small so the main
/// screen stays scannable; `domain` provides the second level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Pack {
    Core,
    Browser,
    Dev,
    App,
    Cloud,
    Virt,
}

impl Pack {
    pub const ALL: [Pack; 6] = [
        Pack::Core,
        Pack::Browser,
        Pack::Dev,
        Pack::App,
        Pack::Cloud,
        Pack::Virt,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Pack::Core => "core",
            Pack::Browser => "browser",
            Pack::Dev => "dev",
            Pack::App => "app",
            Pack::Cloud => "cloud",
            Pack::Virt => "virt",
        }
    }
}

impl std::fmt::Display for Pack {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::str::FromStr for Pack {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "core" => Ok(Pack::Core),
            "browser" => Ok(Pack::Browser),
            "dev" => Ok(Pack::Dev),
            "app" => Ok(Pack::App),
            "cloud" => Ok(Pack::Cloud),
            "virt" => Ok(Pack::Virt),
            other => Err(format!("unknown pack `{other}`")),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Scope {
    User,
    Machine,
}

impl Scope {
    pub fn as_str(self) -> &'static str {
        match self {
            Scope::User => "user",
            Scope::Machine => "machine",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Executor {
    File,
    ApiRecycle,
}

impl Executor {
    pub fn as_str(self) -> &'static str {
        match self {
            Executor::File => "file",
            Executor::ApiRecycle => "api_recycle",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Resolver {
    FixedVolumes,
    SteamLibraries,
    KnownFolders,
}

impl Resolver {
    pub fn as_str(self) -> &'static str {
        match self {
            Resolver::FixedVolumes => "fixed_volumes",
            Resolver::SteamLibraries => "steam_libraries",
            Resolver::KnownFolders => "known_folders",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Measure {
    #[default]
    Allocation,
    Logical,
}

/// How much of a rule is actually usable. `Unscanned` means "we could not read
/// it", never "it is empty"; that distinction is a product requirement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RuleState {
    Hit,
    Empty,
    Unscanned,
    Absent,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PathState {
    Ok,
    Missing,
    Denied,
    Partial,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScanPhase {
    Resolving,
    Scanning,
    Finalizing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CleanPhase {
    Preparing,
    Cleaning,
    Finalizing,
}

/// Stable skip reason codes. The UI owns the localized text; the engine only
/// emits codes. New codes can be added without breaking existing clients.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkipCode {
    Locked,
    Denied,
    NeedsAdmin,
    OwnerRunning,
    ReparsePoint,
    CloudPlaceholder,
    PathTooLong,
    IoError,
    NotFound,
    Protected,
    Cancelled,
    RootMissing,
}

impl SkipCode {
    pub fn as_str(self) -> &'static str {
        match self {
            SkipCode::Locked => "locked",
            SkipCode::Denied => "denied",
            SkipCode::NeedsAdmin => "needs_admin",
            SkipCode::OwnerRunning => "owner_running",
            SkipCode::ReparsePoint => "reparse_point",
            SkipCode::CloudPlaceholder => "cloud_placeholder",
            SkipCode::PathTooLong => "path_too_long",
            SkipCode::IoError => "io_error",
            SkipCode::NotFound => "not_found",
            SkipCode::Protected => "protected",
            SkipCode::Cancelled => "cancelled",
            SkipCode::RootMissing => "root_missing",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedPath {
    /// The catalogue pattern that produced this root, useful for support.
    pub pattern: String,
    pub path: String,
    pub state: PathState,
    pub bytes: u64,
    pub files: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleScan {
    pub rule_id: String,
    pub pack: Pack,
    pub domain: String,
    pub scope: Scope,
    pub executor: Executor,
    pub age_days: u32,
    pub state: RuleState,
    pub bytes: u64,
    pub files: u64,
    pub dirs: u64,
    pub empty_dirs: u64,
    pub denied: u64,
    pub reparse_skipped: u64,
    pub protected_skipped: u64,
    pub requires_admin: bool,
    /// Diagnostic or otherwise sensitive item: the UI must not select it by
    /// default, even when it is cleanable.
    pub opt_in: bool,
    /// Set when an owning application (browser, editor, sync client) is running.
    pub owner_running: Option<String>,
    /// At most a few roots are returned; the detail panel needs examples, not a
    /// full file listing. The clean path never trusts this field.
    pub resolved: Vec<ResolvedPath>,
    pub newest_write: Option<String>,
    pub elapsed_ms: u64,
    /// Machine-readable diagnostic code, localized by the UI.
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanTotals {
    pub bytes: u64,
    pub files: u64,
    pub dirs: u64,
    pub empty_dirs: u64,
    pub denied: u64,
    pub reparse_skipped: u64,
    pub protected_skipped: u64,
    pub rule_count: u32,
    pub hit_rules: u32,
    pub unscanned_rules: u32,
    pub absent_rules: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanWarning {
    pub code: String,
    pub rule_ids: Vec<String>,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanReport {
    pub schema_version: u32,
    pub run_id: String,
    pub started_at: String,
    pub finished_at: String,
    pub duration_ms: u64,
    pub elevated: bool,
    pub ruleset_version: u32,
    pub totals: ScanTotals,
    pub rules: Vec<RuleScan>,
    pub volumes: Vec<VolumeInfo>,
    pub warnings: Vec<ScanWarning>,
    pub cancelled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanProgress {
    pub run_id: String,
    pub phase: ScanPhase,
    pub rules_total: u32,
    pub rules_done: u32,
    pub bytes_found: u64,
    pub files_found: u64,
    pub current_rule_id: Option<String>,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanStarted {
    pub run_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanStarted {
    pub run_id: String,
    pub rule_ids: Vec<String>,
    pub bytes: u64,
    pub files: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanProgress {
    pub run_id: String,
    pub phase: CleanPhase,
    pub rules_total: u32,
    pub rules_done: u32,
    pub removed_files: u64,
    pub freed_bytes: u64,
    pub current_rule_id: Option<String>,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkipCount {
    pub code: SkipCode,
    pub count: u64,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkipSample {
    pub code: SkipCode,
    pub path: String,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanTotals {
    pub selected_bytes: u64,
    pub selected_files: u64,
    pub removed_files: u64,
    pub removed_dirs: u64,
    pub freed_bytes: u64,
    pub failed: u64,
    pub skipped: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleClean {
    pub rule_id: String,
    pub removed_files: u64,
    pub removed_dirs: u64,
    pub freed_bytes: u64,
    pub failed: u64,
    pub skipped: u64,
    pub skip_codes: Vec<SkipCode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanReport {
    pub schema_version: u32,
    pub run_id: String,
    pub started_at: String,
    pub finished_at: String,
    pub duration_ms: u64,
    pub elevated: bool,
    pub cancelled: bool,
    pub totals: CleanTotals,
    pub rules: Vec<RuleClean>,
    pub skips: Vec<SkipCount>,
    pub samples: Vec<SkipSample>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VolumeInfo {
    /// Volume identity, e.g. `C:`.
    pub id: String,
    pub label: Option<String>,
    pub mount_point: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
    pub is_system: bool,
    /// `fixed`, `removable`, `network`, `unknown`.
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    /// `system`, `zh-CN`, or `en-US`.
    pub language: String,
    /// `system`, `light`, or `dark`.
    pub theme: String,
    pub keep_history: bool,
    pub show_skipped: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: "system".into(),
            theme: "system".into(),
            keep_history: true,
            show_skipped: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppContext {
    pub app_version: String,
    pub ruleset_version: u32,
    pub rule_count: u32,
    pub elevated: bool,
    pub platform: String,
    pub volumes: Vec<VolumeInfo>,
    pub logs_dir: String,
    pub data_dir: String,
    pub settings: Settings,
    /// Whether the running executable is the registered per-user installation.
    /// Copies started from elsewhere must not offer in-app updates.
    pub installed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanHistoryEntry {
    pub run_id: String,
    pub scanned_at: String,
    pub bytes: u64,
    pub files: u64,
    pub duration_ms: u64,
    pub elevated: bool,
}
