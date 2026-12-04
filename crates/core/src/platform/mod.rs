//! Platform primitive layer.
//!
//! Everything that needs an OS call lives here so the scanning and cleaning
//! logic stays testable on any host. Two real implementations exist:
//!
//! * `WindowsPlatform` — Win32 primitives, long-path aware.
//! * `UnixPlatform` — used so the crate (and the test suite) builds and runs on
//!   Linux; it deliberately reports no volumes and no allocation-size support.
//!
//! `TestingPlatform` is a small, fully injectable implementation used by the
//! integration tests. It only relies on `std`, so the same synthetic-directory
//! suite runs on Linux and Windows.

use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use chrono::{DateTime, Local, SecondsFormat};

use crate::model::{SkipCode, VolumeInfo};

#[cfg(not(windows))]
mod unix;
#[cfg(windows)]
mod windows;

#[cfg(not(windows))]
pub use unix::UnixPlatform;
#[cfg(windows)]
pub use windows::WindowsPlatform;

/// Upper bound on path length before the Windows long-path prefix is added.
/// 260 is the classic MAX_PATH; leave a little room for 8.3 expansion.
pub const LONG_PATH_THRESHOLD: usize = 240;

/// OS primitives used by scan, clean, and the resolvers.
///
/// The trait is object safe and `Send + Sync` because a scan fans a rule set
/// out over a rayon pool.
pub trait Platform: Send + Sync {
    /// All logical volumes with their kind (`fixed`, `removable`, `network`,
    /// `unknown`). The `fixed_volumes` resolver keeps only `fixed`.
    fn volumes(&self) -> Vec<VolumeInfo>;

    /// Whether the current process runs with an elevated token.
    fn is_elevated(&self) -> bool;

    /// Case-insensitive process-name lookup. Returns the name as reported by
    /// the OS so the UI can show "Google Chrome" instead of "chrome.exe".
    fn process_running(&self, names: &[String]) -> Option<String>;

    /// Documents and Desktop, resolved by the OS (never string-concatenated on
    /// Windows).
    fn known_folders(&self) -> Vec<PathBuf>;

    /// Steam library roots, including the Steam installation itself. Empty when
    /// Steam is not installed or the VDF cannot be parsed.
    fn steam_libraries(&self) -> Vec<PathBuf>;

    /// On-disk allocation size, or `None` when the platform cannot report it
    /// (callers then fall back to the logical length and may warn).
    fn allocation_size(&self, path: &Path, meta: &std::fs::Metadata) -> Option<u64>;

    /// Whether `allocation_size` can ever return `Some`. Used to decide whether
    /// a `None` result is worth a report warning.
    fn supports_allocation(&self) -> bool {
        false
    }

    fn delete_file(&self, path: &Path) -> io::Result<()>;

    fn remove_dir(&self, path: &Path) -> io::Result<()>;

    /// Classification of a metadata entry that must not be followed (reparse
    /// point, cloud placeholder). `None` means an ordinary file or directory.
    fn metadata_skip_code(&self, meta: &std::fs::Metadata) -> Option<SkipCode>;

    /// Convenience wrapper kept on the trait because the scan pipeline talks
    /// about "reparse or cloud" as one filter.
    fn is_reparse_or_cloud(&self, meta: &std::fs::Metadata) -> bool {
        self.metadata_skip_code(meta).is_some()
    }
}

/// The platform for the current host.
pub fn default_platform() -> Arc<dyn Platform> {
    #[cfg(windows)]
    {
        Arc::new(WindowsPlatform)
    }
    #[cfg(not(windows))]
    {
        Arc::new(UnixPlatform)
    }
}

/// Adds the Windows `\\?\` (or `\\?\UNC\`) prefix for long absolute paths.
/// On non-Windows hosts this is the identity.
pub fn to_long_path(path: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        let raw = path.as_os_str().to_string_lossy();
        if raw.starts_with("\\\\?\\") || raw.len() <= LONG_PATH_THRESHOLD {
            return path.to_path_buf();
        }
        if !path.is_absolute() {
            return path.to_path_buf();
        }
        if let Some(rest) = raw.strip_prefix("\\\\") {
            return PathBuf::from(format!("\\\\?\\UNC\\{rest}"));
        }
        PathBuf::from(format!("\\\\?\\{raw}"))
    }
    #[cfg(not(windows))]
    {
        path.to_path_buf()
    }
}

/// Converts both `/` and `\` in a rule string to the host separator.
///
/// Rule files always use backslashes (validated in `rules.rs`); on Unix the
/// same rule text must become `/tmp/...` so tests can exercise it.
pub fn native_separators(raw: &str) -> String {
    #[cfg(windows)]
    {
        raw.replace('/', "\\")
    }
    #[cfg(not(windows))]
    {
        raw.replace('\\', "/")
    }
}

/// Lexically normalizes a path: drops `.`, resolves `..` without touching the
/// filesystem (deleted or denied paths must still normalize), and removes
/// trailing separators except for a bare root.
pub fn normalize_path(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Prefix(prefix) => out.push(prefix.as_os_str()),
            Component::RootDir => out.push(Component::RootDir.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            Component::Normal(name) => out.push(name),
        }
    }
    if out.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        out
    }
}

