//! Recycle Bin executor (`executor: api_recycle`).
//!
//! The catalogue points at `$Recycle.Bin\<SID>\`; each recycled item is a pair
//! of `$I` / `$R` files. The deletion timestamp lives in the `$I` header
//! (FILETIME at offset 16) — never use the file mtime, it changes when the bin
//! is touched. Only pairs older than the rule threshold are considered, and a
//! pair is deleted together.
//!
//! This never calls the shell "empty recycle bin" API: that would be an
//! unbounded full purge with no age threshold, which the product explicitly
//! forbids.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};

use crate::clean::{delete_directory_tree, delete_file_with_retry, DeleteCounters};
use crate::model::SkipSample;
use crate::model::{Measure, SkipCode};
use crate::platform::{is_older_than, is_strictly_within, skip_code_for_io, Platform};
use crate::resolve::{RootProbe, RootSpec};
use crate::util::{bump_skip, file_size, SkipTotals};

/// 100 ns ticks between 1601-01-01 (FILETIME epoch) and 1970-01-01 (Unix).
const FILETIME_UNIX_EPOCH: u64 = 116_444_736_000_000_000;
/// Version (8) + original size (8) + deletion FILETIME (8).
const HEADER_MIN_LEN: usize = 24;

#[derive(Debug, Clone)]
pub(crate) struct RecycleItem {
    pub i_path: PathBuf,
    pub r_path: PathBuf,
}

/// One scan unit: a single `$Recycle.Bin\<SID>` directory (or a marker for a
/// missing/denied/empty bin root).
#[derive(Debug, Clone)]
pub(crate) struct SidUnit {
    pub pattern: String,
    pub path: PathBuf,
    pub exists: bool,
    pub readable: bool,
    pub bytes: u64,
    pub files: u64,
    pub dirs: u64,
    pub corrupt: u64,
    pub skip_counts: Vec<(SkipCode, u64)>,
    pub newest_write: Option<SystemTime>,
    pub items: Vec<RecycleItem>,
    pub cancelled: bool,
}

impl SidUnit {
    fn marker(root: &RootSpec, exists: bool, readable: bool) -> Self {
        Self {
            pattern: root.pattern.clone(),
            path: root.base.clone(),
            exists,
            readable,
            bytes: 0,
            files: 0,
            dirs: 0,
            corrupt: 0,
            skip_counts: Vec::new(),
            newest_write: None,
            items: Vec::new(),
            cancelled: false,
        }
    }
}

#[derive(Debug, Default)]
struct SidScan {
    readable: bool,
    bytes: u64,
    files: u64,
    dirs: u64,
    corrupt: u64,
    skip_counts: Vec<(SkipCode, u64)>,
    newest_write: Option<SystemTime>,
    items: Vec<RecycleItem>,
    cancelled: bool,
}

