//! Cleaning executor.
//!
//! Safety contract (architecture §5.1):
//! 1. Only rule ids are accepted; paths are re-resolved from the catalogue.
//! 2. Every delete re-checks: inside the root, not the root itself, not a
//!    reparse/cloud entry, still older than the threshold, `keep` not matched.
//! 3. Only files are deleted. Directories are removed one by one from the
//!    leaves up, only when empty, and never the root.
//! 4. Failures never abort the run; each one is classified into a skip code.
//! 5. Sharing violations are retried with 200/800/2000 ms backoff.
//! 6. Cancellation stops new deletes and keeps the real counts.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::error::{AppError, AppResult};
use crate::glob::KeepMatcher;
use crate::model::{
    CleanPhase, CleanProgress, CleanReport, CleanTotals, Executor, Measure, RuleClean, ScanReport,
    SkipCode, SkipSample,
};
use crate::platform::{
    age_cutoff, is_older_than, is_strictly_within, now_rfc3339, skip_code_for_io, Platform,
};
use crate::recycle;
use crate::resolve::{self, RootProbe, RootSpec, RuleResolution};
use crate::rules::{Rule, RuleSet};
use crate::scan::{walk_root, FileCandidate, SCHEMA_VERSION};
use crate::util::{file_size, SkipTotals};

/// Backoff for `ERROR_SHARING_VIOLATION` / `ERROR_LOCK_VIOLATION`.
const RETRY_DELAYS_MS: [u64; 3] = [200, 800, 2000];
const PROGRESS_FILE_STEP: u64 = 128;
const MAX_SAMPLES: usize = 20;

/// Accumulates one rule's deletion outcome.
#[derive(Debug, Default, Clone)]
pub(crate) struct DeleteCounters {
    pub removed_files: u64,
    pub removed_dirs: u64,
    pub freed_bytes: u64,
    pub failed: u64,
    pub skips: SkipTotals,
    pub samples: Vec<SkipSample>,
    pub cancelled: bool,
}

impl DeleteCounters {
    pub fn skipped(&self) -> u64 {
        self.skips.counts.iter().map(|(_, count)| *count).sum()
    }

    pub fn record_removed_file(&mut self, bytes: u64) {
        self.removed_files += 1;
        self.freed_bytes += bytes;
    }

    pub fn record_removed_dir(&mut self) {
        self.removed_dirs += 1;
    }

    pub fn record_skip(&mut self, code: SkipCode, bytes: u64, path: &Path, detail: Option<String>) {
        self.record_skip_n(code, 1, bytes, path, detail);
    }

    pub fn record_skip_n(
        &mut self,
        code: SkipCode,
        count: u64,
        bytes: u64,
        path: &Path,
        detail: Option<String>,
    ) {
        if count == 0 {
            return;
        }
        self.skips.add(code, count, bytes);
        self.push_sample(code, path, detail);
    }

    /// Skip an entire rule (needs_admin, owner_running, resolution failure).
    pub fn record_rule_skip(
        &mut self,
        code: SkipCode,
        count: u64,
        bytes: u64,
        path: &Path,
        detail: Option<String>,
    ) {
        self.skips.add(code, count.max(1), bytes);
        self.push_sample(code, path, detail);
    }

    pub fn record_failure(&mut self, code: SkipCode, path: &Path, detail: String) {
        self.failed += 1;
        self.skips.add(code, 1, 0);
        self.push_sample(code, path, Some(detail));
    }

    pub fn merge_walk_skips(&mut self, counts: &[(SkipCode, u64)]) {
        for (code, count) in counts {
            self.skips.add(*code, *count, 0);
        }
    }

    pub fn absorb_skips(&mut self, other: &SkipTotals) {
        for (code, count) in &other.counts {
            self.skips.add(*code, *count, 0);
        }
        for (code, bytes) in &other.bytes {
            self.skips.add(*code, 0, *bytes);
        }
    }

    pub fn absorb_samples(&mut self, samples: &[SkipSample]) {
        for sample in samples {
            self.push_sample(sample.code, Path::new(&sample.path), sample.detail.clone());
        }
    }

