//! Authoritative rule catalogue: loading, invariants, and the only place where
//! "what may be scanned" is decided.
//!
//! The YAML is embedded at compile time. A build that cannot validate its own
//! catalogue must not start: every invariant here exists because violating it
//! would either silently under-report (a permission error rendered as zero) or
//! delete something the catalogue never claimed.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};
use crate::model::{Executor, Measure, Pack, Resolver, Scope};

/// Built-in catalogue. `include_str!` keeps the release binary self-contained
/// and makes rule drift a compile-time, reviewable change.
pub const BUILTIN_RULES_YAML: &str = include_str!("../../../rules.t1.yaml");

pub const SUPPORTED_SCHEMA_VERSION: u32 = 2;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub id: String,
    /// Producer domain, `A`..=`R`; see docs/rule-reference.md.
    pub domain: String,
    pub pack: Pack,
    pub scope: Scope,
    #[serde(default)]
    pub resolver: Option<Resolver>,
    pub executor: Executor,
    pub age_days: u32,
    pub paths: Vec<String>,
    /// Glob patterns matched against the path relative to the resolved root.
    /// A matching file is reported as protected and never deleted.
    #[serde(default)]
    pub keep: Vec<String>,
    /// If any of these processes is running, the rule is skipped instead of
    /// fighting for live files.
    #[serde(default)]
    pub owner_process: Vec<String>,
    /// Diagnostic / sensitive item. Still scanned and cleanable when the user
    /// explicitly selects it, but never part of the default selection.
    #[serde(default)]
    pub opt_in: bool,
    #[serde(default)]
    pub measure: Measure,
}

impl Rule {
    pub fn requires_admin(&self) -> bool {
        self.scope == Scope::Machine
    }