/// Enumerates every SID directory under the resolved `$Recycle.Bin` roots.
///
/// `collect_items` is false for scanning (sizes are measured but the item list
/// is dropped) and true for cleaning.
pub(crate) fn scan_units(
    platform: &dyn Platform,
    roots: &[RootSpec],
    cutoff: SystemTime,
    measure: Measure,
    cancel: &AtomicBool,
    collect_items: bool,
) -> Vec<SidUnit> {
    let mut units = Vec::new();
    for root in roots {
        if root.deduped {
            continue;
        }
        match root.probe {
            RootProbe::Missing => units.push(SidUnit::marker(root, false, false)),
            RootProbe::Denied => {
                let mut unit = SidUnit::marker(root, true, false);
                bump_skip(&mut unit.skip_counts, SkipCode::Denied, 1);
                units.push(unit);
            }
            RootProbe::Exists => {
                if let Ok(meta) = fs::symlink_metadata(&root.base) {
                    if let Some(code) = platform.metadata_skip_code(&meta) {
                        let mut unit = SidUnit::marker(root, true, false);
                        bump_skip(&mut unit.skip_counts, code, 1);
                        units.push(unit);
                        continue;
                    }
                }
                let entries = match fs::read_dir(&root.base) {
                    Ok(entries) => entries,
                    Err(error) => {
                        let mut unit = SidUnit::marker(root, true, false);
                        bump_skip(&mut unit.skip_counts, skip_code_for_io(&error), 1);
                        units.push(unit);
                        continue;
                    }
                };
                let mut children: Vec<PathBuf> = Vec::new();
                for entry in entries {
                    if cancel.load(Ordering::Relaxed) {
                        let mut unit = SidUnit::marker(root, true, true);
                        unit.cancelled = true;
                        units.push(unit);
                        return units;
                    }
                    let Ok(entry) = entry else { continue };
                    let name = entry.file_name().to_string_lossy().into_owned();
                    if !is_sid_directory_name(&name) {
                        continue;
                    }
                    if !first_segment_matches(root, &name) {
                        continue;
                    }
                    let Ok(meta) = fs::symlink_metadata(entry.path()) else {
                        continue;
                    };
                    if platform.metadata_skip_code(&meta).is_some() || !meta.is_dir() {
                        continue;
                    }
                    children.push(entry.path());
                }
                if children.is_empty() {
                    // The bin exists and is readable but has no user SID folder.
                    units.push(SidUnit::marker(root, true, true));
                    continue;
                }
                children.sort();
                for child in children {
                    let mut unit = SidUnit::marker(root, true, true);
                    unit.path = child.clone();
                    let scan = scan_sid(platform, &child, cutoff, measure, cancel, collect_items);
                    unit.readable = scan.readable;
                    unit.bytes = scan.bytes;
                    unit.files = scan.files;
                    unit.dirs = scan.dirs;
                    unit.corrupt = scan.corrupt;
                    unit.newest_write = scan.newest_write;
                    unit.items = scan.items;
                    unit.cancelled = scan.cancelled;
                    unit.skip_counts = scan.skip_counts;
                    units.push(unit);
                }
            }
        }
    }
    units.sort_by_key(|unit| unit.path.clone());
    units
}

fn first_segment_matches(root: &RootSpec, name: &str) -> bool {
    match root.remain.first() {
        Some(segment) => segment.matches(name),
        None => true,
    }
}

/// Real SID directories are named `S-1-5-...`; everything else in the bin
/// folder (`desktop.ini`, stale files) is ignored.
fn is_sid_directory_name(name: &str) -> bool {
    strip_prefix_ci(name, "S-").is_some()
}

/// Case-insensitive `strip_prefix` that never splits a UTF-8 character.
fn strip_prefix_ci<'a>(name: &'a str, prefix: &str) -> Option<&'a str> {
    if name.len() < prefix.len() {
        return None;
    }
    if name.as_bytes()[..prefix.len()].eq_ignore_ascii_case(prefix.as_bytes()) {
        name.get(prefix.len()..)
    } else {
        None
    }
}

