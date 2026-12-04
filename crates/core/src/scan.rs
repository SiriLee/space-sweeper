//! Concurrent scanner: traversal, filtering, measurement, and the three-state
//! honesty contract.
//!
//! The walker never follows a reparse point, never enters a directory the
//! catalogue did not claim, and reports an unreadable root as `unscanned`
//! instead of a zero. Wildcard traversal is driven by the NFA in `glob`.
//!
//! The same walker is reused by `clean.rs` so the set of files considered for
//! deletion is exactly the set the report counted.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Instant, SystemTime};

use rayon::prelude::*;

use crate::error::AppResult;
use crate::glob::{self, KeepMatcher};
use crate::model::{
    Executor, Measure, PathState, ResolvedPath, RuleScan, RuleState, ScanPhase, ScanProgress,
    ScanReport, ScanTotals, ScanWarning, SkipCode,
};
use crate::platform::{
    age_cutoff, is_older_than, now_rfc3339, path_key, skip_code_for_io, Platform,
};
use crate::recycle;
use crate::resolve::{self, RootProbe, RootSpec, RuleResolution};
use crate::rules::{Rule, RuleSet};
use crate::util::{bump_skip, file_size, merge_skips, skip_count};

pub(crate) const SCHEMA_VERSION: u32 = 1;
pub(crate) const MAX_RESOLVED_ROOTS: usize = 8;

/// One file the walker judged reclaimable and (for clean) wants deleted.
#[derive(Debug, Clone)]
pub(crate) struct FileCandidate {
    pub path: PathBuf,
    /// Path relative to the scan root, `/`-separated (for `keep` matching).
    pub rel: String,
    pub bytes: u64,
}

#[derive(Debug, Default, Clone)]
pub(crate) struct WalkResult {
    pub exists: bool,
    pub readable: bool,
    pub bytes: u64,
    pub files: u64,
    /// In-scope subdirectories (never the root itself). Clean re-checks these
    /// for emptiness after deleting files.
    pub dirs: Vec<PathBuf>,
    /// Directories that were already empty when scanned (report metric).
    pub empty_dirs: u64,
    pub skip_counts: Vec<(SkipCode, u64)>,
    pub newest_write: Option<SystemTime>,
    pub candidates: Vec<FileCandidate>,
    pub cancelled: bool,
    pub allocation_fallbacks: u64,
}

struct WalkContext<'a> {
    platform: &'a dyn Platform,
    root: &'a RootSpec,
    cutoff: SystemTime,
    measure: Measure,
    keep: &'a KeepMatcher,
    cancel: &'a AtomicBool,
    collect: bool,
    prune: &'a HashSet<String>,
    prune_tails: &'a [Vec<glob::Segment>],
}

enum DirWalk {
    Read(u64),
    Denied,
    Gone,
    Cancelled,
}