    fn push_sample(&mut self, code: SkipCode, path: &Path, detail: Option<String>) {
        if self.samples.len() >= MAX_SAMPLES {
            return;
        }
        self.samples.push(SkipSample {
            code,
            path: path.to_string_lossy().into_owned(),
            detail,
        });
    }
}

/// Deletes a file with the sharing-violation backoff. `NotFound` is returned as
/// an error so callers can count it as a skip (idempotent second run), not as a
/// successful reclaim.
pub(crate) fn delete_file_with_retry(
    platform: &dyn Platform,
    path: &Path,
) -> Result<(), (SkipCode, String)> {
    let mut attempt = 0usize;
    loop {
        match platform.delete_file(path) {
            Ok(()) => return Ok(()),
            Err(error) => {
                let code = skip_code_for_io(&error);
                if code == SkipCode::NotFound {
                    return Err((code, error.to_string()));
                }
                if code == SkipCode::Locked && attempt < RETRY_DELAYS_MS.len() {
                    std::thread::sleep(Duration::from_millis(RETRY_DELAYS_MS[attempt]));
                    attempt += 1;
                    continue;
                }
                return Err((code, error.to_string()));
            }
        }
    }
}

/// Deletes a single regular file after a fresh re-check, recording the result.
fn delete_measured_file(
    platform: &dyn Platform,
    path: &Path,
    measure: Measure,
    counters: &mut DeleteCounters,
) {
    let meta = match fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(error) => {
            let code = skip_code_for_io(&error);
            counters.record_skip(code, 0, path, Some(error.to_string()));
            return;
        }
    };
    if let Some(code) = platform.metadata_skip_code(&meta) {
        counters.record_skip(code, 0, path, None);
        return;
    }
    if !meta.is_file() {
        counters.record_skip(
            SkipCode::Protected,
            0,
            path,
            Some("no longer a regular file".to_string()),
        );
        return;
    }
    let (size, _) = file_size(platform, path, &meta, measure);
    match delete_file_with_retry(platform, path) {
        Ok(()) => counters.record_removed_file(size),
        Err((code, detail)) => {
            if code == SkipCode::NotFound {
                counters.record_skip(code, 0, path, Some(detail));
            } else {
                counters.record_failure(code, path, detail);
            }
        }
    }
}

fn remove_single_empty_dir(
    platform: &dyn Platform,
    dir: &Path,
    cancel: &AtomicBool,
    counters: &mut DeleteCounters,
) -> bool {
    if cancel.load(Ordering::Relaxed) {
        counters.cancelled = true;
        return false;
    }
    let meta = match fs::symlink_metadata(dir) {
        Ok(meta) => meta,
        Err(error) => {
            let code = skip_code_for_io(&error);
            if code != SkipCode::NotFound {
                counters.record_skip(code, 0, dir, Some(error.to_string()));
            }
            return false;
        }
    };
    if let Some(code) = platform.metadata_skip_code(&meta) {
        counters.record_skip(code, 0, dir, None);
        return false;
    }
    if !meta.is_dir() {
        return false;
    }
    match fs::read_dir(dir) {
        Ok(mut entries) => {
            if entries.next().is_some() {
                return false;
            }
        }
        Err(error) => {
            counters.record_skip(skip_code_for_io(&error), 0, dir, Some(error.to_string()));
            return false;
        }
    }
    match platform.remove_dir(dir) {
        Ok(()) => {
            counters.record_removed_dir();
            true
        }
        Err(error) => {
            let code = skip_code_for_io(&error);
            if code != SkipCode::NotFound {
                counters.record_failure(code, dir, error.to_string());
            }
            false
        }
    }
}

/// Removes the given directories (deepest first) when they are empty. The scan
/// root is never in this list.
pub(crate) fn remove_dirs_if_empty(
    platform: &dyn Platform,
    mut dirs: Vec<PathBuf>,
    cancel: &AtomicBool,
    counters: &mut DeleteCounters,
) {
    dirs.sort_by_key(|dir| std::cmp::Reverse(dir.components().count()));
    dirs.dedup();
    for dir in dirs {
        if counters.cancelled {
            break;
        }
        remove_single_empty_dir(platform, &dir, cancel, counters);
    }
}