fn scan_sid(
    platform: &dyn Platform,
    sid_dir: &Path,
    cutoff: SystemTime,
    measure: Measure,
    cancel: &AtomicBool,
    collect_items: bool,
) -> SidScan {
    let mut scan = SidScan::default();
    let entries = match fs::read_dir(sid_dir) {
        Ok(entries) => {
            scan.readable = true;
            entries
        }
        Err(error) => {
            // The bin root was readable but this SID folder is not: report it
            // as denied so the rule can surface partial visibility instead of
            // claiming a clean zero.
            bump_skip(&mut scan.skip_counts, skip_code_for_io(&error), 1);
            return scan;
        }
    };

    let mut i_entries: Vec<PathBuf> = Vec::new();
    for entry in entries {
        if cancel.load(Ordering::Relaxed) {
            scan.cancelled = true;
            return scan;
        }
        let Ok(entry) = entry else { continue };
        let name = entry.file_name().to_string_lossy().into_owned();
        if strip_prefix_ci(&name, "$I").is_none() {
            continue;
        }
        let Ok(meta) = fs::symlink_metadata(entry.path()) else {
            continue;
        };
        if meta.is_file() {
            i_entries.push(entry.path());
        }
    }
    i_entries.sort();

    for i_path in i_entries {
        if cancel.load(Ordering::Relaxed) {
            scan.cancelled = true;
            break;
        }
        let deleted_at = match read_deletion_time(&i_path) {
            Ok(Some(time)) => time,
            Ok(None) => {
                scan.corrupt += 1;
                continue;
            }
            Err(error) => {
                bump_skip(&mut scan.skip_counts, skip_code_for_io(&error), 1);
                scan.corrupt += 1;
                continue;
            }
        };
        if !is_older_than(deleted_at, cutoff) {
            continue;
        }

        let r_path = sibling_r_path(&i_path);
        let r_meta = match fs::symlink_metadata(&r_path) {
            Ok(meta) => meta,
            Err(error) => {
                let code = skip_code_for_io(&error);
                if code == SkipCode::NotFound {
                    // Damaged pair: the $I header exists but the payload does
                    // not. Never delete a lone $I.
                    scan.corrupt += 1;
                } else {
                    bump_skip(&mut scan.skip_counts, code, 1);
                }
                continue;
            }
        };
        if let Some(code) = platform.metadata_skip_code(&r_meta) {
            bump_skip(&mut scan.skip_counts, code, 1);
            continue;
        }

        let mut tree = TreeMeasure::default();
        measure_tree(
            platform,
            &r_path,
            &r_meta,
            measure,
            cancel,
            &mut scan.skip_counts,
            &mut tree,
        );
        if tree.cancelled {
            scan.cancelled = true;
            break;
        }

        let mut item_bytes = tree.bytes;
        let mut item_files = tree.files;
        if let Ok(i_meta) = fs::symlink_metadata(&i_path) {
            let (i_size, _) = file_size(platform, &i_path, &i_meta, measure);
            item_bytes += i_size;
            item_files += 1;
        }
        scan.bytes += item_bytes;
        scan.files += item_files;
        scan.dirs += tree.dirs;
        if scan.newest_write.is_none_or(|current| deleted_at > current) {
            scan.newest_write = Some(deleted_at);
        }
        if collect_items {
            scan.items.push(RecycleItem { i_path, r_path });
        }
    }
    scan
}

#[derive(Debug, Default)]
struct TreeMeasure {
    bytes: u64,
    files: u64,
    dirs: u64,
    cancelled: bool,
}

fn measure_tree(
    platform: &dyn Platform,
    path: &Path,
    meta: &fs::Metadata,
    measure: Measure,
    cancel: &AtomicBool,
    skip_counts: &mut Vec<(SkipCode, u64)>,
    tree: &mut TreeMeasure,
) {
    if let Some(code) = platform.metadata_skip_code(meta) {
        bump_skip(skip_counts, code, 1);
        return;
    }
    if meta.is_file() {
        let (size, _) = file_size(platform, path, meta, measure);
        tree.bytes += size;
        tree.files += 1;
        return;
    }
    if !meta.is_dir() {
        return;
    }
    let entries = match fs::read_dir(path) {
        Ok(entries) => entries,
        Err(error) => {
            bump_skip(skip_counts, skip_code_for_io(&error), 1);
            return;
        }
    };
    for entry in entries {
        if cancel.load(Ordering::Relaxed) {
            tree.cancelled = true;
            return;
        }
        let Ok(entry) = entry else { continue };
        let child = entry.path();
        let Ok(child_meta) = fs::symlink_metadata(&child) else {
            continue;
        };
        if child_meta.is_dir() {
            tree.dirs += 1;
        }
        measure_tree(
            platform,
            &child,
            &child_meta,
            measure,
            cancel,
            skip_counts,
            tree,
        );
    }
}

/// A counter delta produced by deleting one recycled item.
#[derive(Debug, Default, Clone)]
pub(crate) struct ItemDelete {
    pub removed_files: u64,
    pub removed_dirs: u64,
    pub freed_bytes: u64,
    pub failed: u64,
    pub skips: SkipTotals,
    pub samples: Vec<SkipSample>,
    pub cancelled: bool,
}

