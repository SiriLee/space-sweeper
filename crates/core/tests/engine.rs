//! End-to-end tests through the public `Engine` facade with a controllable
//! platform. These run on Linux and Windows; path patterns are built with the
//! host separator and the resolver normalizes them.

use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use space_sweeper_core::{
    Engine, Executor, Measure, Pack, Rule, RuleSet, RuleState, Scope, TestingPlatform,
};

fn platform() -> TestingPlatform {
    TestingPlatform::default()
}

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

fn engine(rules: RuleSet, platform: TestingPlatform) -> Engine {
    Engine::with_platform(rules, Arc::new(platform))
}

fn scan(engine: &Engine) -> space_sweeper_core::ScanReport {
    let cancel = AtomicBool::new(false);
    engine.scan("integration-scan", &|_| {}, &cancel).unwrap()
}

#[test]
fn builtin_catalogue_scan_is_complete_schema_one_and_ordered() {
    let engine = engine(
        RuleSet::load_builtin().expect("built-in catalogue"),
        platform(),
    );
    let report = scan(&engine);
    assert_eq!(report.schema_version, 1);
    assert_eq!(report.run_id, "integration-scan");
    assert_eq!(report.ruleset_version, 2);
    assert_eq!(report.rules.len(), 74);
    assert_eq!(report.totals.rule_count, 74);
    assert!(!report.cancelled);

    for (scan, rule) in report.rules.iter().zip(engine.rules().iter()) {
        assert_eq!(scan.rule_id, rule.id);
        assert_eq!(scan.pack, rule.pack);
        assert_eq!(scan.domain, rule.domain);
        assert_eq!(scan.scope, rule.scope);
        assert_eq!(scan.executor, rule.executor);
        assert_eq!(scan.age_days, rule.age_days);
        assert_eq!(scan.requires_admin, rule.scope == Scope::Machine);
    }

    // Totals are the sum of the per-rule rows.
    let bytes: u64 = report.rules.iter().map(|rule| rule.bytes).sum();
    let files: u64 = report.rules.iter().map(|rule| rule.files).sum();
    let dirs: u64 = report.rules.iter().map(|rule| rule.dirs).sum();
    let denied: u64 = report.rules.iter().map(|rule| rule.denied).sum();
    assert_eq!(report.totals.bytes, bytes);
    assert_eq!(report.totals.files, files);
    assert_eq!(report.totals.dirs, dirs);
    assert_eq!(report.totals.denied, denied);

    // No path in the catalogue is silently zeroed: every rule is in a
    // well-defined state and unresolvable environment variables surface as
    // `error`, never as `empty`.
    for scan in &report.rules {
        if scan.state == RuleState::Error {
            assert_eq!(scan.error.as_deref(), Some("unknown_env"));
            assert_eq!(scan.bytes, 0);
        }
    }
    assert!(engine.volumes().is_empty());
    assert!(!engine.elevated());
}

#[test]
fn shadowed_roots_are_counted_once_and_cleaned_in_their_own_rule() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("root");
    let sub = root.join("sub");
    write_aged(&root.join("outer.bin"), 11, 10);
    write_aged(&sub.join("inner.bin"), 22, 10);

    let set = ruleset(vec![
        rule("SYS-OUTER", pattern(&root, "**"), 7, Vec::new()),
        rule("SYS-INNER", pattern(&sub, "**"), 7, Vec::new()),
    ]);
    let engine = engine(set, platform());
    let report = scan(&engine);

    let outer = report
        .rules
        .iter()
        .find(|scan| scan.rule_id == "SYS-OUTER")
        .unwrap();
    let inner = report
        .rules
        .iter()
        .find(|scan| scan.rule_id == "SYS-INNER")
        .unwrap();
    assert_eq!(outer.bytes, 11, "child root must not be double counted");
    assert_eq!(outer.files, 1);
    assert_eq!(inner.bytes, 22);
    assert_eq!(inner.files, 1);
    assert_eq!(report.totals.bytes, 33);

    let cancel = AtomicBool::new(false);
    let cleaned = engine
        .clean(
            "integration-clean",
            &report,
            &["SYS-OUTER".to_string()],
            &|_| {},
            &cancel,
        )
        .unwrap();
    assert_eq!(cleaned.totals.removed_files, 1);
    assert_eq!(cleaned.totals.freed_bytes, 11);
    assert!(!root.join("outer.bin").exists());
    assert!(
        sub.join("inner.bin").exists(),
        "the shadowed rule keeps ownership of its subtree"
    );
    assert!(root.join("sub").exists());

    // Cleaning the inner rule now removes the remaining file.
    let report = scan(&engine);
    let cleaned = engine
        .clean(
            "integration-clean-2",
            &report,
            &["SYS-INNER".to_string()],
            &|_| {},
            &cancel,
        )
        .unwrap();
    assert_eq!(cleaned.totals.removed_files, 1);
    assert!(!sub.exists() || !sub.join("inner.bin").exists());
    assert!(root.exists());
}

