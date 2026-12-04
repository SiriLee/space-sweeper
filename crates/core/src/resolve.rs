//! Rule path resolution.
//!
//! A rule yields one or more [`RootSpec`]s. A root is the longest concrete
//! prefix of the pattern; anything after the first wildcard is kept as a
//! matcher tail (`remain`) for the scanner. Resolving only the concrete prefix
//! is what keeps wildcard expansion bounded: `...\User Data\*\Cache\**` stops
//! at `...\User Data` and traversal decides which profiles actually exist.
//!
//! Supports exactly the three resolvers in the catalogue:
//! `fixed_volumes`, `known_folders`, `steam_libraries`.

use std::collections::HashSet;
use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::error::AppError;
use crate::glob::Segment;
use crate::model::{Resolver, SkipCode};
use crate::platform::{
    is_strictly_within, native_separators, normalize_path, path_key, skip_code_for_io, Platform,
};
use crate::rules::{Rule, RuleSet};

/// Result of probing the concrete part of a pattern.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RootProbe {
    Exists,
    Missing,
    Denied,
}

/// One scan root, i.e. the concrete head of a rule pattern.
#[derive(Debug, Clone)]
pub struct RootSpec {
    /// Concrete path that exists (or is reported missing/denied).
    pub base: PathBuf,
    /// The catalogue pattern that produced this root, verbatim.
    pub pattern: String,
    /// Remaining pattern segments below `base` (for a file root this is empty).
    pub remain: Vec<Segment>,
    /// `base` is a regular file and is itself the scan target.
    pub is_file: bool,
    pub probe: RootProbe,
    /// The same concrete path was already claimed by a higher-priority rule;
    /// the subtree is counted there, not here.
    pub deduped: bool,
    /// Normalized keys of descendant roots owned by other rules. The scanner
    /// never descends into these subtrees.
    pub prune_keys: Vec<String>,
    /// Wildcard tails (relative to the same base) owned by a more specific
    /// rule. Used when two roots share a base, e.g. `%TEMP%\**` vs
    /// `%TEMP%\VSGit*\**`: the broad root must not descend into the tail the
    /// narrow root already owns.
    pub prune_tails: Vec<Vec<Segment>>,
}

#[derive(Debug, Clone, Default)]
pub struct RuleResolution {
    pub roots: Vec<RootSpec>,
    /// Machine-readable resolution error code (`unknown_env`).
    pub error: Option<String>,
    pub error_detail: Option<String>,
}

/// Resolves every rule in catalogue order.
pub fn resolve_all(rules: &RuleSet, platform: &dyn Platform) -> Vec<RuleResolution> {
    let mut resolutions: Vec<RuleResolution> = rules
        .rules
        .iter()
        .map(|rule| resolve_rule(rule, platform))
        .collect();
    dedupe_and_shadow(&mut resolutions);
    resolutions
}