/// Deletes one `$I`/`$R` pair. The payload (`$R`) goes first; the `$I` header is
/// removed last so a cancellation cannot leave an orphan payload that the
/// enumerator would never see again.
pub(crate) fn delete_item(
    platform: &dyn Platform,
    sid_dir: &Path,
    item: &RecycleItem,
    measure: Measure,
    cancel: &AtomicBool,
) -> ItemDelete {
    let mut counters = DeleteCounters::default();

    if !is_strictly_within(&item.r_path, sid_dir) {
        counters.record_skip(
            SkipCode::Protected,
            0,
            &item.r_path,
            Some("recycle payload outside the SID folder".to_string()),
        );
        return to_item_delete(&counters);
    }

    match fs::symlink_metadata(&item.r_path) {
        Ok(meta) => {
            if let Some(code) = platform.metadata_skip_code(&meta) {
                counters.record_skip(code, 0, &item.r_path, None);
            } else if meta.is_dir() {
                delete_directory_tree(platform, &item.r_path, measure, cancel, &mut counters);
            } else if meta.is_file() {
                let (size, _) = file_size(platform, &item.r_path, &meta, measure);
                match delete_file_with_retry(platform, &item.r_path) {
                    Ok(()) => counters.record_removed_file(size),
                    Err((code, detail)) => {
                        if code == SkipCode::NotFound {
                            counters.record_skip(code, 0, &item.r_path, Some(detail));
                        } else {
                            counters.record_failure(code, &item.r_path, detail);
                        }
                    }
                }
            }
        }
        Err(error) => {
            let code = skip_code_for_io(&error);
            counters.record_skip(code, 0, &item.r_path, Some(error.to_string()));
        }
    }

    // Only delete the header when the payload is really gone. Deleting `$I`
    // after a partial/failed payload removal would make the remaining payload
    // invisible to the enumerator forever (orphan `$R` without a header).
    let payload_removed = match fs::symlink_metadata(&item.r_path) {
        Ok(_) => false,
        Err(error) => error.kind() == std::io::ErrorKind::NotFound,
    };

    if !counters.cancelled && payload_removed {
        // Delete the `$I` header last: a half-deleted payload is re-enumerated
        // on the next run, an orphan `$R` without `$I` would never be seen.
        if is_strictly_within(&item.i_path, sid_dir) {
            let bytes = fs::symlink_metadata(&item.i_path)
                .ok()
                .map(|meta| file_size(platform, &item.i_path, &meta, measure).0)
                .unwrap_or(0);
            match delete_file_with_retry(platform, &item.i_path) {
                Ok(()) => counters.record_removed_file(bytes),
                Err((code, detail)) => {
                    if code == SkipCode::NotFound {
                        counters.record_skip(code, 0, &item.i_path, Some(detail));
                    } else {
                        counters.record_failure(code, &item.i_path, detail);
                    }
                }
            }
        } else {
            counters.record_skip(
                SkipCode::Protected,
                0,
                &item.i_path,
                Some("recycle header outside the SID folder".to_string()),
            );
        }
    } else if !counters.cancelled {
        counters.record_skip(
            SkipCode::Protected,
            0,
            &item.r_path,
            Some("payload still present; keeping $I for a retry".to_string()),
        );
    }

    to_item_delete(&counters)
}

fn to_item_delete(counters: &DeleteCounters) -> ItemDelete {
    ItemDelete {
        removed_files: counters.removed_files,
        removed_dirs: counters.removed_dirs,
        freed_bytes: counters.freed_bytes,
        failed: counters.failed,
        skips: counters.skips.clone(),
        samples: counters.samples.clone(),
        cancelled: counters.cancelled,
    }
}

fn sibling_r_path(i_path: &Path) -> PathBuf {
    let name = i_path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let replaced = match strip_prefix_ci(&name, "$I") {
        Some(rest) => format!("$R{rest}"),
        None => name,
    };
    match i_path.parent() {
        Some(parent) => parent.join(replaced),
        None => PathBuf::from(replaced),
    }
}