/// Walks one resolved root and returns measurements/skips.
pub(crate) fn walk_root(
    platform: &dyn Platform,
    root: &RootSpec,
    cutoff: SystemTime,
    measure: Measure,
    keep: &KeepMatcher,
    cancel: &AtomicBool,
    collect: bool,
) -> WalkResult {
    let mut result = WalkResult {
        exists: root.probe != RootProbe::Missing,
        ..WalkResult::default()
    };
    if root.probe != RootProbe::Exists {
        if root.probe == RootProbe::Denied {
            bump_skip(&mut result.skip_counts, SkipCode::Denied, 1);
        }
        return result;
    }
    if root.deduped {
        // Counted by the higher-priority rule that owns the same path.
        result.readable = true;
        return result;
    }

    if root.is_file {
        let meta = match fs::symlink_metadata(&root.base) {
            Ok(meta) => meta,
            Err(error) => {
                let code = skip_code_for_io(&error);
                if code == SkipCode::NotFound {
                    result.exists = false;
                } else {
                    bump_skip(&mut result.skip_counts, code, 1);
                }
                return result;
            }
        };
        result.readable = true;
        if let Some(code) = platform.metadata_skip_code(&meta) {
            bump_skip(&mut result.skip_counts, code, 1);
            return result;
        }
        let relative = root
            .base
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        if let Ok(modified) = meta.modified() {
            update_newest(&mut result.newest_write, modified);
        }
        if keep.is_kept(&relative) {
            bump_skip(&mut result.skip_counts, SkipCode::Protected, 1);
            return result;
        }
        let Ok(modified) = meta.modified() else {
            bump_skip(&mut result.skip_counts, SkipCode::IoError, 1);
            return result;
        };
        if !is_older_than(modified, cutoff) {
            return result;
        }
        let (size, fallback) = file_size(platform, &root.base, &meta, measure);
        if fallback {
            result.allocation_fallbacks += 1;
        }
        result.bytes = size;
        result.files = 1;
        if collect {
            result.candidates.push(FileCandidate {
                path: root.base.clone(),
                rel: relative,
                bytes: size,
            });
        }
        return result;
    }

    // Directory root: never follow a reparse point at the root itself.
    match fs::symlink_metadata(&root.base) {
        Ok(meta) => {
            if let Some(code) = platform.metadata_skip_code(&meta) {
                bump_skip(&mut result.skip_counts, code, 1);
                return result;
            }
            if !meta.is_dir() {
                result.exists = false;
                return result;
            }
        }
        Err(error) => {
            let code = skip_code_for_io(&error);
            if code == SkipCode::NotFound {
                result.exists = false;
            } else {
                bump_skip(&mut result.skip_counts, code, 1);
            }
            return result;
        }
    }

    let prune: HashSet<String> = root.prune_keys.iter().cloned().collect();
    let context = WalkContext {
        platform,
        root,
        cutoff,
        measure,
        keep,
        cancel,
        collect,
        prune: &prune,
        prune_tails: &root.prune_tails,
    };
    let states = glob::initial_states(&root.remain);
    match walk_dir(&context, &root.base, "", &states, &mut result) {
        DirWalk::Read(_) => result.readable = true,
        DirWalk::Denied => bump_skip(&mut result.skip_counts, SkipCode::Denied, 1),
        DirWalk::Gone => result.exists = false,
        DirWalk::Cancelled => {
            result.cancelled = true;
            result.readable = true;
        }
    }
    result
}

fn walk_dir(
    context: &WalkContext<'_>,
    dir: &Path,
    relative: &str,
    states: &[usize],
    out: &mut WalkResult,
) -> DirWalk {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) => {
            return if skip_code_for_io(&error) == SkipCode::NotFound {
                DirWalk::Gone
            } else {
                DirWalk::Denied
            };
        }
    };

    let mut count = 0u64;
    for entry in entries {
        if context.cancel.load(Ordering::Relaxed) {
            out.cancelled = true;
            return DirWalk::Cancelled;
        }
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                bump_skip(&mut out.skip_counts, skip_code_for_io(&error), 1);
                continue;
            }
        };
        count += 1;
        let name_os = entry.file_name();
        let Some(name) = name_os.to_str() else {
            bump_skip(&mut out.skip_counts, SkipCode::Denied, 1);
            continue;
        };
        let path = entry.path();
        let meta = match fs::symlink_metadata(&path) {
            Ok(meta) => meta,
            Err(error) => {
                let code = skip_code_for_io(&error);
                if code != SkipCode::NotFound {
                    bump_skip(&mut out.skip_counts, code, 1);
                }
                continue;
            }
        };
        if let Some(code) = context.platform.metadata_skip_code(&meta) {
            bump_skip(&mut out.skip_counts, code, 1);
            continue;
        }
        let child_relative = if relative.is_empty() {
            name.to_string()
        } else {
            format!("{relative}/{name}")
        };

        if meta.is_dir() {
            if context.prune.contains(&path_key(&path)) {
                // Owned by another rule; its subtree is counted there.
                continue;
            }
            if prunes_dir_with_tail(context.prune_tails, relative, name) {
                // Same base as a sibling root, but this subtree is the part
                // that sibling owns (e.g. `%TEMP%\VSGit*\**`). Counting it
                // here would double the report.
                continue;
            }
            let next = glob::advance(states, &context.root.remain, name);
            if !glob::can_descend(&next, &context.root.remain) {
                continue;
            }
            out.dirs.push(path.clone());
            match walk_dir(context, &path, &child_relative, &next, out) {
                DirWalk::Read(children) => {
                    if children == 0 {
                        out.empty_dirs += 1;
                    }
                }
                DirWalk::Denied => {
                    // The parent is readable but this subtree is not. That is
                    // "partial" visibility, never a clean zero: record the
                    // denied directory so the rule reports `denied > 0`.
                    bump_skip(&mut out.skip_counts, SkipCode::Denied, 1);
                }
                DirWalk::Gone => {}
                DirWalk::Cancelled => return DirWalk::Cancelled,
            }
        } else if meta.is_file() {
            let next = glob::advance(states, &context.root.remain, name);
            if !glob::is_complete(&next, &context.root.remain) {
                continue;
            }
            if let Ok(modified) = meta.modified() {
                update_newest(&mut out.newest_write, modified);
            }
            if context.keep.is_kept(&child_relative) {
                bump_skip(&mut out.skip_counts, SkipCode::Protected, 1);
                continue;
            }
            let Ok(modified) = meta.modified() else {
                bump_skip(&mut out.skip_counts, SkipCode::IoError, 1);
                continue;
            };
            if !is_older_than(modified, context.cutoff) {
                continue;
            }
            let (size, fallback) = file_size(context.platform, &path, &meta, context.measure);
            if fallback {
                out.allocation_fallbacks += 1;
            }
            out.bytes += size;
            out.files += 1;
            if context.collect {
                out.candidates.push(FileCandidate {
                    path,
                    rel: child_relative,
                    bytes: size,
                });
            }
        }
    }
    DirWalk::Read(count)
}