    pub fn is_recycle_bin(&self) -> bool {
        self.executor == Executor::ApiRecycle
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RuleSet {
    pub version: u32,
    pub rules: Vec<Rule>,
}

impl RuleSet {
    pub fn load_builtin() -> AppResult<Self> {
        Self::from_yaml_str(BUILTIN_RULES_YAML)
    }

    pub fn from_yaml_str(yaml: &str) -> AppResult<Self> {
        let set: RuleSet = serde_yaml_ng::from_str(yaml)
            .map_err(|error| AppError::new("rules_invalid", error.to_string()))?;
        set.validate()?;
        Ok(set)
    }

    pub fn version(&self) -> u32 {
        self.version
    }

    pub fn len(&self) -> usize {
        self.rules.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &Rule> {
        self.rules.iter()
    }

    pub fn get(&self, id: &str) -> Option<&Rule> {
        self.rules.iter().find(|rule| rule.id == id)
    }

    pub fn pack_counts(&self) -> Vec<(Pack, usize)> {
        Pack::ALL
            .iter()
            .map(|pack| {
                (
                    *pack,
                    self.rules.iter().filter(|rule| rule.pack == *pack).count(),
                )
            })
            .collect()
    }

    pub fn validate(&self) -> AppResult<()> {
        if self.version != SUPPORTED_SCHEMA_VERSION {
            return Err(AppError::new(
                "rules_invalid",
                format!(
                    "unsupported ruleset version {} (expected {})",
                    self.version, SUPPORTED_SCHEMA_VERSION
                ),
            ));
        }
        if self.rules.is_empty() {
            return Err(AppError::new("rules_invalid", "ruleset contains no rules"));
        }

        let mut seen_ids = HashSet::new();
        for rule in &self.rules {
            validate_rule(rule)?;
            if !seen_ids.insert(rule.id.clone()) {
                return Err(AppError::rule(&rule.id, "id", "duplicate rule id"));
            }
        }
        Ok(())
    }
}

fn validate_rule(rule: &Rule) -> AppResult<()> {
    if !is_valid_id(&rule.id) {
        return Err(AppError::rule(
            &rule.id,
            "id",
            "must match DOMAIN-NAME using uppercase letters, digits and hyphens (no wildcards)",
        ));
    }

    let mut domain_chars = rule.domain.chars();
    let domain_ok = match (domain_chars.next(), domain_chars.next()) {
        (Some(ch), None) => ('A'..='R').contains(&ch),
        _ => false,
    };
    if !domain_ok {
        return Err(AppError::rule(
            &rule.id,
            "domain",
            "must be a single letter A-R",
        ));
    }

    if rule.age_days < 1 || rule.age_days > 3650 {
        return Err(AppError::rule(
            &rule.id,
            "age_days",
            "must be between 1 and 3650",
        ));
    }

    if rule.paths.is_empty() {
        return Err(AppError::rule(&rule.id, "paths", "must not be empty"));
    }

    if rule.executor == Executor::ApiRecycle {
        if rule.resolver != Some(Resolver::FixedVolumes) {
            return Err(AppError::rule(
                &rule.id,
                "resolver",
                "api_recycle requires resolver fixed_volumes",
            ));
        }
        if !rule
            .paths
            .iter()
            .all(|path| path.starts_with("$Recycle.Bin\\"))
        {
            return Err(AppError::rule(
                &rule.id,
                "paths",
                "api_recycle paths must stay under $Recycle.Bin",
            ));
        }
    }

    for path in &rule.paths {
        validate_scan_pattern(&rule.id, path, rule.resolver)?;
    }

    for keep in &rule.keep {
        validate_keep_pattern(&rule.id, keep)?;
    }

    for process in &rule.owner_process {
        if process.trim().is_empty() || process.contains(['/', '\\', '*', '?', '<', '>', '|', ':'])
        {
            return Err(AppError::rule(
                &rule.id,
                "owner_process",
                format!("invalid process name `{process}`"),
            ));
        }
    }

    Ok(())
}

fn is_valid_id(id: &str) -> bool {
    if id.is_empty() || !id.is_ascii() {
        return false;
    }
    if id.contains('*') || id.contains('?') {
        return false;
    }
    let mut segments = id.split('-');
    let Some(first) = segments.next() else {
        return false;
    };
    if first.is_empty() || !first.bytes().all(|byte| byte.is_ascii_uppercase()) {
        return false;
    }
    let mut count = 1;
    for segment in segments {
        if segment.is_empty()
            || !segment
                .bytes()
                .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit())
        {
            return false;
        }
        count += 1;
    }
    count >= 2
}

fn validate_scan_pattern(rule_id: &str, path: &str, resolver: Option<Resolver>) -> AppResult<()> {
    if path.trim().is_empty() {
        return Err(AppError::rule(rule_id, "paths", "empty path"));
    }
    if path.contains("...") || path.contains('<') || path.contains('>') {
        return Err(AppError::rule(
            rule_id,
            "paths",
            format!("`{path}` contains a forbidden placeholder or `...`"),
        ));
    }
    if path.contains('/') {
        return Err(AppError::rule(
            rule_id,
            "paths",
            format!("`{path}` must use backslashes on Windows"),
        ));
    }
    if path.starts_with("\\\\") {
        return Err(AppError::rule(
            rule_id,
            "paths",
            "UNC roots are not supported",
        ));
    }
    if path.ends_with('\\') && !is_drive_root(path) {
        return Err(AppError::rule(
            rule_id,
            "paths",
            format!("`{path}` must not end with a backslash"),
        ));
    }

    let absolute = is_drive_absolute(path);
    let env_rooted = starts_with_env(path);
    match resolver {
        None => {
            if !absolute && !env_rooted {
                return Err(AppError::rule(
                    rule_id,
                    "paths",
                    format!("`{path}` must be absolute or start with %VAR%"),
                ));
            }
            if path.starts_with("**") {
                return Err(AppError::rule(
                    rule_id,
                    "paths",
                    "`**` cannot be the first segment of a scan root",
                ));
            }
        }
        Some(_) => {
            if absolute || env_rooted {
                return Err(AppError::rule(
                    rule_id,
                    "paths",
                    format!("`{path}` must be relative when a resolver is set"),
                ));
            }
            if path.starts_with("**") || path.starts_with('\\') {
                return Err(AppError::rule(
                    rule_id,
                    "paths",
                    "resolver-relative paths must start with a concrete segment",
                ));
            }
        }
    }

    let segments = split_segments(path);
    if segments.is_empty() {
        return Err(AppError::rule(rule_id, "paths", "path has no segments"));
    }
    if resolver.is_some() && segments.contains(&"..") {
        return Err(AppError::rule(
            rule_id,
            "paths",
            "resolver-relative paths must not contain `..`",
        ));
    }
    if segments.len() >= 2
        && segments[0].ends_with(':')
        && (segments[1].contains('*') || segments[1] == "..")
    {
        return Err(AppError::rule(
            rule_id,
            "paths",
            "a scan root must not be a whole drive (drive root + wildcard)",
        ));
    }
    for (index, segment) in segments.iter().enumerate() {
        if segment.is_empty() {
            return Err(AppError::rule(
                rule_id,
                "paths",
                format!("`{path}` contains an empty segment"),
            ));
        }
        if segment.contains('?') || segment.contains(['[', ']', '{', '}']) {
            return Err(AppError::rule(
                rule_id,
                "paths",
                format!("`{path}` uses unsupported wildcard syntax"),
            ));
        }
        if segment.contains("**") && *segment != "**" {
            return Err(AppError::rule(
                rule_id,
                "paths",
                format!("`{path}`: `**` must be a complete path segment"),
            ));
        }
        if *segment == "**" && index == 0 {
            return Err(AppError::rule(
                rule_id,
                "paths",
                "a scan root cannot begin with `**`",
            ));
        }
        if segment.contains('*') && !segment.contains('%') && env_rooted && index == 0 {
            return Err(AppError::rule(
                rule_id,
                "paths",
                "environment variables cannot contain wildcards",
            ));
        }
    }
    Ok(())
}

fn validate_keep_pattern(rule_id: &str, pattern: &str) -> AppResult<()> {
    if pattern.trim().is_empty() {
        return Err(AppError::rule(rule_id, "keep", "empty pattern"));
    }
    if pattern.contains("...") || pattern.contains('<') || pattern.contains('>') {
        return Err(AppError::rule(
            rule_id,
            "keep",
            format!("`{pattern}` contains a forbidden placeholder"),
        ));
    }
    if pattern.starts_with('/') || pattern.starts_with('\\') {
        return Err(AppError::rule(
            rule_id,
            "keep",
            "keep patterns must be relative",
        ));
    }
    if is_drive_absolute(pattern) || starts_with_env(pattern) {
        return Err(AppError::rule(
            rule_id,
            "keep",
            "keep patterns must be relative",
        ));
    }
    let normalized = pattern.replace('/', "\\");
    for segment in split_segments(&normalized) {
        if segment.is_empty() || segment == ".." || segment == "." {
            return Err(AppError::rule(
                rule_id,
                "keep",
                format!("`{pattern}` contains an invalid segment"),
            ));
        }
        if segment.contains("**") && segment != "**" {
            return Err(AppError::rule(
                rule_id,
                "keep",
                format!("`{pattern}`: `**` must be a complete segment"),
            ));
        }
        if segment.contains(['?', '[', ']', '{', '}']) {
            return Err(AppError::rule(
                rule_id,
                "keep",
                format!("`{pattern}` uses unsupported wildcard syntax"),
            ));
        }
    }
    Ok(())
}

fn split_segments(path: &str) -> Vec<&str> {
    path.split('\\')
        .filter(|segment| !segment.is_empty())
        .collect()
}

fn is_drive_absolute(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && bytes[2] == b'\\'
}

fn is_drive_root(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.len() == 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && bytes[2] == b'\\'
}

fn starts_with_env(path: &str) -> bool {
    if !path.starts_with('%') {
        return false;
    }
    let Some(end) = path[1..].find('%') else {
        return false;
    };
    let name = &path[1..1 + end];
    if name.is_empty() {
        return false;
    }
    if !name.bytes().all(|byte| {
        byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'(' | b')' | b'.' | b'-')
    }) {
        return false;
    }
    let rest = &path[end + 2..];
    rest.is_empty() || rest.starts_with('\\')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_ruleset_is_valid_and_complete() {
        let set = RuleSet::load_builtin().expect("built-in rules must validate");
        assert_eq!(set.version(), 2);
        assert_eq!(set.len(), 74);
        assert!(set.get("SYS-TEMP-USER").is_some());
        assert!(set.get("BR-EDGE-CACHE").is_some());
        assert_eq!(
            set.pack_counts(),
            vec![
                (Pack::Core, 31),
                (Pack::Browser, 17),
                (Pack::Dev, 9),
                (Pack::App, 12),
                (Pack::Cloud, 4),
                (Pack::Virt, 1),
            ]
        );
        let recycle = set.get("WIN-POL-RECYCLE").expect("recycle rule");
        assert!(recycle.is_recycle_bin());
        assert!(!recycle.requires_admin());
        assert!(!set.iter().any(|rule| rule.id.contains('*')));

        let opt_in: Vec<&str> = set
            .iter()
            .filter(|rule| rule.opt_in)
            .map(|rule| rule.id.as_str())
            .collect();
        assert_eq!(
            opt_in,
            vec![
                "WIN-LOG-IIS",
                "WIN-CRASH-MEMORY",
                "WIN-CRASH-MINIDUMP",
                "WIN-CRASH-LIVE",
                "WIN-CRASH-USERDUMPS",
            ]
        );
        for id in ["WIN-CRASH-MEMORY", "WIN-CRASH-MINIDUMP", "WIN-CRASH-LIVE"] {
            assert_eq!(set.get(id).unwrap().age_days, 30, "{id} retention");
        }
        assert_eq!(set.get("WIN-LOG-CBS").unwrap().age_days, 7);
        assert_eq!(set.get("WIN-LOG-DISM").unwrap().age_days, 7);
        assert_eq!(set.get("WIN-CRASH-WER-MACHINE").unwrap().age_days, 14);
    }

    fn minimal_rule(id: &str) -> String {
        format!(
            r#"
version: 2
rules:
  - id: {id}
    domain: A
    pack: core
    scope: user
    executor: file
    age_days: 7
    paths:
      - 'C:\Temp\**'
"#
        )
    }

    #[test]
    fn wildcard_ids_are_rejected() {
        let error = RuleSet::from_yaml_str(&minimal_rule("BR-EDGE-*")).unwrap_err();
        assert_eq!(error.code, "rules_invalid");
        assert!(error.message.contains("id"));
    }

    #[test]
    fn age_must_be_positive() {
        let yaml = minimal_rule("SYS-TEST").replace("age_days: 7", "age_days: 0");
        let error = RuleSet::from_yaml_str(&yaml).unwrap_err();
        assert!(error.message.contains("age_days"));
    }

    #[test]
    fn relative_path_requires_resolver() {
        let yaml = minimal_rule("SYS-TEST").replace(r"'C:\Temp\**'", "'Temp\\**'");
        let error = RuleSet::from_yaml_str(&yaml).unwrap_err();
        assert!(error.message.contains("absolute"));
    }

    #[test]
    fn recursive_wildcard_must_be_a_whole_segment() {
        let yaml = minimal_rule("SYS-TEST").replace(r"'C:\Temp\**'", r"'C:\Temp\x**\y'");
        let error = RuleSet::from_yaml_str(&yaml).unwrap_err();
        assert!(error.message.contains("complete path segment"));
    }

    #[test]
    fn unknown_fields_are_rejected() {
        let yaml = format!("{}    typo: true\n", minimal_rule("SYS-TEST"));
        let error = RuleSet::from_yaml_str(&yaml).unwrap_err();
        assert_eq!(error.code, "rules_invalid");
    }

    #[test]
    fn recycle_executor_stays_under_recycle_bin() {
        let yaml = minimal_rule("WIN-POL-RECYCLE")
            .replace(
                "executor: file",
                "executor: api_recycle\n    resolver: fixed_volumes",
            )
            .replace(r"'C:\Temp\**'", "'C:\\Windows\\**'");
        let error = RuleSet::from_yaml_str(&yaml).unwrap_err();
        assert!(error.message.contains("$Recycle.Bin"));
    }

    #[test]
    fn whole_drive_wildcard_is_rejected() {
        let yaml = minimal_rule("SYS-TEST").replace(r"'C:\Temp\**'", r"'C:\**'");
        let error = RuleSet::from_yaml_str(&yaml).unwrap_err();
        assert!(error.message.contains("whole drive"));
    }

    #[test]
    fn resolver_relative_parent_is_rejected() {
        let yaml = minimal_rule("SYS-TEST")
            .replace(
                "executor: file",
                "executor: file\n    resolver: known_folders",
            )
            .replace(r"'C:\Temp\**'", r"'..\Temp\**'");
        let error = RuleSet::from_yaml_str(&yaml).unwrap_err();
        assert!(error.message.contains("`..`"));
    }

    #[test]
    fn duplicate_id_is_rejected() {
        let yaml = r#"
version: 2
rules:
  - id: SYS-TEST
    domain: A
    pack: core
    scope: user
    executor: file
    age_days: 7
    paths:
      - 'C:\Temp\**'
  - id: SYS-TEST
    domain: B
    pack: core
    scope: user
    executor: file
    age_days: 7
    paths:
      - 'C:\Other\**'
"#;
        let error = RuleSet::from_yaml_str(yaml).unwrap_err();
        assert!(error.message.contains("duplicate"));
    }

    #[test]
    fn env_root_is_accepted() {
        let yaml = minimal_rule("SYS-TEST").replace(r"'C:\Temp\**'", "'%LOCALAPPDATA%\\Temp\\**'");
        RuleSet::from_yaml_str(&yaml).expect("env-rooted path should validate");
    }
}
