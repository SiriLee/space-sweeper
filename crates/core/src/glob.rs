//! Wildcard semantics shared by scan patterns and `keep` protections.
//!
//! Scan patterns are always split into path segments by the resolver, so the
//! matcher never has to deal with a whole path string:
//!
//! * `*` matches exactly one segment (case-insensitive, `*` may appear several
//!   times inside a segment, e.g. `thumbcache_*.db`).
//! * `**` matches any number of segments (including zero) and is only valid as
//!   a complete segment; `rules.rs` enforces that.
//!
//! Traversal uses an NFA over pattern positions: the state set says which
//! pattern prefixes are still alive after consuming a relative path. That is
//! what lets `**/x` be traversed without pre-expanding the whole tree.

use globset::{GlobBuilder, GlobSet, GlobSetBuilder};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Segment {
    Literal(String),
    /// One segment with embedded `*` wildcards (`*.etl`, `~$*.docx`).
    Wild(String),
    /// Any depth (`**`).
    Deep,
}

impl Segment {
    pub fn matches(&self, name: &str) -> bool {
        match self {
            Segment::Literal(expected) => {
                expected.eq_ignore_ascii_case(name)
                    || expected.to_lowercase() == name.to_lowercase()
            }
            Segment::Wild(pattern) => wildcard_match(pattern, name),
            Segment::Deep => true,
        }
    }
}

/// Parses a rule pattern or the wildcard tail of a resolved path.
pub fn parse_segments(pattern: &str) -> Vec<Segment> {
    pattern
        .split(['/', '\\'])
        .filter(|segment| !segment.is_empty())
        .map(|segment| {
            if segment == "**" {
                Segment::Deep
            } else if segment.contains('*') {
                Segment::Wild(segment.to_string())
            } else {
                Segment::Literal(segment.to_string())
            }
        })
        .collect()
}

/// Case-insensitive single-segment glob supporting any number of `*`.
pub fn wildcard_match(pattern: &str, name: &str) -> bool {
    let pattern = pattern.to_lowercase();
    let name = name.to_lowercase();
    let parts: Vec<&str> = pattern.split('*').collect();
    if parts.len() == 1 {
        return pattern == name;
    }
    let mut position = 0usize;
    for (index, part) in parts.iter().enumerate() {
        if index == 0 {
            if !name.starts_with(part) {
                return false;
            }
            position = part.len();
        } else if index == parts.len() - 1 {
            if part.is_empty() {
                return true;
            }
            if name.len() < position + part.len() {
                return false;
            }
            return name[position..].ends_with(part);
        } else if !part.is_empty() {
            match name[position..].find(part) {
                Some(found) => position += found + part.len(),
                None => return false,
            }
        }
    }
    true
}

/// Initial NFA state set for a pattern (closes over trailing `**`).
pub fn initial_states(pattern: &[Segment]) -> Vec<usize> {
    closure(vec![0], pattern)
}

/// Advances the state set by one path segment.
pub fn advance(states: &[usize], pattern: &[Segment], name: &str) -> Vec<usize> {
    let mut next = Vec::new();
    for &position in states {
        if position < pattern.len() {
            match &pattern[position] {
                Segment::Deep => next.push(position),
                segment => {
                    if segment.matches(name) {
                        next.push(position + 1);
                    }
                }
            }
        }
    }
    closure(next, pattern)
}

/// True when the path consumed so far matches the pattern completely.
pub fn is_complete(states: &[usize], pattern: &[Segment]) -> bool {
    states.contains(&pattern.len())
}

/// True when at least one pattern prefix can still match deeper paths.
pub fn can_descend(states: &[usize], pattern: &[Segment]) -> bool {
    states.iter().any(|&position| position < pattern.len())
}

fn closure(mut states: Vec<usize>, pattern: &[Segment]) -> Vec<usize> {
    let mut changed = true;
    while changed {
        changed = false;
        let mut index = 0;
        while index < states.len() {
            let position = states[index];
            if position < pattern.len() && pattern[position] == Segment::Deep {
                let next = position + 1;
                if !states.contains(&next) {
                    states.push(next);
                    changed = true;
                }
            }
            index += 1;
        }
    }
    states.sort_unstable();
    states.dedup();
    states
}

/// `keep` matcher: matched against the path relative to the resolved root,
/// case-insensitively, with `/` and `\` both accepted.
pub struct KeepMatcher {
    matcher: GlobSet,
    empty: bool,
}