/// True when a same-base sibling root starts at this directory. `tails` only
/// contains patterns whose final segment is `**`; the non-`**` prefix is the
/// path of the subtree the sibling rule owns.
fn prunes_dir_with_tail(tails: &[Vec<glob::Segment>], relative: &str, name: &str) -> bool {
    if tails.is_empty() {
        return false;
    }
    let mut parts: Vec<&str> = if relative.is_empty() {
        Vec::new()
    } else {
        relative.split('/').collect()
    };
    parts.push(name);

    tails.iter().any(|tail| {
        let Some(deep_index) = tail
            .iter()
            .position(|segment| *segment == glob::Segment::Deep)
        else {
            return false;
        };
        if deep_index + 1 != tail.len() || parts.len() != deep_index {
            return false;
        }
        tail[..deep_index]
            .iter()
            .zip(parts.iter())
            .all(|(segment, part)| segment.matches(part))
    })
}

fn update_newest(slot: &mut Option<SystemTime>, time: SystemTime) {
    if slot.is_none_or(|current| time > current) {
        *slot = Some(time);
    }
}

/// Scans every rule and assembles the report.
pub fn scan_all(
    rules: &RuleSet,
    platform: &dyn Platform,
    run_id: &str,
    progress: &(dyn Fn(ScanProgress) + Send + Sync),
    cancel: &AtomicBool,
) -> AppResult<ScanReport> {
    let started = Instant::now();
    let started_at = now_rfc3339();
    let rules_total = rules.len() as u32;
    let resolutions = resolve::resolve_all(rules, platform);

    progress(ScanProgress {
        run_id: run_id.to_string(),
        phase: ScanPhase::Resolving,
        rules_total,
        rules_done: 0,
        bytes_found: 0,
        files_found: 0,
        current_rule_id: None,
        elapsed_ms: 0,
    });

    let rules_done = AtomicU64::new(0);
    let bytes_found = AtomicU64::new(0);
    let files_found = AtomicU64::new(0);
    let progress_lock = Mutex::new(());

    let outcomes: Vec<RuleOutcome> = rules
        .rules
        .par_iter()
        .zip(resolutions.par_iter())
        .map(|(rule, resolution)| {
            let outcome = scan_rule(rule, resolution, platform, cancel);
            let done = rules_done.fetch_add(1, Ordering::Relaxed) + 1;
            bytes_found.fetch_add(outcome.scan.bytes, Ordering::Relaxed);
            files_found.fetch_add(outcome.scan.files, Ordering::Relaxed);
            if let Ok(_guard) = progress_lock.lock() {
                progress(ScanProgress {
                    run_id: run_id.to_string(),
                    phase: ScanPhase::Scanning,
                    rules_total,
                    rules_done: done.min(u64::from(rules_total)) as u32,
                    bytes_found: bytes_found.load(Ordering::Relaxed),
                    files_found: files_found.load(Ordering::Relaxed),
                    current_rule_id: Some(rule.id.clone()),
                    elapsed_ms: started.elapsed().as_millis() as u64,
                });
            }
            outcome
        })
        .collect();

    let warnings: Vec<ScanWarning> = outcomes
        .iter()
        .flat_map(|outcome| outcome.warnings.iter().cloned())
        .collect();
    let scans: Vec<RuleScan> = outcomes.into_iter().map(|outcome| outcome.scan).collect();
    let totals = totals_for(&scans, rules_total);
    let cancelled = cancel.load(Ordering::Relaxed)
        || scans
            .iter()
            .any(|scan| scan.error.as_deref() == Some("cancelled"));

    progress(ScanProgress {
        run_id: run_id.to_string(),
        phase: ScanPhase::Finalizing,
        rules_total,
        rules_done: rules_total,
        bytes_found: totals.bytes,
        files_found: totals.files,
        current_rule_id: None,
        elapsed_ms: started.elapsed().as_millis() as u64,
    });

    Ok(ScanReport {
        schema_version: SCHEMA_VERSION,
        run_id: run_id.to_string(),
        started_at,
        finished_at: now_rfc3339(),
        duration_ms: started.elapsed().as_millis() as u64,
        elevated: platform.is_elevated(),
        ruleset_version: rules.version(),
        totals,
        rules: scans,
        volumes: platform.volumes(),
        warnings,
        cancelled,
    })
}