/// Comparison key for a path.
///
/// Windows file systems are case-insensitive, so roots and shadowed subtrees
/// must be compared without case. On Unix the key keeps the original case.
/// Separators are normalized so a key built from a catalogue string and one
/// built from a directory entry compare equal.
pub fn path_key(path: &Path) -> String {
    let mut key = path.to_string_lossy().into_owned();
    if cfg!(windows) {
        key = key.replace('/', "\\").to_lowercase();
    }
    while key.len() > 1 && (key.ends_with('\\') || key.ends_with('/')) {
        key.pop();
    }
    key
}

/// Strict descendant test based on [`path_key`]. `child == base` is not a
/// descendant.
pub fn is_strictly_within(child: &Path, base: &Path) -> bool {
    let child_key = path_key(child);
    let base_key = path_key(base);
    if child_key.len() <= base_key.len() || !child_key.starts_with(&base_key) {
        return false;
    }
    let separator = if cfg!(windows) { '\\' } else { '/' };
    if base_key == "/" && !cfg!(windows) {
        return true;
    }
    child_key[base_key.len()..].starts_with(separator)
}

/// Maps an IO error to the stable skip code shown in reports.
///
/// Numeric codes are checked as well because `io::ErrorKind` is lossy for
/// several Windows errors (sharing violations, filename-too-long).
pub fn skip_code_for_io(error: &io::Error) -> SkipCode {
    if let Some(raw) = error.raw_os_error() {
        match raw {
            2 | 3 => return SkipCode::NotFound,
            5 => return SkipCode::Denied,
            32 | 33 => return SkipCode::Locked,
            206 => return SkipCode::PathTooLong,
            _ => {}
        }
    }
    match error.kind() {
        io::ErrorKind::PermissionDenied => SkipCode::Denied,
        io::ErrorKind::NotFound => SkipCode::NotFound,
        _ => SkipCode::IoError,
    }
}

/// A timestamp slightly older than `now - age_days`.
pub fn age_cutoff(age_days: u32) -> SystemTime {
    let seconds = u64::from(age_days).saturating_mul(86_400);
    SystemTime::now()
        .checked_sub(Duration::from_secs(seconds))
        .unwrap_or(SystemTime::UNIX_EPOCH)
}

/// A file is eligible exactly when its mtime is strictly before the cutoff.
pub fn is_older_than(modified: SystemTime, cutoff: SystemTime) -> bool {
    modified.duration_since(cutoff).is_err()
}

pub fn now_rfc3339() -> String {
    Local::now().to_rfc3339_opts(SecondsFormat::Millis, false)
}

pub fn system_time_rfc3339(time: SystemTime) -> String {
    let local: DateTime<Local> = time.into();
    local.to_rfc3339_opts(SecondsFormat::Secs, false)
}

/// Parses `steamapps/libraryfolders.vdf` and returns every library path.
///
/// Supports both the modern nested form (`"path" "D:\\SteamLibrary"`) and the
/// old flat form (`"1" "D:\\SteamLibrary"`). Malformed input yields whatever
/// could be recognized; the caller filters to existing directories.
pub fn parse_library_folders_vdf(contents: &str) -> Vec<PathBuf> {
    let tokens = tokenize_vdf(contents);
    let mut libraries = Vec::new();
    let mut index = 0usize;
    while index < tokens.len() {
        let token = &tokens[index];
        if token.eq_ignore_ascii_case("path") {
            if let Some(value) = tokens.get(index + 1) {
                libraries.push(PathBuf::from(native_separators(value)));
            }
            index += 2;
            continue;
        }
        // Old format: numeric key followed by a bare quoted path.
        if !token.is_empty() && token.chars().all(|ch| ch.is_ascii_digit()) {
            if let Some(value) = tokens.get(index + 1) {
                if looks_like_path(value) {
                    libraries.push(PathBuf::from(native_separators(value)));
                    index += 2;
                    continue;
                }
            }
        }
        index += 1;
    }
    libraries
}

fn looks_like_path(value: &str) -> bool {
    value.contains(":\\") || value.contains(":/") || value.starts_with('/')
}