fn collect_tree(
    platform: &dyn Platform,
    dir: &Path,
    cancel: &AtomicBool,
    counters: &mut DeleteCounters,
    files: &mut Vec<PathBuf>,
    dirs: &mut Vec<PathBuf>,
) {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) => {
            let code = skip_code_for_io(&error);
            counters.record_skip(code, 0, dir, Some(error.to_string()));
            return;
        }
    };
    for entry in entries {
        if cancel.load(Ordering::Relaxed) {
            counters.cancelled = true;
            return;
        }
        let Ok(entry) = entry else { continue };
        let path = entry.path();
        let meta = match fs::symlink_metadata(&path) {
            Ok(meta) => meta,
            Err(error) => {
                let code = skip_code_for_io(&error);
                if code != SkipCode::NotFound {
                    counters.record_skip(code, 0, &path, Some(error.to_string()));
                }
                continue;
            }
        };
        if let Some(code) = platform.metadata_skip_code(&meta) {
            counters.record_skip(code, 0, &path, None);
            continue;
        }
        if meta.is_dir() {
            dirs.push(path.clone());
            collect_tree(platform, &path, cancel, counters, files, dirs);
            if counters.cancelled {
                return;
            }
        } else if meta.is_file() {
            files.push(path);
        }
    }
}

/// Deletes every file under `dir`, then removes its now-empty subdirectories
/// and finally `dir` itself when empty. Used for the `$R` payload of a recycled
/// item; the caller guarantees `dir` is inside the rule's resolved root.
pub(crate) fn delete_directory_tree(
    platform: &dyn Platform,
    dir: &Path,
    measure: Measure,
    cancel: &AtomicBool,
    counters: &mut DeleteCounters,
) {
    let mut files = Vec::new();
    let mut dirs = Vec::new();
    collect_tree(platform, dir, cancel, counters, &mut files, &mut dirs);
    if counters.cancelled {
        return;
    }
    for file in files {
        if counters.cancelled {
            return;
        }
        if cancel.load(Ordering::Relaxed) {
            counters.cancelled = true;
            return;
        }
        delete_measured_file(platform, &file, measure, counters);
    }
    if counters.cancelled {
        return;
    }
    remove_dirs_if_empty(platform, dirs, cancel, counters);
    if !counters.cancelled {
        remove_single_empty_dir(platform, dir, cancel, counters);
    }
}

/// Re-checks a scan candidate against the safety invariants and deletes it.
fn delete_candidate(
    platform: &dyn Platform,
    candidate: &FileCandidate,
    root: &RootSpec,
    keep: &KeepMatcher,
    cutoff: std::time::SystemTime,
    measure: Measure,
    counters: &mut DeleteCounters,
) {
    let inside = if root.is_file {
        candidate.path == root.base
    } else {
        is_strictly_within(&candidate.path, &root.base)
    };
    if !inside {
        counters.record_skip(
            SkipCode::Protected,
            candidate.bytes,
            &candidate.path,
            Some("path is outside the resolved root".to_string()),
        );
        return;
    }

    let meta = match fs::symlink_metadata(&candidate.path) {
        Ok(meta) => meta,
        Err(error) => {
            let code = skip_code_for_io(&error);
            counters.record_skip(code, 0, &candidate.path, Some(error.to_string()));
            return;
        }
    };
    if let Some(code) = platform.metadata_skip_code(&meta) {
        counters.record_skip(code, candidate.bytes, &candidate.path, None);
        return;
    }
    if !meta.is_file() {
        counters.record_skip(
            SkipCode::Protected,
            candidate.bytes,
            &candidate.path,
            Some("no longer a regular file".to_string()),
        );
        return;
    }
    if keep.is_kept(&candidate.rel) {
        counters.record_skip(SkipCode::Protected, candidate.bytes, &candidate.path, None);
        return;
    }
    let Ok(modified) = meta.modified() else {
        counters.record_skip(
            SkipCode::Protected,
            candidate.bytes,
            &candidate.path,
            Some("modification time unavailable".to_string()),
        );
        return;
    };
    if !is_older_than(modified, cutoff) {
        counters.record_skip(
            SkipCode::Protected,
            candidate.bytes,
            &candidate.path,
            Some("no longer older than the rule threshold".to_string()),
        );
        return;
    }

    let (size, _) = file_size(platform, &candidate.path, &meta, measure);
    match delete_file_with_retry(platform, &candidate.path) {
        Ok(()) => counters.record_removed_file(size),
        Err((code, detail)) => {
            if code == SkipCode::NotFound {
                counters.record_skip(code, 0, &candidate.path, Some(detail));
            } else {
                counters.record_failure(code, &candidate.path, detail);
            }
        }
    }
}

