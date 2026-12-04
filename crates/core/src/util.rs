//! Small shared helpers for skip accounting and file measurement.

use std::path::Path;

use crate::model::{Measure, SkipCode, SkipCount};
use crate::platform::Platform;

/// Adds `count` occurrences of `code` to a compact skip counter list.
pub(crate) fn bump_skip(counts: &mut Vec<(SkipCode, u64)>, code: SkipCode, count: u64) {
    if count == 0 {
        return;
    }
    if let Some(entry) = counts.iter_mut().find(|(existing, _)| *existing == code) {
        entry.1 += count;
    } else {
        counts.push((code, count));
    }
}

pub(crate) fn skip_count(counts: &[(SkipCode, u64)], code: SkipCode) -> u64 {
    counts
        .iter()
        .find(|(existing, _)| *existing == code)
        .map(|(_, count)| *count)
        .unwrap_or(0)
}

pub(crate) fn merge_skips(target: &mut Vec<(SkipCode, u64)>, source: &[(SkipCode, u64)]) {
    for (code, count) in source {
        bump_skip(target, *code, *count);
    }
}

/// Reusable skip accumulator that also tracks bytes and sample paths.
#[derive(Debug, Default, Clone)]
pub(crate) struct SkipTotals {
    pub counts: Vec<(SkipCode, u64)>,
    pub bytes: Vec<(SkipCode, u64)>,
}

impl SkipTotals {
    pub fn add(&mut self, code: SkipCode, count: u64, bytes: u64) {
        bump_skip(&mut self.counts, code, count);
        if bytes > 0 {
            if let Some(entry) = self
                .bytes
                .iter_mut()
                .find(|(existing, _)| *existing == code)
            {
                entry.1 += bytes;
            } else {
                self.bytes.push((code, bytes));
            }
        }
    }

    pub fn to_wire(&self) -> Vec<SkipCount> {
        let mut rows: Vec<SkipCount> = self
            .counts
            .iter()
            .map(|(code, count)| SkipCount {
                code: *code,
                count: *count,
                bytes: self
                    .bytes
                    .iter()
                    .find(|(existing, _)| existing == code)
                    .map(|(_, bytes)| *bytes)
                    .unwrap_or(0),
            })
            .collect();
        rows.sort_by_key(|row| row.code.as_str());
        rows
    }
}

/// Measured size of one file: allocation size when requested and available,
/// otherwise the logical length. The boolean flags a fallback so the report can
/// warn instead of silently switching measurement modes.
pub(crate) fn file_size(
    platform: &dyn Platform,
    path: &Path,
    meta: &std::fs::Metadata,
    measure: Measure,
) -> (u64, bool) {
    if measure == Measure::Logical {
        return (meta.len(), false);
    }
    match platform.allocation_size(path, meta) {
        Some(size) => (size, false),
        None => (meta.len(), true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skip_counters_accumulate_and_sort() {
        let mut counts = Vec::new();
        bump_skip(&mut counts, SkipCode::Denied, 2);
        bump_skip(&mut counts, SkipCode::Locked, 1);
        bump_skip(&mut counts, SkipCode::Denied, 3);
        assert_eq!(skip_count(&counts, SkipCode::Denied), 5);
        assert_eq!(skip_count(&counts, SkipCode::Locked), 1);
        assert_eq!(skip_count(&counts, SkipCode::IoError), 0);

        assert_eq!(counts.len(), 2);
    }

    #[test]
    fn skip_totals_track_bytes() {
        let mut totals = SkipTotals::default();
        totals.add(SkipCode::Protected, 2, 100);
        totals.add(SkipCode::Protected, 1, 50);
        let wire = totals.to_wire();
        assert_eq!(wire.len(), 1);
        assert_eq!(wire[0].count, 3);
        assert_eq!(wire[0].bytes, 150);
    }
}