/// Resolves a single rule; exposed for tests and diagnostics.
pub fn resolve_rule(rule: &Rule, platform: &dyn Platform) -> RuleResolution {
    let mut resolution = RuleResolution::default();

    let resolver_roots = match rule.resolver {
        Some(resolver) => resolver_roots(resolver, platform),
        None => Vec::new(),
    };
    // A resolver with no roots means "the thing is not installed" (no fixed
    // volumes, no Steam library, no known folder). The rule is absent, not
    // an error.
    if rule.resolver.is_some() && resolver_roots.is_empty() {
        return resolution;
    }

    for pattern in &rule.paths {
        let expanded = if pattern.contains('%') {
            match expand_env_vars(pattern, &lookup_env) {
                Ok(value) => value,
                Err(detail) => {
                    if resolution.error.is_none() {
                        resolution.error = Some("unknown_env".to_string());
                        resolution.error_detail =
                            Some(format!("{detail} (rule pattern `{pattern}`)"));
                    }
                    continue;
                }
            }
        } else {
            pattern.clone()
        };

        let candidates: Vec<String> = if rule.resolver.is_some() {
            resolver_roots
                .iter()
                .map(|root| join_pattern(root, &expanded))
                .collect()
        } else {
            vec![expanded]
        };

        for full in candidates {
            let (base, mut remain) = split_scan_pattern(&full);
            if base.as_os_str().is_empty() {
                continue;
            }
            let (probe, meta) = probe_base(&base);
            let mut is_file = false;
            if probe == RootProbe::Exists {
                let Some(meta) = meta else { continue };
                if meta.is_dir() {
                    if remain.is_empty() {
                        // A concrete directory root means "scan its contents".
                        remain = vec![Segment::Deep];
                    }
                } else if meta.is_file() {
                    if remain.is_empty() {
                        is_file = true;
                    } else {
                        // A wildcard tail below a regular file can never match.
                        resolution.roots.push(RootSpec {
                            base,
                            pattern: pattern.clone(),
                            remain: Vec::new(),
                            is_file: false,
                            probe: RootProbe::Missing,
                            deduped: false,
                            prune_keys: Vec::new(),
                            prune_tails: Vec::new(),
                        });
                        continue;
                    }
                }
                // Symlinks and other reparse-like entries are kept as dir roots;
                // the scanner refuses to follow them and reports unscanned.
            }
            resolution.roots.push(RootSpec {
                base,
                pattern: pattern.clone(),
                remain,
                is_file,
                probe,
                deduped: false,
                prune_keys: Vec::new(),
                prune_tails: Vec::new(),
            });
        }
    }
    resolution
}

/// Identity of a scan root. The concrete base alone is not enough: several
/// paths in the same rule often share a base and differ only in the wildcard
/// tail (`...\User Data\*\Cache\**` vs `...\User Data\*\Code Cache\**`).
/// Deduping on the base would silently skip every tail after the first.
fn root_identity(root: &RootSpec) -> String {
    let mut key = path_key(&root.base);
    key.push('\u{1}');
    for segment in &root.remain {
        match segment {
            Segment::Literal(value) => {
                key.push('L');
                key.push_str(&value.to_lowercase());
            }
            Segment::Wild(value) => {
                key.push('W');
                key.push_str(&value.to_lowercase());
            }
            Segment::Deep => key.push('D'),
        }
        key.push('\u{2}');
    }
    key.push(if root.is_file { 'f' } else { 'd' });
    key
}

fn dedupe_and_shadow(resolutions: &mut [RuleResolution]) {
    // 1. Only identical roots (base + wildcard tail + file/directory kind) are
    // counted once. Sharing a base is normal and must not shadow siblings.
    let mut seen: HashSet<String> = HashSet::new();
    for resolution in resolutions.iter_mut() {
        for root in resolution.roots.iter_mut() {
            if !seen.insert(root_identity(root)) {
                root.deduped = true;
            }
        }
    }

    // 2. A root that is a strict descendant of another root is pruned from the
    //    parent scan; the descendant rule owns it. This is the root-level
    //    shadowing that keeps `%TEMP%` and `%TEMP%\Adobe` from double counting.
    let winners: Vec<String> = {
        let mut keys: Vec<String> = resolutions
            .iter()
            .flat_map(|resolution| resolution.roots.iter())
            .filter(|root| !root.deduped)
            .map(|root| path_key(&root.base))
            .collect();
        keys.sort();
        keys.dedup();
        keys
    };
    for resolution in resolutions.iter_mut() {
        for root in resolution.roots.iter_mut() {
            if root.deduped {
                continue;
            }
            let own = path_key(&root.base);
            root.prune_keys = winners
                .iter()
                .filter(|candidate| **candidate != own)
                .filter(|candidate| is_strictly_within(Path::new(candidate), &root.base))
                .cloned()
                .collect();
        }
    }

    // 3. Same-base narrower roots. A broad `**` root must skip the subtrees
    //    owned by a sibling root with the same base. Without this,
    //    `%TEMP%\**` and `%TEMP%\VSGit*\**` both count the same files after
    //    the base-only dedupe bug was fixed.
    let same_base_tails: Vec<(String, Vec<Segment>)> = resolutions
        .iter()
        .flat_map(|resolution| resolution.roots.iter())
        .filter(|root| !root.deduped)
        .filter(|root| root.remain.last() == Some(&Segment::Deep))
        .filter(|root| {
            root.remain
                .iter()
                .filter(|segment| **segment == Segment::Deep)
                .count()
                == 1
        })
        .map(|root| (path_key(&root.base), root.remain.clone()))
        .collect();
    for resolution in resolutions.iter_mut() {
        for root in resolution.roots.iter_mut() {
            if root.deduped || root.remain != vec![Segment::Deep] {
                continue;
            }
            let own = path_key(&root.base);
            root.prune_tails = same_base_tails
                .iter()
                .filter(|(base, tail)| *base == own && *tail != root.remain)
                .map(|(_, tail)| tail.clone())
                .collect();
        }
    }
}

