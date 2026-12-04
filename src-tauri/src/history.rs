//! Scan history: `%LOCALAPPDATA%\SpaceSweeper\history\scan-<timestamp>.json`.
//!
//! History is best-effort attribution data for later milestones. A failure to
//! persist it must never affect the scan result or the UI.

use std::io::Write;
use std::path::{Path, PathBuf};

use chrono::{SecondsFormat, Utc};
use space_sweeper_core::{ScanHistoryEntry, ScanReport};

const RETAINED: usize = 30;

/// Persist one summary and prune old entries. Errors are logged, not surfaced.
pub fn record(history_dir: &Path, report: &ScanReport) {
    let entry = ScanHistoryEntry {
        run_id: report.run_id.clone(),
        scanned_at: report.finished_at.clone(),
        bytes: report.totals.bytes,
        files: report.totals.files,
        duration_ms: report.duration_ms,
        elevated: report.elevated,
    };

    if let Err(error) = write_entry(history_dir, &entry) {
        tracing::warn!(
            history_dir = %history_dir.display(),
            %error,
            "failed to write scan history"
        );
    }
}

/// Most recent entries first, capped at `limit`.
pub fn recent(history_dir: &Path, limit: usize) -> Vec<ScanHistoryEntry> {
    let entries = match std::fs::read_dir(history_dir) {
        Ok(entries) => entries,
        Err(error) => {
            if error.kind() != std::io::ErrorKind::NotFound {
                tracing::warn!(
                    history_dir = %history_dir.display(),
                    %error,
                    "cannot read scan history"
                );
            }
            return Vec::new();
        }
    };

    let mut records: Vec<ScanHistoryEntry> = entries
        .flatten()
        .filter(|entry| is_history_file(&entry.path()))
        .filter_map(|entry| {
            let path = entry.path();
            match std::fs::read_to_string(&path) {
                Ok(text) => match serde_json::from_str::<ScanHistoryEntry>(&text) {
                    Ok(record) => Some(record),
                    Err(error) => {
                        tracing::warn!(path = %path.display(), %error, "skipping malformed scan history");
                        None
                    }
                },
                Err(error) => {
                    tracing::warn!(path = %path.display(), %error, "cannot read scan history entry");
                    None
                }
            }
        })
        .collect();

    records.sort_by(|left, right| sort_key(right).cmp(&sort_key(left)));
    records.truncate(limit);
    records
}

fn write_entry(history_dir: &Path, entry: &ScanHistoryEntry) -> std::io::Result<()> {
    std::fs::create_dir_all(history_dir)?;

    // RFC 3339 used verbatim except for `:`, which Windows rejects in file
    // names. The result still sorts chronologically for the retention pass.
    let stamp = Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true);
    let filename = format!("scan-{}.json", stamp.replace(':', "-"));
    let final_path = history_dir.join(filename);
    let temp_path = history_dir.join("scan-history.tmp");

    let json = serde_json::to_vec_pretty(entry)
        .map_err(|error| std::io::Error::other(format!("serialize scan history: {error}")))?;

    let write_result = (|| -> std::io::Result<()> {
        let mut file = std::fs::File::create(&temp_path)?;
        file.write_all(&json)?;
        file.sync_all()?;
        Ok(())
    })();
    if let Err(error) = write_result {
        let _ = std::fs::remove_file(&temp_path);
        return Err(error);
    }

    if let Err(error) = std::fs::rename(&temp_path, &final_path) {
        let _ = std::fs::remove_file(&temp_path);
        return Err(error);
    }

    prune(history_dir);
    Ok(())
}

fn prune(history_dir: &Path) {
    let entries = match std::fs::read_dir(history_dir) {
        Ok(entries) => entries,
        Err(error) => {
            tracing::warn!(
                history_dir = %history_dir.display(),
                %error,
                "cannot prune scan history"
            );
            return;
        }
    };

    let mut files: Vec<(String, PathBuf)> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            if !is_history_file(&path) {
                return None;
            }
            let name = path.file_name()?.to_str()?.to_string();
            Some((name, path))
        })
        .collect();

    if files.len() <= RETAINED {
        return;
    }

    files.sort_by(|left, right| left.0.cmp(&right.0));
    let excess = files.len() - RETAINED;
    for (_, path) in files.into_iter().take(excess) {
        if let Err(error) = std::fs::remove_file(&path) {
            tracing::warn!(path = %path.display(), %error, "failed to prune scan history");
        }
    }
}

fn is_history_file(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .map(|name| name.starts_with("scan-") && name.ends_with(".json"))
        .unwrap_or(false)
}

fn sort_key(entry: &ScanHistoryEntry) -> i64 {
    chrono::DateTime::parse_from_rfc3339(&entry.scanned_at)
        .map(|timestamp| timestamp.timestamp_millis())
        .unwrap_or(0)
}