/// Splits a VDF document into quoted/unquoted tokens, dropping braces.
fn tokenize_vdf(contents: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut chars = contents.chars();
    while let Some(ch) = chars.next() {
        if quoted {
            match ch {
                '\\' => {
                    // VDF escapes backslashes and quotes.
                    if let Some(next) = chars.next() {
                        current.push(next);
                    }
                }
                '"' => {
                    quoted = false;
                    if !current.is_empty() {
                        tokens.push(std::mem::take(&mut current));
                    }
                }
                _ => current.push(ch),
            }
        } else {
            match ch {
                '"' => {
                    quoted = true;
                    current.clear();
                }
                '{' | '}' => {
                    if !current.is_empty() {
                        tokens.push(std::mem::take(&mut current));
                    }
                }
                ch if ch.is_whitespace() => {
                    if !current.is_empty() {
                        tokens.push(std::mem::take(&mut current));
                    }
                }
                _ => current.push(ch),
            }
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

/// Fully injectable platform used by tests and by the CLI's synthetic runs.
///
/// File operations delegate to `std`; volume/resolver answers are plain data.
#[derive(Debug, Clone, Default)]
pub struct TestingPlatform {
    pub volumes: Vec<VolumeInfo>,
    pub elevated: bool,
    pub known_folders: Vec<PathBuf>,
    pub steam_libraries: Vec<PathBuf>,
    pub running_processes: Vec<String>,
    /// When set, `allocation_size` returns `Some(len)` so allocation-mode code
    /// paths can be exercised without a Windows volume.
    pub report_allocation: bool,
}

impl Platform for TestingPlatform {
    fn volumes(&self) -> Vec<VolumeInfo> {
        self.volumes.clone()
    }

    fn is_elevated(&self) -> bool {
        self.elevated
    }

    fn process_running(&self, names: &[String]) -> Option<String> {
        self.running_processes
            .iter()
            .find(|running| {
                names
                    .iter()
                    .any(|wanted| wanted.eq_ignore_ascii_case(running))
            })
            .cloned()
    }

    fn known_folders(&self) -> Vec<PathBuf> {
        self.known_folders.clone()
    }

    fn steam_libraries(&self) -> Vec<PathBuf> {
        self.steam_libraries.clone()
    }

    fn allocation_size(&self, _path: &Path, meta: &std::fs::Metadata) -> Option<u64> {
        if self.report_allocation {
            Some(meta.len())
        } else {
            None
        }
    }

    fn supports_allocation(&self) -> bool {
        self.report_allocation
    }

    fn delete_file(&self, path: &Path) -> io::Result<()> {
        std::fs::remove_file(path)
    }

    fn remove_dir(&self, path: &Path) -> io::Result<()> {
        std::fs::remove_dir(path)
    }

    fn metadata_skip_code(&self, meta: &std::fs::Metadata) -> Option<SkipCode> {
        if meta.file_type().is_symlink() {
            Some(SkipCode::ReparsePoint)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn normalize_removes_dot_and_parent_segments() {
        let normalized = normalize_path(Path::new("a/./b/../c/"));
        assert_eq!(normalized, Path::new("a").join("c"));
        let trailing = normalize_path(Path::new("/tmp/dir///"));
        assert_eq!(path_key(&trailing), path_key(Path::new("/tmp/dir")));
    }

    #[test]
    fn descendant_test_is_strict() {
        let base = Path::new("/tmp/root");
        assert!(is_strictly_within(Path::new("/tmp/root/sub"), base));
        assert!(!is_strictly_within(Path::new("/tmp/root"), base));
        assert!(!is_strictly_within(Path::new("/tmp/rootish"), base));
    }

    #[test]
    fn age_boundary_is_exclusive() {
        let cutoff = SystemTime::now();
        assert!(is_older_than(cutoff - Duration::from_secs(1), cutoff));
        assert!(!is_older_than(cutoff, cutoff));
        assert!(!is_older_than(cutoff + Duration::from_secs(1), cutoff));
    }

    #[test]
    fn testing_platform_matches_processes_case_insensitively() {
        let platform = TestingPlatform {
            running_processes: vec!["Chrome.exe".into()],
            ..TestingPlatform::default()
        };
        assert_eq!(
            platform.process_running(&["chrome.exe".into()]).as_deref(),
            Some("Chrome.exe")
        );
        assert!(platform.process_running(&["firefox.exe".into()]).is_none());
    }

    #[test]
    fn separator_normalization_follows_host() {
        #[cfg(windows)]
        assert_eq!(native_separators("/tmp\\x"), "\\tmp\\x");
        #[cfg(not(windows))]
        assert_eq!(native_separators("C:\\x"), "C:/x");
    }

    #[test]
    fn steam_vdf_modern_and_legacy_formats_are_parsed() {
        let modern = r#"
"libraryfolders"
{
    "0"
    {
        "path" "C:\\Program Files (x86)\\Steam"
        "label" ""
        "apps" { "228980" "123" }
    }
    "1"
    {
        "path" "D:\\SteamLibrary"
    }
}
"#;
        let parsed = parse_library_folders_vdf(modern);
        assert_eq!(parsed.len(), 2);
        let names: Vec<String> = parsed
            .iter()
            .map(|path| {
                path.file_name()
                    .map(|name| name.to_string_lossy().to_lowercase())
                    .unwrap_or_default()
            })
            .collect();
        assert!(names.iter().any(|name| name == "steam"));
        assert!(names.iter().any(|name| name == "steamlibrary"));

        // Legacy flat format, and a VDF with no libraries at all.
        let legacy =
            "\"LibraryFolders\"\n{\n\t\"TimeNextStatsReport\" \"1\"\n\t\"1\" \"E:\\\\Games\"\n}\n";
        let parsed = parse_library_folders_vdf(legacy);
        assert_eq!(parsed.len(), 1);
        assert_eq!(
            parsed[0]
                .file_name()
                .map(|name| name.to_string_lossy().to_lowercase())
                .unwrap_or_default(),
            "games"
        );
        assert!(parse_library_folders_vdf("not a vdf").is_empty());
    }
}