struct RuleOutcome {
    scan: RuleScan,
    warnings: Vec<ScanWarning>,
}

#[derive(Default)]
struct Aggregate {
    exists: bool,
    readable: bool,
    bytes: u64,
    files: u64,
    dirs: u64,
    empty_dirs: u64,
    skip_counts: Vec<(SkipCode, u64)>,
    newest_write: Option<SystemTime>,
    cancelled: bool,
    allocation_fallbacks: u64,
}

impl Aggregate {
    fn merge_walk(&mut self, walk: &WalkResult) {
        self.exists |= walk.exists;
        self.readable |= walk.readable;
        self.bytes += walk.bytes;
        self.files += walk.files;
        self.dirs += walk.dirs.len() as u64;
        self.empty_dirs += walk.empty_dirs;
        merge_skips(&mut self.skip_counts, &walk.skip_counts);
        if let Some(newest) = walk.newest_write {
            update_newest(&mut self.newest_write, newest);
        }
        self.cancelled |= walk.cancelled;
        self.allocation_fallbacks += walk.allocation_fallbacks;
    }
}

fn scan_rule(
    rule: &Rule,
    resolution: &RuleResolution,
    platform: &dyn Platform,
    cancel: &AtomicBool,
) -> RuleOutcome {
    let started = Instant::now();
    let requires_admin = rule.requires_admin();

    if let Some(code) = &resolution.error {
        let warning = ScanWarning {
            code: "resolution_error".to_string(),
            rule_ids: vec![rule.id.clone()],
            detail: resolution.error_detail.clone().unwrap_or_default(),
        };
        return RuleOutcome {
            scan: RuleScan {
                rule_id: rule.id.clone(),
                pack: rule.pack,
                domain: rule.domain.clone(),
                scope: rule.scope,
                executor: rule.executor,
                age_days: rule.age_days,
                state: RuleState::Error,
                bytes: 0,
                files: 0,
                dirs: 0,
                empty_dirs: 0,
                denied: 0,
                reparse_skipped: 0,
                protected_skipped: 0,
                requires_admin,
                opt_in: rule.opt_in,
                owner_running: None,
                resolved: Vec::new(),
                newest_write: None,
                elapsed_ms: started.elapsed().as_millis() as u64,
                error: Some(code.clone()),
            },
            warnings: vec![warning],
        };
    }

    if cancel.load(Ordering::Relaxed) {
        return RuleOutcome {
            scan: cancelled_scan(rule, started),
            warnings: Vec::new(),
        };
    }

    let owner_running = if rule.owner_process.is_empty() {
        None
    } else {
        platform.process_running(&rule.owner_process)
    };

    let mut warnings = Vec::new();
    let cutoff = age_cutoff(rule.age_days);
    let keep = KeepMatcher::new(&rule.keep);
    let mut aggregate = Aggregate::default();
    let mut resolved: Vec<ResolvedPath> = Vec::new();

    if rule.executor == Executor::ApiRecycle {
        let units = recycle::scan_units(
            platform,
            &resolution.roots,
            cutoff,
            rule.measure,
            cancel,
            false,
        );
        let mut corrupt = 0u64;
        for unit in &units {
            aggregate.exists |= unit.exists;
            aggregate.readable |= unit.readable;
            aggregate.bytes += unit.bytes;
            aggregate.files += unit.files;
            aggregate.dirs += unit.dirs;
            merge_skips(&mut aggregate.skip_counts, &unit.skip_counts);
            if let Some(newest) = unit.newest_write {
                update_newest(&mut aggregate.newest_write, newest);
            }
            aggregate.cancelled |= unit.cancelled;
            corrupt += unit.corrupt;
            if resolved.len() < MAX_RESOLVED_ROOTS {
                let state = if !unit.exists {
                    PathState::Missing
                } else if !unit.readable {
                    PathState::Denied
                } else if skip_count(&unit.skip_counts, SkipCode::Denied) > 0 {
                    PathState::Partial
                } else {
                    PathState::Ok
                };
                resolved.push(ResolvedPath {
                    pattern: unit.pattern.clone(),
                    path: unit.path.to_string_lossy().into_owned(),
                    state,
                    bytes: unit.bytes,
                    files: unit.files,
                });
            }
        }
        if corrupt > 0 {
            warnings.push(ScanWarning {
                code: "recycle_corrupt_items".to_string(),
                rule_ids: vec![rule.id.clone()],
                detail: format!(
                    "{corrupt} recycle bin entries skipped (missing or damaged $I/$R pair)"
                ),
            });
        }
    } else {
        for root in &resolution.roots {
            let walk = walk_root(platform, root, cutoff, rule.measure, &keep, cancel, false);
            aggregate.merge_walk(&walk);
            if resolved.len() < MAX_RESOLVED_ROOTS {
                resolved.push(ResolvedPath {
                    pattern: root.pattern.clone(),
                    path: root.base.to_string_lossy().into_owned(),
                    state: root_state(root, &walk),
                    bytes: walk.bytes,
                    files: walk.files,
                });
            }
        }
    }

    if aggregate.allocation_fallbacks > 0 && platform.supports_allocation() {
        warnings.push(ScanWarning {
            code: "measure_logical_fallback".to_string(),
            rule_ids: vec![rule.id.clone()],
            detail: format!(
                "{} files reported logical size because allocation size was unavailable",
                aggregate.allocation_fallbacks
            ),
        });
    }

    let state = if !aggregate.exists {
        RuleState::Absent
    } else if !aggregate.readable {
        RuleState::Unscanned
    } else if aggregate.bytes > 0 || aggregate.files > 0 {
        RuleState::Hit
    } else {
        RuleState::Empty
    };
    let error = if aggregate.cancelled && !aggregate.readable {
        Some("cancelled".to_string())
    } else {
        None
    };

    RuleOutcome {
        scan: RuleScan {
            rule_id: rule.id.clone(),
            pack: rule.pack,
            domain: rule.domain.clone(),
            scope: rule.scope,
            executor: rule.executor,
            age_days: rule.age_days,
            state,
            bytes: aggregate.bytes,
            files: aggregate.files,
            dirs: aggregate.dirs,
            empty_dirs: aggregate.empty_dirs,
            denied: skip_count(&aggregate.skip_counts, SkipCode::Denied),
            reparse_skipped: skip_count(&aggregate.skip_counts, SkipCode::ReparsePoint)
                + skip_count(&aggregate.skip_counts, SkipCode::CloudPlaceholder),
            protected_skipped: skip_count(&aggregate.skip_counts, SkipCode::Protected),
            requires_admin,
            opt_in: rule.opt_in,
            owner_running,
            resolved,
            newest_write: aggregate
                .newest_write
                .map(crate::platform::system_time_rfc3339),
            elapsed_ms: started.elapsed().as_millis() as u64,
            error,
        },
        warnings,
    }
}