struct CleanProgressFn<'a>(&'a (dyn Fn(CleanProgress) + Send + Sync));

impl CleanProgressFn<'_> {
    // A progress line has many independent counters; grouping them in a struct
    // would only move the plumbing. Keep the flat signature for readability.
    #[allow(clippy::too_many_arguments)]
    fn emit(
        &self,
        run_id: &str,
        phase: CleanPhase,
        rules_total: u32,
        rules_done: u32,
        removed_files: u64,
        freed_bytes: u64,
        current_rule_id: Option<&str>,
        elapsed_ms: u64,
    ) {
        (self.0)(CleanProgress {
            run_id: run_id.to_string(),
            phase,
            rules_total,
            rules_done,
            removed_files,
            freed_bytes,
            current_rule_id: current_rule_id.map(str::to_string),
            elapsed_ms,
        });
    }
}

/// Cleans the selected rules. `report` is only used to validate the selection
/// and to fill `selected_bytes` / `selected_files`.
pub fn clean_rules(
    rules: &RuleSet,
    platform: &dyn Platform,
    report: &ScanReport,
    rule_ids: &[String],
    run_id: &str,
    progress: &(dyn Fn(CleanProgress) + Send + Sync),
    cancel: &AtomicBool,
) -> AppResult<CleanReport> {
    let mut wanted: Vec<String> = Vec::new();
    for id in rule_ids {
        let id = id.trim();
        if id.is_empty() {
            continue;
        }
        if !wanted.iter().any(|existing| existing == id) {
            wanted.push(id.to_string());
        }
    }
    if wanted.is_empty() {
        return Err(AppError::new(
            "empty_selection",
            "no rule ids selected for cleaning",
        ));
    }
    for id in &wanted {
        if rules.get(id).is_none() {
            return Err(
                AppError::new("unknown_rule", format!("unknown rule id `{id}`"))
                    .with_detail("cleaning is addressed by rule id only"),
            );
        }
    }

    let selected: Vec<usize> = rules
        .rules
        .iter()
        .enumerate()
        .filter(|(_, rule)| wanted.iter().any(|id| id == &rule.id))
        .map(|(index, _)| index)
        .collect();

    let elevated = platform.is_elevated();
    let resolutions = resolve::resolve_all(rules, platform);
    let started = Instant::now();
    let started_at = now_rfc3339();
    let progress_fn = CleanProgressFn(progress);
    let rules_total = selected.len() as u32;

    let (selected_bytes, selected_files) = selected
        .iter()
        .map(|&index| {
            let id = &rules.rules[index].id;
            report
                .rules
                .iter()
                .find(|scan| &scan.rule_id == id)
                .map(|scan| (scan.bytes, scan.files))
                .unwrap_or((0, 0))
        })
        .fold((0u64, 0u64), |accumulator, item| {
            (accumulator.0 + item.0, accumulator.1 + item.1)
        });

    progress_fn.emit(run_id, CleanPhase::Preparing, rules_total, 0, 0, 0, None, 0);

    let mut total_removed_files = 0u64;
    let mut total_removed_dirs = 0u64;
    let mut total_freed = 0u64;
    let mut total_failed = 0u64;
    let mut skip_totals = SkipTotals::default();
    let mut samples: Vec<SkipSample> = Vec::new();
    let mut per_rule: Vec<Option<RuleClean>> = (0..selected.len()).map(|_| None).collect();
    let mut rules_done = 0u32;
    let mut cancelled = false;

    for (position, &index) in selected.iter().enumerate() {
        if cancelled || cancel.load(Ordering::Relaxed) {
            cancelled = true;
            break;
        }
        let rule = &rules.rules[index];
        let resolution = &resolutions[index];
        let (report_bytes, report_files) = report
            .rules
            .iter()
            .find(|scan| scan.rule_id == rule.id)
            .map(|scan| (scan.bytes, scan.files))
            .unwrap_or((0, 0));

        progress_fn.emit(
            run_id,
            CleanPhase::Cleaning,
            rules_total,
            rules_done,
            total_removed_files,
            total_freed,
            Some(&rule.id),
            started.elapsed().as_millis() as u64,
        );

        let mut counters = DeleteCounters::default();
        let skip_reason: Option<(SkipCode, String)> = if let Some(code) = &resolution.error {
            Some((SkipCode::IoError, format!("path resolution failed: {code}")))
        } else if rule.requires_admin() && !elevated {
            Some((
                SkipCode::NeedsAdmin,
                "rule requires administrator privileges".to_string(),
            ))
        } else if !rule.owner_process.is_empty() {
            platform.process_running(&rule.owner_process).map(|owner| {
                (
                    SkipCode::OwnerRunning,
                    format!("owning process is running: {owner}"),
                )
            })
        } else {
            None
        };

        if let Some((code, detail)) = skip_reason {
            let path = resolution
                .roots
                .first()
                .map(|root| root.base.clone())
                .or_else(|| rule.paths.first().map(PathBuf::from))
                .unwrap_or_else(|| PathBuf::from(rule.id.clone()));
            counters.record_rule_skip(code, report_files.max(1), report_bytes, &path, Some(detail));
        } else {
            let base_removed = total_removed_files;
            let base_freed = total_freed;
            let rule_id = rule.id.clone();
            let mut last_emit = base_removed;
            let mut reporter = |rule_removed: u64, rule_freed: u64| {
                let global_removed = base_removed + rule_removed;
                let global_freed = base_freed + rule_freed;
                if global_removed.saturating_sub(last_emit) >= PROGRESS_FILE_STEP {
                    progress_fn.emit(
                        run_id,
                        CleanPhase::Cleaning,
                        rules_total,
                        rules_done,
                        global_removed,
                        global_freed,
                        Some(&rule_id),
                        started.elapsed().as_millis() as u64,
                    );
                    last_emit = global_removed;
                }
            };
            if rule.executor == Executor::ApiRecycle {
                clean_recycle_rule(
                    platform,
                    rule,
                    resolution,
                    rule.measure,
                    cancel,
                    &mut counters,
                    &mut reporter,
                );
            } else {
                clean_generic_rule(
                    platform,
                    rule,
                    resolution,
                    cancel,
                    &mut counters,
                    &mut reporter,
                );
            }
        }

        rules_done += 1;
        total_removed_files += counters.removed_files;
        total_removed_dirs += counters.removed_dirs;
        total_freed += counters.freed_bytes;
        total_failed += counters.failed;
        for (code, count) in &counters.skips.counts {
            skip_totals.add(*code, *count, 0);
        }
        for (code, bytes) in &counters.skips.bytes {
            skip_totals.add(*code, 0, *bytes);
        }
        for sample in counters.samples.iter() {
            if samples.len() < MAX_SAMPLES {
                samples.push(sample.clone());
            }
        }

        let mut skip_codes: Vec<SkipCode> = counters
            .skips
            .counts
            .iter()
            .map(|(code, _)| *code)
            .collect();
        skip_codes.sort_by_key(|code| code.as_str());
        skip_codes.dedup();
        per_rule[position] = Some(RuleClean {
            rule_id: rule.id.clone(),
            removed_files: counters.removed_files,
            removed_dirs: counters.removed_dirs,
            freed_bytes: counters.freed_bytes,
            failed: counters.failed,
            skipped: counters.skipped(),
            skip_codes,
        });

        cancelled = counters.cancelled || cancel.load(Ordering::Relaxed);

        progress_fn.emit(
            run_id,
            CleanPhase::Cleaning,
            rules_total,
            rules_done,
            total_removed_files,
            total_freed,
            None,
            started.elapsed().as_millis() as u64,
        );
    }

    let rules_out: Vec<RuleClean> = per_rule
        .into_iter()
        .enumerate()
        .map(|(position, entry)| {
            entry.unwrap_or_else(|| RuleClean {
                rule_id: rules.rules[selected[position]].id.clone(),
                removed_files: 0,
                removed_dirs: 0,
                freed_bytes: 0,
                failed: 0,
                skipped: 0,
                skip_codes: if cancelled {
                    vec![SkipCode::Cancelled]
                } else {
                    Vec::new()
                },
            })
        })
        .collect();

    progress_fn.emit(
        run_id,
        CleanPhase::Finalizing,
        rules_total,
        rules_done,
        total_removed_files,
        total_freed,
        None,
        started.elapsed().as_millis() as u64,
    );

    let totals = CleanTotals {
        selected_bytes,
        selected_files,
        removed_files: total_removed_files,
        removed_dirs: total_removed_dirs,
        freed_bytes: total_freed,
        failed: total_failed,
        skipped: skip_totals.counts.iter().map(|(_, count)| *count).sum(),
    };

    Ok(CleanReport {
        schema_version: SCHEMA_VERSION,
        run_id: run_id.to_string(),
        started_at,
        finished_at: now_rfc3339(),
        duration_ms: started.elapsed().as_millis() as u64,
        elevated,
        cancelled,
        totals,
        rules: rules_out,
        skips: skip_totals.to_wire(),
        samples,
    })
}