#[test]
fn clean_is_addressed_by_rule_id_only() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("root");
    write_aged(&root.join("old.bin"), 5, 10);
    let set = ruleset(vec![rule(
        "SYS-TEMP-USER",
        pattern(&root, "**"),
        7,
        Vec::new(),
    )]);
    let engine = engine(set, platform());
    let report = scan(&engine);
    let cancel = AtomicBool::new(false);

    // Paths are not rule ids: the engine must refuse them.
    let error = engine
        .clean(
            "run",
            &report,
            &[root.to_string_lossy().into_owned()],
            &|_| {},
            &cancel,
        )
        .unwrap_err();
    assert_eq!(error.code, "unknown_rule");
    assert!(root.join("old.bin").exists());

    let empty = engine
        .clean("run", &report, &[], &|_| {}, &cancel)
        .unwrap_err();
    assert_eq!(empty.code, "empty_selection");
    assert!(root.join("old.bin").exists());
}

#[test]
fn recycler_rule_cleans_old_pairs_through_the_engine() {
    let temp = tempfile::tempdir().unwrap();
    let bin = temp.path().join("$Recycle.Bin");
    let sid = bin.join("S-1-5-21-7777");
    std::fs::create_dir_all(sid.join("$RZZZZ").join("tree")).unwrap();
    std::fs::write(
        sid.join("$RZZZZ").join("tree").join("payload.bin"),
        vec![0u8; 200],
    )
    .unwrap();
    let old = SystemTime::now() - Duration::from_secs(40 * 86_400);
    let unix = old.duration_since(SystemTime::UNIX_EPOCH).unwrap();
    let filetime = (unix.as_nanos() / 100) as u64 + 116_444_736_000_000_000;
    let mut header = Vec::new();
    header.extend_from_slice(&1u64.to_le_bytes());
    header.extend_from_slice(&200u64.to_le_bytes());
    header.extend_from_slice(&filetime.to_le_bytes());
    header.extend_from_slice(&0u32.to_le_bytes());
    std::fs::write(sid.join("$IZZZZ"), header).unwrap();

    let recycle_rule = Rule {
        id: "WIN-POL-RECYCLE".to_string(),
        domain: "G".to_string(),
        pack: Pack::Core,
        // The catalogue now treats recycle bins as user-scope: a standard user
        // must be able to clean their own bin.
        scope: Scope::User,
        resolver: Some(space_sweeper_core::Resolver::FixedVolumes),
        executor: Executor::ApiRecycle,
        age_days: 30,
        paths: vec!["$Recycle.Bin\\*".to_string()],
        keep: Vec::new(),
        owner_process: Vec::new(),
        opt_in: false,
        measure: Measure::Logical,
    };
    let platform = TestingPlatform {
        elevated: false,
        volumes: vec![space_sweeper_core::VolumeInfo {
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
    let engine = engine(ruleset(vec![recycle_rule]), platform);
    let report = scan(&engine);
    let scan = &report.rules[0];
    assert_eq!(scan.state, RuleState::Hit);
    assert_eq!(scan.files, 2, "payload file + $I header");
    assert!(scan.bytes >= 200);

    let cancel = AtomicBool::new(false);
    let cleaned = engine
        .clean(
            "clean-recycle",
            &report,
            &["WIN-POL-RECYCLE".to_string()],
            &|_| {},
            &cancel,
        )
        .unwrap();
    assert_eq!(cleaned.totals.removed_files, 2);
    assert!(!sid.join("$IZZZZ").exists());
    assert!(!sid.join("$RZZZZ").exists());
    assert!(!cleaned.cancelled);
}