fn read_deletion_time(i_path: &Path) -> std::io::Result<Option<SystemTime>> {
    let mut file = fs::File::open(i_path)?;
    let mut header = [0u8; HEADER_MIN_LEN];
    match file.read_exact(&mut header) {
        Ok(()) => Ok(parse_deletion_time(&header)),
        Err(error) if error.kind() == std::io::ErrorKind::UnexpectedEof => Ok(None),
        Err(error) => Err(error),
    }
}

/// Parses the deletion FILETIME (offset 16) out of an `$I` header.
///
/// Returns `None` for truncated headers, unknown versions, or a zero/invalid
/// timestamp; such entries are reported as damaged and left untouched.
pub fn parse_deletion_time(header: &[u8]) -> Option<SystemTime> {
    if header.len() < HEADER_MIN_LEN {
        return None;
    }
    let version = u64::from_le_bytes(header[0..8].try_into().ok()?);
    if version != 1 && version != 2 {
        return None;
    }
    let filetime = u64::from_le_bytes(header[16..24].try_into().ok()?);
    filetime_to_system_time(filetime)
}

/// Converts a Windows FILETIME (100 ns since 1601) to `SystemTime`.
pub fn filetime_to_system_time(filetime: u64) -> Option<SystemTime> {
    if filetime <= FILETIME_UNIX_EPOCH {
        return None;
    }
    let ticks = filetime - FILETIME_UNIX_EPOCH;
    let seconds = ticks / 10_000_000;
    let remainder = ticks % 10_000_000;
    SystemTime::UNIX_EPOCH.checked_add(Duration::new(seconds, (remainder * 100) as u32))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Executor, Measure, Pack, Resolver, Scope};
    use crate::platform::TestingPlatform;
    use crate::resolve;
    use crate::rules::{Rule, RuleSet};

    fn header(version: u64, deletion: SystemTime) -> Vec<u8> {
        let unix = deletion
            .duration_since(SystemTime::UNIX_EPOCH)
            .expect("test time after the epoch");
        let filetime = (unix.as_nanos() / 100) as u64 + FILETIME_UNIX_EPOCH;
        let mut header = Vec::new();
        header.extend_from_slice(&version.to_le_bytes());
        header.extend_from_slice(&42u64.to_le_bytes());
        header.extend_from_slice(&filetime.to_le_bytes());
        header.extend_from_slice(&0u32.to_le_bytes());
        header
    }

    #[test]
    fn filetime_round_trips_through_unix_epoch() {
        let expected = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        let bytes = header(1, expected);
        let parsed = parse_deletion_time(&bytes).expect("valid header");
        let delta = parsed
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        assert_eq!(delta, 1_700_000_000);
    }

    #[test]
    fn damaged_headers_are_rejected() {
        assert!(parse_deletion_time(&[]).is_none());
        assert!(parse_deletion_time(&[0u8; 12]).is_none());
        // Unknown version.
        let bytes = header(7, SystemTime::UNIX_EPOCH + Duration::from_secs(100));
        assert!(parse_deletion_time(&bytes).is_none());
        // Zero FILETIME.
        let mut zero = header(1, SystemTime::UNIX_EPOCH + Duration::from_secs(100));
        zero[16..24].copy_from_slice(&0u64.to_le_bytes());
        assert!(parse_deletion_time(&zero).is_none());
    }

    fn write_i_file(path: &Path, deletion: SystemTime) {
        std::fs::write(path, header(1, deletion)).unwrap();
    }

    #[test]
    fn scan_units_counts_only_pairs_older_than_threshold() {
        let temp = tempfile::tempdir().unwrap();
        let bin = temp.path().join("$Recycle.Bin");
        let sid = bin.join("S-1-5-21-1000");
        std::fs::create_dir_all(&sid).unwrap();

        let now = SystemTime::now();
        let old = now - Duration::from_secs(40 * 86_400);
        let recent = now - Duration::from_secs(2 * 86_400);

        // Old pair: $I + $R directory with one file.
        write_i_file(&sid.join("$IAAAA"), old);
        std::fs::create_dir_all(sid.join("$RAAAA").join("tree")).unwrap();
        std::fs::write(
            sid.join("$RAAAA").join("tree").join("payload.bin"),
            vec![0u8; 128],
        )
        .unwrap();
        // Recent pair: ignored by the 30 day rule.
        write_i_file(&sid.join("$IBBBB"), recent);
        std::fs::write(sid.join("$RBBBB"), vec![0u8; 64]).unwrap();
        // Damaged pair: $I without $R.
        write_i_file(&sid.join("$ICCCC"), old);

        let platform = TestingPlatform::default();
        let root = RootSpec {
            base: bin.clone(),
            pattern: "$Recycle.Bin\\*".to_string(),
            remain: vec![crate::glob::Segment::Wild("*".to_string())],
            is_file: false,
            probe: RootProbe::Exists,
            deduped: false,
            prune_keys: Vec::new(),
            prune_tails: Vec::new(),
        };
        let cancel = AtomicBool::new(false);
        let cutoff = crate::platform::age_cutoff(30);
        let units = scan_units(&platform, &[root], cutoff, Measure::Logical, &cancel, true);
        assert_eq!(units.len(), 1, "exactly one SID unit");
        let unit = &units[0];
        assert!(unit.readable);
        assert_eq!(unit.corrupt, 1, "the lone $I is damaged");
        assert_eq!(unit.items.len(), 1, "only the old pair is eligible");
        // nested payload file + $I header
        assert_eq!(unit.files, 2);
        assert!(unit.bytes >= 128 + HEADER_MIN_LEN as u64);
    }

    fn recycle_rule() -> Rule {
        Rule {
            id: "WIN-POL-RECYCLE".to_string(),
            domain: "G".to_string(),
            pack: Pack::Core,
            scope: Scope::Machine,
            resolver: Some(Resolver::FixedVolumes),
            executor: Executor::ApiRecycle,
            age_days: 30,
            paths: vec!["$Recycle.Bin\\*".to_string()],
            keep: Vec::new(),
            owner_process: Vec::new(),
            opt_in: false,
            measure: Measure::Logical,
        }
    }

    #[test]
    fn delete_item_removes_payload_before_header() {
        let temp = tempfile::tempdir().unwrap();
        let bin = temp.path().join("$Recycle.Bin");
        let sid = bin.join("S-1-5-21-2000");
        std::fs::create_dir_all(sid.join("$RDDDD").join("nested")).unwrap();
        std::fs::write(
            sid.join("$RDDDD").join("nested").join("payload.bin"),
            vec![0u8; 256],
        )
        .unwrap();
        let old = SystemTime::now() - Duration::from_secs(40 * 86_400);
        write_i_file(&sid.join("$IDDDD"), old);

        let platform = TestingPlatform::default();
        let item = RecycleItem {
            i_path: sid.join("$IDDDD"),
            r_path: sid.join("$RDDDD"),
        };
        let cancel = AtomicBool::new(false);
        let result = delete_item(&platform, &sid, &item, Measure::Logical, &cancel);
        assert!(!result.cancelled);
        assert_eq!(result.removed_files, 2, "payload file + $I header");
        assert_eq!(result.removed_dirs, 2, "nested + $R folder");
        assert!(result.freed_bytes >= 256);
        assert!(!sid.join("$IDDDD").exists());
        assert!(!sid.join("$RDDDD").exists());
    }

    #[test]
    fn resolve_fixed_volumes_points_at_bin_root() {
        let temp = tempfile::tempdir().unwrap();
        let bin = temp.path().join("$Recycle.Bin");
        std::fs::create_dir_all(&bin).unwrap();
        let platform = TestingPlatform {
            volumes: vec![crate::model::VolumeInfo {
                id: "C:".into(),
                label: None,
                mount_point: temp.path().to_string_lossy().into_owned(),
                total_bytes: 0,
                free_bytes: 0,
                is_system: true,
                kind: "fixed".into(),
            }],
            ..TestingPlatform::default()
        };
        let set = RuleSet {
            version: 2,
            rules: vec![recycle_rule()],
        };
        let resolved = resolve::resolve_all(&set, &platform);
        assert_eq!(resolved[0].roots.len(), 1);
        assert_eq!(resolved[0].roots[0].base, bin);
    }
}