impl KeepMatcher {
    pub fn new(patterns: &[String]) -> Self {
        let mut builder = GlobSetBuilder::new();
        let mut empty = true;
        for pattern in patterns {
            let normalized = pattern.replace('\\', "/");
            let mut variants = vec![normalized.clone()];
            // A pattern without a separator protects that name at any depth;
            // that is safer than only protecting the root level.
            if !normalized.contains('/') {
                variants.push(format!("**/{normalized}"));
            } else if normalized.starts_with("**/") {
                // `**/x` should also match `x` at the root itself.
                variants.push(normalized.trim_start_matches("**/").to_string());
            }
            for variant in variants {
                if variant.is_empty() {
                    continue;
                }
                if let Ok(glob) = GlobBuilder::new(&variant)
                    .case_insensitive(true)
                    .literal_separator(true)
                    .backslash_escape(false)
                    .build()
                {
                    builder.add(glob);
                    empty = false;
                }
            }
        }
        let matcher = if empty {
            GlobSet::empty()
        } else {
            builder.build().unwrap_or_else(|_| GlobSet::empty())
        };
        Self { matcher, empty }
    }

    pub fn is_empty(&self) -> bool {
        self.empty
    }

    pub fn is_kept(&self, relative: &str) -> bool {
        if self.empty {
            return false;
        }
        let normalized = relative.replace('\\', "/");
        self.matcher.is_match(&normalized)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wildcard_matches_single_segments() {
        assert!(wildcard_match("*.etl", "CBS.etl"));
        assert!(wildcard_match("thumbcache_*.db", "thumbcache_256.db"));
        assert!(wildcard_match("~$*.docx", "~$report.docx"));
        assert!(wildcard_match("*", "anything at all"));
        assert!(wildcard_match("instance*", "instance1"));
        assert!(!wildcard_match("~$*.docx", "report.docx"));
        assert!(wildcard_match("A*B*C", "a-x-b-y-c"));
    }

    #[test]
    fn deep_segment_is_a_complete_segment() {
        let segments = parse_segments(r"User Data\*\Cache\**");
        assert_eq!(
            segments,
            vec![
                Segment::Literal("User Data".into()),
                Segment::Wild("*".into()),
                Segment::Literal("Cache".into()),
                Segment::Deep,
            ]
        );
        assert_eq!(parse_segments("**").len(), 1);
    }

    fn walk(pattern: &[Segment], names: &[&str]) -> Vec<usize> {
        let mut states = initial_states(pattern);
        for name in names {
            states = advance(&states, pattern, name);
        }
        states
    }

    #[test]
    fn matcher_handles_recursive_and_middle_deep() {
        let recursive = parse_segments(r"**");
        let states = walk(&recursive, &["a", "b", "c.dmp"]);
        assert!(is_complete(&states, &recursive));

        let middle = parse_segments(r"LiveKernelReports\**\*.dmp");
        assert!(is_complete(
            &walk(&middle, &["LiveKernelReports", "WATCHDOG", "mini.dmp"]),
            &middle
        ));
        assert!(is_complete(
            &walk(&middle, &["LiveKernelReports", "mini.dmp"]),
            &middle
        ));
        assert!(!is_complete(
            &walk(&middle, &["LiveKernelReports", "WATCHDOG", "mini.txt"]),
            &middle
        ));
    }

    #[test]
    fn single_wildcard_does_not_cross_segments() {
        let pattern = parse_segments(r"Logs\WindowsUpdate\*.etl");
        let matched = walk(&pattern, &["Logs", "WindowsUpdate", "a.etl"]);
        assert!(is_complete(&matched, &pattern));
        let nested = walk(&pattern, &["Logs", "WindowsUpdate", "deep", "a.etl"]);
        assert!(!is_complete(&nested, &pattern));
        // Traversal must stop when no pattern prefix survives.
        assert!(!can_descend(
            &advance(&initial_states(&pattern), &pattern, "Nope"),
            &pattern
        ));
    }

    #[test]
    fn descend_feasibility_tracks_partial_match() {
        let pattern = parse_segments(r"User Data\*\Cache\**");
        let states = walk(&pattern, &["User Data"]);
        assert!(can_descend(&states, &pattern));
        let states = walk(&pattern, &["User Data", "Profile 1"]);
        assert!(can_descend(&states, &pattern));
        let states = walk(&pattern, &["User Data", "Profile 1", "Cache"]);
        assert!(is_complete(&states, &pattern));
        assert!(can_descend(&states, &pattern));
    }

    #[test]
    fn keep_matcher_is_relative_case_insensitive_and_separator_agnostic() {
        let matcher = KeepMatcher::new(&[
            "**/*.lock".to_string(),
            "clr-debug-pipe*".to_string(),
            "dotnet-diagnostic-*".to_string(),
        ]);
        assert!(matcher.is_kept("a.lock"));
        assert!(matcher.is_kept("sub/deep/a.lock"));
        assert!(matcher.is_kept(r"sub\deep\a.lock"));
        assert!(matcher.is_kept("sub/clr-debug-pipe-123"));
        assert!(matcher.is_kept("clr-debug-pipe-123"));
        assert!(matcher.is_kept("dotnet-diagnostic-42"));
        assert!(!matcher.is_kept("sub/cache.bin"));
        assert!(!KeepMatcher::new(&[]).is_kept("anything"));
    }
}