fn clean_generic_rule(
    platform: &dyn Platform,
    rule: &Rule,
    resolution: &RuleResolution,
    cancel: &AtomicBool,
    counters: &mut DeleteCounters,
    reporter: &mut dyn FnMut(u64, u64),
) {
    if resolution.roots.is_empty() {
        let path = rule
            .paths
            .first()
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(rule.id.clone()));
        counters.record_skip(
            SkipCode::RootMissing,
            0,
            &path,
            Some("no resolved root for this rule".to_string()),
        );
        return;
    }

    let cutoff = age_cutoff(rule.age_days);
    let keep = KeepMatcher::new(&rule.keep);
    let mut dirs: Vec<PathBuf> = Vec::new();

    'roots: for root in &resolution.roots {
        if cancel.load(Ordering::Relaxed) {
            counters.cancelled = true;
            break;
        }
        if root.deduped {
            continue;
        }
        match root.probe {
            RootProbe::Exists => {}
            RootProbe::Denied => {
                counters.record_skip(
                    SkipCode::Denied,
                    0,
                    &root.base,
                    Some("root is not readable".to_string()),
                );
                continue;
            }
            RootProbe::Missing => continue,
        }
        let walk = walk_root(platform, root, cutoff, rule.measure, &keep, cancel, true);
        counters.merge_walk_skips(&walk.skip_counts);
        if walk.cancelled {
            counters.cancelled = true;
            break;
        }
        for candidate in &walk.candidates {
            if cancel.load(Ordering::Relaxed) {
                counters.cancelled = true;
                break 'roots;
            }
            delete_candidate(
                platform,
                candidate,
                root,
                &keep,
                cutoff,
                rule.measure,
                counters,
            );
            reporter(counters.removed_files, counters.freed_bytes);
        }
        dirs.extend(walk.dirs);
    }

    if !counters.cancelled {
        remove_dirs_if_empty(platform, dirs, cancel, counters);
    }
}