fn root_state(root: &RootSpec, walk: &WalkResult) -> PathState {
    if root.probe == RootProbe::Missing || !walk.exists {
        return PathState::Missing;
    }
    if root.deduped {
        return PathState::Ok;
    }
    if !walk.readable {
        return PathState::Denied;
    }
    if skip_count(&walk.skip_counts, SkipCode::Denied) > 0 {
        PathState::Partial
    } else {
        PathState::Ok
    }
}

fn cancelled_scan(rule: &Rule, started: Instant) -> RuleScan {
    RuleScan {
        rule_id: rule.id.clone(),
        pack: rule.pack,
        domain: rule.domain.clone(),
        scope: rule.scope,
        executor: rule.executor,
        age_days: rule.age_days,
        state: RuleState::Unscanned,
        bytes: 0,
        files: 0,
        dirs: 0,
        empty_dirs: 0,
        denied: 0,
        reparse_skipped: 0,
        protected_skipped: 0,
        requires_admin: rule.requires_admin(),
        opt_in: rule.opt_in,
        owner_running: None,
        resolved: Vec::new(),
        newest_write: None,
        elapsed_ms: started.elapsed().as_millis() as u64,
        error: Some("cancelled".to_string()),
    }
}

fn totals_for(scans: &[RuleScan], rule_count: u32) -> ScanTotals {
    let mut totals = ScanTotals {
        bytes: 0,
        files: 0,
        dirs: 0,
        empty_dirs: 0,
        denied: 0,
        reparse_skipped: 0,
        protected_skipped: 0,
        rule_count,
        hit_rules: 0,
        unscanned_rules: 0,
        absent_rules: 0,
    };
    for scan in scans {
        totals.bytes += scan.bytes;
        totals.files += scan.files;
        totals.dirs += scan.dirs;
        totals.empty_dirs += scan.empty_dirs;
        totals.denied += scan.denied;
        totals.reparse_skipped += scan.reparse_skipped;
        totals.protected_skipped += scan.protected_skipped;
        match scan.state {
            RuleState::Hit => totals.hit_rules += 1,
            RuleState::Unscanned => totals.unscanned_rules += 1,
            RuleState::Absent => totals.absent_rules += 1,
            RuleState::Empty | RuleState::Error => {}
        }
    }
    totals
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Executor, Pack, Scope};
    use crate::platform::TestingPlatform;
    use crate::rules::{Rule, RuleSet};
    use std::time::Duration;

    fn rule(id: &str, path: String, age_days: u32, keep: Vec<String>) -> Rule {
        Rule {
            id: id.to_string(),
            domain: "A".to_string(),
            pack: Pack::Core,
            scope: Scope::User,
            resolver: None,
            executor: Executor::File,
            age_days,
            paths: vec![path],
            keep,
            owner_process: Vec::new(),
            opt_in: false,
            measure: Measure::Allocation,
        }
    }

    fn ruleset(rules: Vec<Rule>) -> RuleSet {
        RuleSet { version: 2, rules }
    }

    fn pattern(root: &Path, tail: &str) -> String {
        format!("{}{}{tail}", root.display(), std::path::MAIN_SEPARATOR)
    }

    fn write_aged(path: &Path, bytes: usize, age_days: u64) {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        let file = std::fs::File::create(path).unwrap();
        file.set_len(bytes as u64).unwrap();
        file.set_modified(SystemTime::now() - Duration::from_secs(age_days * 86_400))
            .unwrap();
    }

    fn scan(set: &RuleSet, platform: &TestingPlatform) -> ScanReport {
        let cancel = AtomicBool::new(false);
        scan_all(set, platform, "test-run", &|_| {}, &cancel).unwrap()
    }

    #[test]
    fn absent_empty_and_hit_are_distinct() {
        let temp = tempfile::tempdir().unwrap();
        let absent = temp.path().join("absent");
        let empty = temp.path().join("empty");
        let hit = temp.path().join("hit");
        std::fs::create_dir_all(&empty).unwrap();
        std::fs::create_dir_all(&hit).unwrap();
        write_aged(&hit.join("old.bin"), 512, 10);

        let set = ruleset(vec![
            rule("SYS-ABSENT", pattern(&absent, "**"), 7, vec![]),
            rule("SYS-EMPTY", pattern(&empty, "**"), 7, vec![]),
            rule("SYS-HIT", pattern(&hit, "**"), 7, vec![]),
        ]);
        let report = scan(&set, &TestingPlatform::default());
        assert_eq!(report.rules[0].state, RuleState::Absent);
        assert_eq!(report.rules[0].bytes, 0);
        assert_eq!(report.rules[1].state, RuleState::Empty);
        assert_eq!(report.rules[1].bytes, 0);
        assert_eq!(report.rules[2].state, RuleState::Hit);
        assert_eq!(report.rules[2].bytes, 512);
        assert_eq!(report.rules[2].files, 1);
        assert_eq!(report.totals.rule_count, 3);
        assert_eq!(report.totals.hit_rules, 1);
        assert_eq!(report.totals.absent_rules, 1);
        // The testing platform does not claim allocation support, so no
        // fallback warning is emitted for it.
        assert!(report.warnings.is_empty());
    }

    #[test]
    fn same_base_narrow_root_is_not_double_counted() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("Temp");
        write_aged(&root.join("VSGitFoo").join("old.bin"), 100, 10);
        write_aged(&root.join("other.bin"), 50, 10);
        let separator = std::path::MAIN_SEPARATOR;
        let broad = pattern(&root, "**");
        let narrow = format!("{}{separator}VSGit*{separator}**", root.display());
        let set = ruleset(vec![
            rule("SYS-TEMP-USER", broad, 7, vec![]),
            rule("DEV-VS-LOG", narrow, 7, vec![]),
        ]);
        let report = scan(&set, &TestingPlatform::default());
        assert_eq!(report.rules[0].bytes, 50);
        assert_eq!(report.rules[0].files, 1);
        assert_eq!(report.rules[1].bytes, 100);
        assert_eq!(report.rules[1].files, 1);
        assert_eq!(
            report.totals.bytes, 150,
            "narrow root must not be counted twice"
        );
        assert_eq!(report.totals.files, 2);
    }

    #[test]
    fn age_boundary_and_keep_are_enforced() {
        let temp = tempfile::tempdir().unwrap();
        write_aged(&temp.path().join("old.bin"), 10, 10);
        write_aged(&temp.path().join("new.bin"), 20, 1);
        write_aged(&temp.path().join("kept.lock"), 30, 10);
        write_aged(&temp.path().join("sub").join("old2.bin"), 40, 10);

        let set = ruleset(vec![rule(
            "SYS-TEMP-USER",
            pattern(temp.path(), "**"),
            7,
            vec!["**/*.lock".to_string()],
        )]);
        let report = scan(&set, &TestingPlatform::default());
        let scan = &report.rules[0];
        assert_eq!(scan.bytes, 50);
        assert_eq!(scan.files, 2);
        assert_eq!(scan.protected_skipped, 1);
        assert_eq!(scan.dirs, 1);
        assert_eq!(scan.empty_dirs, 0);
    }

    #[test]
    fn empty_directories_are_counted_but_never_count_bytes() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(temp.path().join("empty").join("nested")).unwrap();
        std::fs::create_dir_all(temp.path().join("full")).unwrap();
        write_aged(&temp.path().join("full").join("old.bin"), 5, 10);
        let set = ruleset(vec![rule(
            "SYS-TEMP-USER",
            pattern(temp.path(), "**"),
            7,
            vec![],
        )]);
        let report = scan(&set, &TestingPlatform::default());
        assert_eq!(report.rules[0].dirs, 3);
        assert_eq!(report.rules[0].empty_dirs, 1);
        assert_eq!(report.rules[0].files, 1);
    }

    #[test]
    fn wildcard_patterns_only_match_declared_depths() {
        let temp = tempfile::tempdir().unwrap();
        write_aged(&temp.path().join("direct.etl"), 10, 10);
        write_aged(&temp.path().join("deep").join("nested.etl"), 20, 10);
        // Only the first level is declared.
        let set = ruleset(vec![rule(
            "WIN-LOG-WU",
            pattern(temp.path(), "*.etl"),
            3,
            vec![],
        )]);
        let report = scan(&set, &TestingPlatform::default());
        assert_eq!(report.rules[0].files, 1);
        assert_eq!(report.rules[0].bytes, 10);
        assert_eq!(
            report.rules[0].dirs, 0,
            "undeclared directories are not entered"
        );
    }

    #[test]
    fn owner_process_is_reported_but_does_not_block_scanning() {
        let temp = tempfile::tempdir().unwrap();
        write_aged(&temp.path().join("cache.bin"), 64, 10);
        let mut rule = rule("BR-CHROME-CACHE", pattern(temp.path(), "**"), 7, vec![]);
        rule.owner_process = vec!["chrome.exe".to_string()];
        let platform = TestingPlatform {
            running_processes: vec!["chrome.exe".to_string()],
            ..TestingPlatform::default()
        };
        let report = scan(&ruleset(vec![rule]), &platform);
        assert_eq!(report.rules[0].state, RuleState::Hit);
        assert_eq!(report.rules[0].owner_running.as_deref(), Some("chrome.exe"));
    }

    #[test]
    fn cancelled_scan_returns_partial_results() {
        let temp = tempfile::tempdir().unwrap();
        write_aged(&temp.path().join("old.bin"), 64, 10);
        let set = ruleset(vec![rule(
            "SYS-TEMP-USER",
            pattern(temp.path(), "**"),
            7,
            vec![],
        )]);
        let cancel = AtomicBool::new(true);
        let report = scan_all(&set, &TestingPlatform::default(), "run", &|_| {}, &cancel).unwrap();
        assert!(report.cancelled);
        assert_eq!(report.rules[0].state, RuleState::Unscanned);
        assert_eq!(report.rules[0].error.as_deref(), Some("cancelled"));
    }

    #[cfg(unix)]
    #[test]
    fn unreadable_root_is_unscanned_not_zero() {
        use std::os::unix::fs::PermissionsExt;
        let temp = tempfile::tempdir().unwrap();
        let denied = temp.path().join("denied");
        std::fs::create_dir_all(&denied).unwrap();
        write_aged(&denied.join("old.bin"), 100, 10);
        std::fs::set_permissions(&denied, std::fs::Permissions::from_mode(0o000)).unwrap();

        // Running as root bypasses permissions; that is an environment
        // limitation, not a scanner bug.
        if std::fs::read_dir(&denied).is_ok() {
            std::fs::set_permissions(&denied, std::fs::Permissions::from_mode(0o755)).unwrap();
            return;
        }

        let set = ruleset(vec![rule("SYS-DENIED", pattern(&denied, "**"), 7, vec![])]);
        let report = scan(&set, &TestingPlatform::default());
        std::fs::set_permissions(&denied, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(report.rules[0].state, RuleState::Unscanned);
        assert_eq!(report.rules[0].bytes, 0);
        assert_eq!(report.rules[0].denied, 1);
        assert_eq!(report.totals.unscanned_rules, 1);
    }

    #[cfg(unix)]
    #[test]
    fn symlink_is_skipped_and_never_followed() {
        let temp = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        write_aged(&outside.path().join("target.bin"), 128, 10);
        let root = temp.path().join("root");
        std::fs::create_dir_all(&root).unwrap();
        std::os::unix::fs::symlink(outside.path(), root.join("link")).unwrap();
        write_aged(&root.join("real.bin"), 8, 10);

        let set = ruleset(vec![rule("SYS-TEMP-USER", pattern(&root, "**"), 7, vec![])]);
        let report = scan(&set, &TestingPlatform::default());
        assert_eq!(report.rules[0].files, 1);
        assert_eq!(report.rules[0].bytes, 8);
        assert_eq!(report.rules[0].reparse_skipped, 1);
    }

    #[cfg(unix)]
    #[test]
    fn unreadable_subtree_makes_the_rule_partial_never_clean() {
        use std::os::unix::fs::PermissionsExt;

        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("root");
        write_aged(&root.join("open").join("old.bin"), 32, 10);
        let denied = root.join("denied");
        write_aged(&denied.join("hidden.bin"), 64, 10);
        std::fs::set_permissions(&denied, std::fs::Permissions::from_mode(0o000)).unwrap();

        // Running as root bypasses permissions; the scenario cannot be built.
        if std::fs::read_dir(&denied).is_ok() {
            std::fs::set_permissions(&denied, std::fs::Permissions::from_mode(0o755)).unwrap();
            return;
        }

        let set = ruleset(vec![rule("SYS-PARTIAL", pattern(&root, "**"), 7, vec![])]);
        let report = scan(&set, &TestingPlatform::default());
        std::fs::set_permissions(&denied, std::fs::Permissions::from_mode(0o755)).unwrap();

        let scan = &report.rules[0];
        assert_eq!(scan.state, RuleState::Hit);
        assert_eq!(scan.files, 1, "only the readable file is counted");
        assert_eq!(scan.bytes, 32);
        assert_eq!(scan.denied, 1, "the unreadable subtree must be reported");
        assert_eq!(scan.resolved[0].state, PathState::Partial);
        assert_eq!(
            report.totals.unscanned_rules, 0,
            "partial visibility is not the same as unscanned"
        );
    }
}