fn resolver_roots(resolver: Resolver, platform: &dyn Platform) -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = match resolver {
        Resolver::FixedVolumes => platform
            .volumes()
            .into_iter()
            .filter(|volume| volume.kind == "fixed")
            .map(|volume| PathBuf::from(volume.mount_point))
            .collect(),
        Resolver::KnownFolders => platform.known_folders(),
        Resolver::SteamLibraries => platform.steam_libraries(),
    };
    roots.retain(|root| !root.as_os_str().is_empty());
    let mut seen = HashSet::new();
    roots.retain(|root| seen.insert(path_key(root)));
    roots
}

fn join_pattern(root: &Path, pattern: &str) -> String {
    let native = native_separators(pattern);
    root.join(Path::new(&native)).to_string_lossy().into_owned()
}

/// Splits a fully expanded pattern into its concrete head and the wildcard
/// tail, normalizing `.` and `..` on the concrete part.
pub fn split_scan_pattern(full: &str) -> (PathBuf, Vec<Segment>) {
    let native = native_separators(full);
    let path = Path::new(&native);
    let mut base = PathBuf::new();
    let mut tail: Vec<String> = Vec::new();
    let mut in_tail = false;

    for component in path.components() {
        match component {
            Component::Prefix(prefix) => base.push(prefix.as_os_str()),
            Component::RootDir => base.push(Component::RootDir.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => {
                if in_tail {
                    tail.push("..".to_string());
                } else {
                    base.pop();
                }
            }
            Component::Normal(name) => {
                let text = name.to_string_lossy().into_owned();
                if in_tail || text.contains('*') {
                    in_tail = true;
                    tail.push(text);
                } else {
                    base.push(name);
                }
            }
        }
    }

    let remain = tail
        .into_iter()
        .map(|segment| {
            if segment == "**" {
                Segment::Deep
            } else if segment.contains('*') {
                Segment::Wild(segment)
            } else {
                Segment::Literal(segment)
            }
        })
        .collect();
    (normalize_path(&base), remain)
}

fn probe_base(path: &Path) -> (RootProbe, Option<fs::Metadata>) {
    match fs::symlink_metadata(path) {
        Ok(meta) => (RootProbe::Exists, Some(meta)),
        Err(error) => match skip_code_for_io(&error) {
            SkipCode::NotFound => (RootProbe::Missing, None),
            _ => (RootProbe::Denied, None),
        },
    }
}

/// Manual `%VAR%` expansion.
///
/// `rules.rs` guarantees that a pattern with a variable starts with one, but
/// this expands any variable anywhere in the string. An unknown variable is an
/// error: silently replacing it with an empty string would scan the wrong
/// directory (for example the whole current drive).
pub fn expand_env_vars(
    raw: &str,
    lookup: &dyn Fn(&str) -> Option<String>,
) -> Result<String, String> {
    let mut output = String::with_capacity(raw.len());
    let mut rest = raw;
    loop {
        let Some(start) = rest.find('%') else {
            output.push_str(rest);
            break;
        };
        output.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let Some(end) = after.find('%') else {
            output.push('%');
            output.push_str(after);
            break;
        };
        let name = &after[..end];
        if name.is_empty() {
            output.push('%');
            rest = after;
            continue;
        }
        if !is_env_name(name) {
            output.push('%');
            output.push_str(name);
            output.push('%');
            rest = &after[end + 1..];
            continue;
        }
        match lookup(name) {
            Some(value) => output.push_str(&value),
            None => return Err(format!("unknown environment variable %{name}%")),
        }
        rest = &after[end + 1..];
    }
    Ok(output)
}

fn is_env_name(name: &str) -> bool {
    name.chars()
        .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '(' | ')' | '.' | '-'))
}