fn clean_recycle_rule(
    platform: &dyn Platform,
    rule: &Rule,
    resolution: &RuleResolution,
    measure: Measure,
    cancel: &AtomicBool,
    counters: &mut DeleteCounters,
    reporter: &mut dyn FnMut(u64, u64),
) {
    let cutoff = age_cutoff(rule.age_days);
    let units = recycle::scan_units(platform, &resolution.roots, cutoff, measure, cancel, true);
    'units: for unit in &units {
        if cancel.load(Ordering::Relaxed) {
            counters.cancelled = true;
            break;
        }
        counters.merge_walk_skips(&unit.skip_counts);
        if unit.corrupt > 0 {
            counters.record_skip_n(
                SkipCode::IoError,
                unit.corrupt,
                0,
                &unit.path,
                Some("damaged recycle bin entry (missing or corrupt $I/$R pair)".to_string()),
            );
        }
        for item in &unit.items {
            if cancel.load(Ordering::Relaxed) {
                counters.cancelled = true;
                break 'units;
            }
            let result = recycle::delete_item(platform, &unit.path, item, measure, cancel);
            counters.removed_files += result.removed_files;
            counters.removed_dirs += result.removed_dirs;
            counters.freed_bytes += result.freed_bytes;
            counters.failed += result.failed;
            counters.absorb_skips(&result.skips);
            counters.absorb_samples(&result.samples);
            reporter(counters.removed_files, counters.freed_bytes);
            if result.cancelled {
                counters.cancelled = true;
                break 'units;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Pack, Scope};
    use crate::platform::TestingPlatform;
    use crate::rules::{Rule, RuleSet};
    use crate::scan::scan_all;
    use std::sync::atomic::AtomicBool;
    use std::time::{Duration, SystemTime};

    fn rule(id: &str, path: String, age_days: u32, keep: Vec<String>, scope: Scope) -> Rule {
        Rule {
            id: id.to_string(),
            domain: "A".to_string(),
            pack: Pack::Core,
            scope,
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
        scan_all(set, platform, "scan-run", &|_| {}, &cancel).unwrap()
    }

    fn clean(
        set: &RuleSet,
        platform: &TestingPlatform,
        report: &ScanReport,
        ids: &[&str],
    ) -> CleanReport {
        let cancel = AtomicBool::new(false);
        let ids: Vec<String> = ids.iter().map(|id| id.to_string()).collect();
        clean_rules(set, platform, report, &ids, "clean-run", &|_| {}, &cancel).unwrap()
    }

    #[test]
    fn clean_is_scoped_idempotent_and_never_deletes_the_root() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("root");
        write_aged(&root.join("old.bin"), 10, 10);
        write_aged(&root.join("new.bin"), 20, 1);
        write_aged(&root.join("kept.lock"), 30, 10);
        write_aged(&root.join("sub").join("old2.bin"), 40, 10);
        std::fs::create_dir_all(root.join("empty")).unwrap();

        let set = RuleSet {
            version: 2,
            rules: vec![rule(
                "SYS-TEMP-USER",
                pattern(&root, "**"),
                7,
                vec!["**/*.lock".to_string()],
                Scope::User,
            )],
        };
        let platform = TestingPlatform::default();
        let report = scan(&set, &platform);
        assert_eq!(report.rules[0].files, 2);
        assert_eq!(report.rules[0].bytes, 50);

        let cleaned = clean(&set, &platform, &report, &["SYS-TEMP-USER"]);
        assert!(!cleaned.cancelled);
        assert_eq!(cleaned.totals.selected_files, 2);
        assert_eq!(cleaned.totals.selected_bytes, 50);
        assert_eq!(cleaned.totals.removed_files, 2);
        assert_eq!(cleaned.totals.freed_bytes, 50);
        assert_eq!(cleaned.totals.failed, 0);
        // `sub` becomes empty after old2.bin is deleted; `empty` was empty.
        assert_eq!(cleaned.totals.removed_dirs, 2);

        assert!(!root.join("old.bin").exists());
        assert!(!root.join("sub").exists());
        assert!(!root.join("empty").exists());
        assert!(root.join("new.bin").exists(), "new file must be preserved");
        assert!(root.join("kept.lock").exists(), "keep pattern must protect");
        assert!(root.exists(), "the rule root is never deleted");

        // Second pass: nothing eligible remains, and it must not fail.
        let report_again = scan(&set, &platform);
        assert_eq!(report_again.rules[0].state, crate::model::RuleState::Empty);
        assert_eq!(report_again.rules[0].bytes, 0);
        let cleaned_again = clean(&set, &platform, &report_again, &["SYS-TEMP-USER"]);
        assert_eq!(cleaned_again.totals.removed_files, 0);
        assert_eq!(cleaned_again.totals.freed_bytes, 0);
        assert_eq!(cleaned_again.totals.failed, 0);
    }

    #[test]
    fn machine_rule_without_elevation_is_skipped_entirely() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("machine");
        write_aged(&root.join("old.bin"), 64, 10);
        let set = RuleSet {
            version: 2,
            rules: vec![rule(
                "SYS-TEMP-MACHINE",
                pattern(&root, "**"),
                7,
                Vec::new(),
                Scope::Machine,
            )],
        };
        let platform = TestingPlatform {
            elevated: false,
            ..TestingPlatform::default()
        };
        let report = scan(&set, &platform);
        let cleaned = clean(&set, &platform, &report, &["SYS-TEMP-MACHINE"]);
        assert_eq!(cleaned.totals.removed_files, 0);
        assert_eq!(cleaned.totals.skipped, 1);
        assert_eq!(cleaned.rules[0].skip_codes, vec![SkipCode::NeedsAdmin]);
        assert!(root.join("old.bin").exists());

        // With elevation the same rule cleans normally.
        let elevated = TestingPlatform {
            elevated: true,
            ..TestingPlatform::default()
        };
        let report = scan(&set, &elevated);
        let cleaned = clean(&set, &elevated, &report, &["SYS-TEMP-MACHINE"]);
        assert_eq!(cleaned.totals.removed_files, 1);
        assert!(!root.join("old.bin").exists());
    }

    #[test]
    fn owner_running_skips_the_whole_rule() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("chrome");
        write_aged(&root.join("cache.bin"), 64, 10);
        let mut chrome = rule(
            "BR-CHROME-CACHE",
            pattern(&root, "**"),
            7,
            Vec::new(),
            Scope::User,
        );
        chrome.owner_process = vec!["chrome.exe".to_string()];
        let set = RuleSet {
            version: 2,
            rules: vec![chrome],
        };
        let platform = TestingPlatform {
            running_processes: vec!["chrome.exe".to_string()],
            ..TestingPlatform::default()
        };
        let report = scan(&set, &platform);
        let cleaned = clean(&set, &platform, &report, &["BR-CHROME-CACHE"]);
        assert_eq!(cleaned.totals.removed_files, 0);
        assert_eq!(cleaned.rules[0].skip_codes, vec![SkipCode::OwnerRunning]);
        assert!(root.join("cache.bin").exists());
    }

    #[test]
    fn selection_validation_rejects_empty_and_unknown_ids() {
        let platform = TestingPlatform::default();
        let set = RuleSet {
            version: 2,
            rules: vec![rule(
                "SYS-TEMP-USER",
                pattern(Path::new("/tmp"), "**"),
                7,
                Vec::new(),
                Scope::User,
            )],
        };
        let cancel = AtomicBool::new(false);
        let report = ScanReport {
            schema_version: 1,
            run_id: "r".into(),
            started_at: String::new(),
            finished_at: String::new(),
            duration_ms: 0,
            elevated: false,
            ruleset_version: 2,
            totals: crate::model::ScanTotals {
                bytes: 0,
                files: 0,
                dirs: 0,
                empty_dirs: 0,
                denied: 0,
                reparse_skipped: 0,
                protected_skipped: 0,
                rule_count: 1,
                hit_rules: 0,
                unscanned_rules: 0,
                absent_rules: 0,
            },
            rules: Vec::new(),
            volumes: Vec::new(),
            warnings: Vec::new(),
            cancelled: false,
        };
        let empty =
            clean_rules(&set, &platform, &report, &[], "run", &|_| {}, &cancel).unwrap_err();
        assert_eq!(empty.code, "empty_selection");
        let unknown = clean_rules(
            &set,
            &platform,
            &report,
            &["NOPE-UNKNOWN".to_string()],
            "run",
            &|_| {},
            &cancel,
        )
        .unwrap_err();
        assert_eq!(unknown.code, "unknown_rule");
    }

    #[cfg(unix)]
    #[test]
    fn symlinked_content_is_never_deleted() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("root");
        let outside = temp.path().join("outside");
        std::fs::create_dir_all(&root).unwrap();
        write_aged(&outside.join("target.bin"), 64, 10);
        std::os::unix::fs::symlink(&outside, root.join("link")).unwrap();
        write_aged(&root.join("old.bin"), 8, 10);

        let set = RuleSet {
            version: 2,
            rules: vec![rule(
                "SYS-TEMP-USER",
                pattern(&root, "**"),
                7,
                Vec::new(),
                Scope::User,
            )],
        };
        let platform = TestingPlatform::default();
        let report = scan(&set, &platform);
        let cleaned = clean(&set, &platform, &report, &["SYS-TEMP-USER"]);
        assert_eq!(cleaned.totals.removed_files, 1);
        assert!(!root.join("old.bin").exists());
        assert!(
            outside.join("target.bin").exists(),
            "symlink target untouched"
        );
        assert!(root.join("link").exists());
    }
}