/// Environment lookup that is case-insensitive on every host. Windows is
/// already case-insensitive; Unix tests rely on this fallback.
fn lookup_env(name: &str) -> Option<String> {
    if let Ok(value) = std::env::var(name) {
        return Some(value);
    }
    std::env::vars_os()
        .find(|(key, _)| key.to_string_lossy().eq_ignore_ascii_case(name))
        .and_then(|(_, value)| value.into_string().ok())
}

/// Debug helper: turn a resolution failure into the reporting error envelope.
pub fn resolution_error(rule_id: &str, resolution: &RuleResolution) -> Option<AppError> {
    resolution.error.as_ref().map(|code| {
        AppError::new(code.clone(), "rule path could not be resolved").with_detail(format!(
            "rule {rule_id}: {}",
            resolution.error_detail.clone().unwrap_or_default()
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Executor, Measure, Pack, Scope};
    use crate::platform::TestingPlatform;
    use std::path::PathBuf;

    fn rule(id: &str, paths: &[String], resolver: Option<Resolver>) -> Rule {
        Rule {
            id: id.to_string(),
            domain: "A".to_string(),
            pack: Pack::Core,
            scope: Scope::User,
            resolver,
            executor: Executor::File,
            age_days: 7,
            paths: paths.to_vec(),
            keep: Vec::new(),
            owner_process: Vec::new(),
            opt_in: false,
            measure: Measure::Allocation,
        }
    }

    fn ruleset(rules: Vec<Rule>) -> RuleSet {
        RuleSet { version: 2, rules }
    }

    /// Builds a rule path from a directory and a backslash-separated tail.
    fn rule_path(root: &Path, tail: &str) -> String {
        let separator = std::path::MAIN_SEPARATOR;
        format!("{}{separator}{tail}", root.display())
    }

    #[test]
    fn env_expansion_is_case_insensitive() {
        let lookup = |name: &str| {
            if name.eq_ignore_ascii_case("localappdata") {
                Some(r"C:\Users\me\AppData\Local".to_string())
            } else if name.eq_ignore_ascii_case("temp") {
                Some(r"C:\Users\me\AppData\Local\Temp".to_string())
            } else {
                None
            }
        };
        assert_eq!(
            expand_env_vars(r"%LOCALAPPDATA%\Temp\**", &lookup).unwrap(),
            r"C:\Users\me\AppData\Local\Temp\**"
        );
        assert_eq!(
            expand_env_vars("%temp%\\Adobe", &lookup).unwrap(),
            r"C:\Users\me\AppData\Local\Temp\Adobe"
        );
        assert_eq!(expand_env_vars("100%", &lookup).unwrap(), "100%");
        assert_eq!(expand_env_vars("%%", &lookup).unwrap(), "%%");
    }

    #[test]
    fn unknown_env_variable_is_an_error() {
        let error = expand_env_vars(r"%SWEEPER_NO_SUCH_VAR%\Temp", &|_| None).unwrap_err();
        assert!(error.contains("SWEEPER_NO_SUCH_VAR"));

        let path = "%SWEEPER_UNSET_VAR_FOR_TEST%\\**".to_string();
        std::env::remove_var("SWEEPER_UNSET_VAR_FOR_TEST");
        let set = ruleset(vec![rule("SYS-UNKNOWN", &[path], None)]);
        let resolved = resolve_all(&set, &TestingPlatform::default());
        assert_eq!(resolved.len(), 1);
        assert_eq!(resolved[0].error.as_deref(), Some("unknown_env"));
        assert!(resolved[0].roots.is_empty());
    }

    #[test]
    fn pattern_split_keeps_wildcard_tail() {
        let (base, remain) =
            split_scan_pattern(r"C:\Users\me\AppData\Local\Google\Chrome\User Data\*\Cache\**");
        assert!(base.ends_with("User Data"));
        assert_eq!(
            remain,
            vec![
                Segment::Wild("*".to_string()),
                Segment::Literal("Cache".to_string()),
                Segment::Deep
            ]
        );

        let (base, remain) = split_scan_pattern(r"C:\Windows\Logs\WindowsUpdate\*.etl");
        assert!(base.ends_with("WindowsUpdate"));
        assert_eq!(remain, vec![Segment::Wild("*.etl".to_string())]);

        let (base, remain) = split_scan_pattern(r"C:\Windows\Logs\CBS\CBS.log");
        assert!(base.ends_with("CBS.log"));
        assert!(remain.is_empty());
    }

    #[test]
    fn pattern_split_normalizes_dot_segments() {
        let (base, remain) = split_scan_pattern(r"C:\Temp\a\..\b\**");
        assert!(base.ends_with("Temp\\b") || base.ends_with("Temp/b"));
        assert_eq!(remain, vec![Segment::Deep]);
    }

    #[test]
    fn resolvers_expand_known_folders_and_volumes() {
        let temp = tempfile::tempdir().unwrap();
        let docs = temp.path().join("Documents");
        let desktop = temp.path().join("Desktop");
        std::fs::create_dir_all(&docs).unwrap();
        std::fs::create_dir_all(&desktop).unwrap();
        let platform = TestingPlatform {
            known_folders: vec![docs.clone(), desktop.clone()],
            volumes: vec![
                crate::model::VolumeInfo {
                    id: "C:".into(),
                    label: None,
                    mount_point: temp.path().to_string_lossy().into_owned(),
                    total_bytes: 0,
                    free_bytes: 0,
                    is_system: true,
                    kind: "fixed".into(),
                },
                crate::model::VolumeInfo {
                    id: "N:".into(),
                    label: None,
                    mount_point: temp.path().join("net").to_string_lossy().into_owned(),
                    total_bytes: 0,
                    free_bytes: 0,
                    is_system: false,
                    kind: "network".into(),
                },
            ],
            ..TestingPlatform::default()
        };
        let set = ruleset(vec![
            rule(
                "APP-OFFICE-LOCK",
                &["~$*.docx".to_string()],
                Some(Resolver::KnownFolders),
            ),
            rule(
                "WIN-POL-RECYCLE",
                &["$Recycle.Bin\\*".to_string()],
                Some(Resolver::FixedVolumes),
            ),
        ]);
        let resolved = resolve_all(&set, &platform);
        assert_eq!(resolved[0].roots.len(), 2);
        assert!(resolved[0]
            .roots
            .iter()
            .all(|root| root.remain == vec![Segment::Wild("~$*.docx".to_string())]));
        // Only the fixed volume is used, the network volume is filtered out.
        assert_eq!(resolved[1].roots.len(), 1);
        assert!(resolved[1].roots[0].base.ends_with("$Recycle.Bin"));
        assert_eq!(
            resolved[1].roots[0].remain,
            vec![Segment::Wild("*".to_string())]
        );
    }

    #[test]
    fn resolver_with_no_roots_is_absent_not_error() {
        let set = ruleset(vec![rule(
            "APP-STEAM-DL",
            &["steamapps\\downloading\\**".to_string()],
            Some(Resolver::SteamLibraries),
        )]);
        let resolved = resolve_all(&set, &TestingPlatform::default());
        assert!(resolved[0].error.is_none());
        assert!(resolved[0].roots.is_empty());
    }

    #[test]
    fn identical_roots_are_deduped() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().to_path_buf();
        std::fs::create_dir_all(root.join("Temp")).unwrap();
        let path_a = rule_path(&root.join("Temp"), "**");
        let path_b = rule_path(&root.join("Temp"), "**");
        let set = ruleset(vec![rule("SYS-TEMP-USER", &[path_a, path_b], None)]);
        let resolved = resolve_all(&set, &TestingPlatform::default());
        let roots = &resolved[0].roots;
        assert_eq!(roots.len(), 2);
        assert!(!roots[0].deduped);
        assert!(roots[1].deduped);
        // Only the winner participates in shadowing.
        assert!(roots[0].prune_keys.is_empty());
    }

    #[test]
    fn same_base_different_wildcard_tails_are_not_deduped() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().to_path_buf();
        let user_data = root.join("User Data");
        std::fs::create_dir_all(user_data.join("Default").join("Cache")).unwrap();
        std::fs::create_dir_all(user_data.join("Default").join("Code Cache")).unwrap();
        let cache = rule_path(&root, "User Data\\*\\Cache\\**");
        let code = rule_path(&root, "User Data\\*\\Code Cache\\**");
        let set = ruleset(vec![
            rule("BR-CHROME-CACHE", &[cache], None),
            rule("BR-CHROME-CODE", &[code], None),
        ]);
        let resolved = resolve_all(&set, &TestingPlatform::default());
        assert_eq!(resolved[0].roots.len(), 1);
        assert_eq!(resolved[1].roots.len(), 1);
        assert!(!resolved[0].roots[0].deduped);
        assert!(!resolved[1].roots[0].deduped);
        assert_ne!(resolved[0].roots[0].remain, resolved[1].roots[0].remain);
    }

    #[test]
    fn nested_roots_shadow_the_parent_subtree() {
        let temp = tempfile::tempdir().unwrap();
        let temp_root = temp.path().join("Temp");
        let adobe = temp_root.join("Adobe");
        std::fs::create_dir_all(&adobe).unwrap();
        let parent = rule_path(&temp_root, "**");
        let child = rule_path(&adobe, "**");
        let set = ruleset(vec![
            rule("SYS-TEMP-USER", &[parent], None),
            rule("APP-ADOBE-SCRATCH", &[child], None),
        ]);
        let resolved = resolve_all(&set, &TestingPlatform::default());
        assert_eq!(resolved[0].roots.len(), 1);
        assert_eq!(resolved[1].roots.len(), 1);
        let prune = &resolved[0].roots[0].prune_keys;
        assert_eq!(prune.len(), 1);
        assert_eq!(prune[0], path_key(&adobe));
        // The child root itself is not shadowed.
        assert!(resolved[1].roots[0].prune_keys.is_empty());
    }

    #[test]
    fn files_are_recognised_as_file_roots() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("CBS.log");
        std::fs::write(&file, b"log").unwrap();
        let set = ruleset(vec![rule(
            "WIN-LOG-CBS",
            &[rule_path(temp.path(), "CBS.log")],
            None,
        )]);
        let resolved = resolve_all(&set, &TestingPlatform::default());
        let root = &resolved[0].roots[0];
        assert!(root.is_file);
        assert!(root.remain.is_empty());
        assert_eq!(root.base, normalize_path(&file));
    }

    #[test]
    fn missing_root_is_reported_as_missing() {
        let temp = tempfile::tempdir().unwrap();
        let missing = temp.path().join("gone");
        let set = ruleset(vec![rule(
            "SYS-TEMP-MACHINE",
            &[PathBuf::from(&missing).to_string_lossy().into_owned()
                + std::path::MAIN_SEPARATOR_STR
                + "**"],
            None,
        )]);
        let resolved = resolve_all(&set, &TestingPlatform::default());
        assert_eq!(resolved[0].roots[0].probe, RootProbe::Missing);
    }
}
