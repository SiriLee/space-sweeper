//! `sweeper-cli` — development and real-machine verification entry point.
//!
//! Commands:
//! * `validate` — load and validate the built-in catalogue, print statistics.
//! * `scan [--json PATH]` — real scan; JSON report either to `PATH` or stdout.
//! * `clean --rules ID,ID --yes` — explicit, confirmed clean. Never automatic.
//!
//! Logging goes through `tracing` to stderr; stdout carries the report summary
//! (and JSON when no `--json` path is given). There is no hidden auto-clean.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use space_sweeper_core::{
    CleanPhase, CleanProgress, CleanReport, Engine, Executor, RuleSet, RuleState, ScanPhase,
    ScanProgress, ScanReport, Scope,
};
use tracing_subscriber::EnvFilter;

fn main() {
    init_logging();
    let code = run();
    std::process::exit(code);
}

fn init_logging() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .without_time()
        .try_init();
}

fn usage() -> &'static str {
    "space-sweeper development CLI\n\
     \n\
     USAGE:\n\
     \x20 sweeper-cli validate\n\
     \x20 sweeper-cli scan [--json PATH]\n\
     \x20 sweeper-cli clean --rules ID[,ID...] --yes\n\
     \n\
     NOTES:\n\
     \x20 scan only reads metadata; it never deletes.\n\
     \x20 clean requires an explicit --yes and a non-empty --rules selection.\n\
     \x20 paths are always re-resolved from the built-in catalogue; the CLI\n\
     \x20 cannot be asked to delete an arbitrary path."
}

fn run() -> i32 {
    let mut args = std::env::args().skip(1);
    let Some(command) = args.next() else {
        eprintln!("{}", usage());
        return 2;
    };
    let rest: Vec<String> = args.collect();
    match command.as_str() {
        "validate" => cmd_validate(),
        "scan" => cmd_scan(&rest),
        "clean" => cmd_clean(&rest),
        "help" | "--help" | "-h" => {
            println!("{}", usage());
            0
        }
        other => {
            eprintln!("unknown command `{other}`");
            eprintln!("{}", usage());
            2
        }
    }
}

fn cmd_validate() -> i32 {
    let set = match RuleSet::load_builtin() {
        Ok(set) => set,
        Err(error) => {
            eprintln!("ruleset invalid: {error}");
            return 1;
        }
    };
    println!("ruleset version: {}", set.version());
    println!("rules: {}", set.len());
    println!("packs:");
    for (pack, count) in set.pack_counts() {
        println!("  {pack:<8} {count}");
    }
    let machine = set
        .iter()
        .filter(|rule| rule.scope == Scope::Machine)
        .count();
    println!("scopes: user={} machine={}", set.len() - machine, machine);
    let recycles = set
        .iter()
        .filter(|rule| rule.executor == Executor::ApiRecycle)
        .count();
    println!(
        "executors: file={} api_recycle={}",
        set.len() - recycles,
        recycles
    );
    let with_keep = set.iter().filter(|rule| !rule.keep.is_empty()).count();
    let with_owner = set
        .iter()
        .filter(|rule| !rule.owner_process.is_empty())
        .count();
    println!("keep patterns: {with_keep} rules; owner_process: {with_owner} rules");
    0
}

fn cmd_scan(args: &[String]) -> i32 {
    let mut json_path: Option<String> = None;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--json" => {
                index += 1;
                match args.get(index) {
                    Some(path) => json_path = Some(path.clone()),
                    None => {
                        eprintln!("--json requires a path argument");
                        return 2;
                    }
                }
            }
            other => {
                eprintln!("unknown scan argument `{other}`");
                return 2;
            }
        }
        index += 1;
    }

    let engine = match Engine::load_builtin() {
        Ok(engine) => engine,
        Err(error) => {
            eprintln!("cannot load ruleset: {error}");
            return 1;
        }
    };
    let run_id = run_id("scan");
    let cancel = AtomicBool::new(false);
    let logged = AtomicU64::new(u64::MAX);
    let progress = |progress: ScanProgress| {
        let show = match progress.phase {
            ScanPhase::Resolving | ScanPhase::Finalizing => true,
            ScanPhase::Scanning => progress.rules_done.is_multiple_of(10),
        };
        if show
            && logged.swap(u64::from(progress.rules_done), Ordering::Relaxed)
                != u64::from(progress.rules_done)
        {
            tracing::info!(
                phase = ?progress.phase,
                done = progress.rules_done,
                total = progress.rules_total,
                bytes = progress.bytes_found,
                files = progress.files_found,
                "scan"
            );
        }
    };

    let report = match engine.scan(&run_id, &progress, &cancel) {
        Ok(report) => report,
        Err(error) => {
            eprintln!("scan failed: {error}");
            return 1;
        }
    };

    print_scan_summary(&report);
    match json_path {
        Some(path) => {
            if let Err(error) = write_report(&path, &report) {
                eprintln!("cannot write report to {path}: {error}");
                return 1;
            }
            println!("report written to {path}");
        }
        None => match serde_json::to_string_pretty(&report) {
            Ok(json) => {
                println!("--- json report ---");
                println!("{json}");
            }
            Err(error) => {
                eprintln!("cannot serialize report: {error}");
                return 1;
            }
        },
    }
    0
}

fn cmd_clean(args: &[String]) -> i32 {
    let mut rules_arg: Option<String> = None;
    let mut confirmed = false;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--rules" => {
                index += 1;
                match args.get(index) {
                    Some(value) => rules_arg = Some(value.clone()),
                    None => {
                        eprintln!("--rules requires a comma-separated rule id list");
                        return 2;
                    }
                }
            }
            "--yes" => confirmed = true,
            other => {
                eprintln!("unknown clean argument `{other}`");
                return 2;
            }
        }
        index += 1;
    }

    let Some(rules_arg) = rules_arg else {
        eprintln!("refusing to clean: --rules is required");
        return 2;
    };
    let rule_ids = parse_rules(&rules_arg);
    if rule_ids.is_empty() {
        eprintln!("refusing to clean: the rule selection is empty");
        return 2;
    }
    if !confirmed {
        eprintln!(
            "refusing to clean {} rule(s) without --yes (this deletes files irreversibly)",
            rule_ids.len()
        );
        return 2;
    }

    let engine = match Engine::load_builtin() {
        Ok(engine) => engine,
        Err(error) => {
            eprintln!("cannot load ruleset: {error}");
            return 1;
        }
    };
    let cancel = AtomicBool::new(false);
    let scan_run_id = run_id("scan");
    let scan_progress = |progress: ScanProgress| {
        if progress.phase == ScanPhase::Finalizing {
            tracing::info!(
                bytes = progress.bytes_found,
                files = progress.files_found,
                "scan before clean finished"
            );
        }
    };
    let report = match engine.scan(&scan_run_id, &scan_progress, &cancel) {
        Ok(report) => report,
        Err(error) => {
            eprintln!("pre-clean scan failed: {error}");
            return 1;
        }
    };

    let run_id = run_id("clean");
    let clean_progress = |progress: CleanProgress| {
        if progress.phase != CleanPhase::Cleaning || progress.removed_files.is_multiple_of(128) {
            tracing::info!(
                phase = ?progress.phase,
                done = progress.rules_done,
                total = progress.rules_total,
                removed = progress.removed_files,
                freed = progress.freed_bytes,
                "clean"
            );
        }
    };
    let cleaned = match engine.clean(&run_id, &report, &rule_ids, &clean_progress, &cancel) {
        Ok(cleaned) => cleaned,
        Err(error) => {
            eprintln!("clean failed: {error}");
            return 1;
        }
    };
    print_clean_summary(&cleaned, &rule_ids);
    0
}

fn parse_rules(value: &str) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for part in value.split(',') {
        let id = part.trim();
        if !id.is_empty() && !ids.iter().any(|existing| existing == id) {
            ids.push(id.to_string());
        }
    }
    ids
}

fn run_id(kind: &str) -> String {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or(0);
    format!("{kind}-{millis}")
}

fn write_report(path: &str, report: &ScanReport) -> Result<(), Box<dyn std::error::Error>> {
    let json = serde_json::to_vec_pretty(report)?;
    std::fs::write(path, json)?;
    Ok(())
}

fn print_scan_summary(report: &ScanReport) {
    let totals = &report.totals;
    let errors = report
        .rules
        .iter()
        .filter(|rule| rule.state == RuleState::Error)
        .count();
    println!("=== scan {} ===", report.run_id);
    println!(
        "rules: {} (hit {}, unscanned {}, absent {}, error {}, empty {})",
        totals.rule_count,
        totals.hit_rules,
        totals.unscanned_rules,
        totals.absent_rules,
        errors,
        totals.rule_count as usize
            - totals.hit_rules as usize
            - totals.unscanned_rules as usize
            - totals.absent_rules as usize
            - errors
    );
    println!(
        "reclaimable: {} in {} files, {} dirs ({} empty dirs)",
        fmt_bytes(totals.bytes),
        totals.files,
        totals.dirs,
        totals.empty_dirs
    );
    println!(
        "skipped: protected={} reparse/cloud={} denied={}",
        totals.protected_skipped, totals.reparse_skipped, totals.denied
    );
    println!(
        "elevated: {} | duration: {} ms | cancelled: {}",
        report.elevated, report.duration_ms, report.cancelled
    );
    if !report.warnings.is_empty() {
        println!("warnings: {}", report.warnings.len());
        for warning in report.warnings.iter().take(10) {
            println!(
                "  [{}] {} ({})",
                warning.code,
                warning.detail,
                warning.rule_ids.join(", ")
            );
        }
    }
    let mut hits: Vec<_> = report
        .rules
        .iter()
        .filter(|rule| rule.bytes > 0 || rule.files > 0)
        .collect();
    hits.sort_by_key(|rule| std::cmp::Reverse(rule.bytes));
    if !hits.is_empty() {
        println!("top rules:");
        for rule in hits.iter().take(10) {
            println!(
                "  {:<24} {} in {} files ({})",
                rule.rule_id,
                fmt_bytes(rule.bytes),
                rule.files,
                state_label(rule.state)
            );
        }
    }
}

fn print_clean_summary(report: &CleanReport, requested: &[String]) {
    let totals = &report.totals;
    println!("=== clean {} ===", report.run_id);
    println!(
        "selected: {} rules, {} in {} files",
        requested.len(),
        fmt_bytes(totals.selected_bytes),
        totals.selected_files
    );
    println!(
        "removed: {} files, {} dirs, {} freed | failed: {} | skipped: {}",
        totals.removed_files,
        totals.removed_dirs,
        fmt_bytes(totals.freed_bytes),
        totals.failed,
        totals.skipped
    );
    println!(
        "elevated: {} | duration: {} ms | cancelled: {}",
        report.elevated, report.duration_ms, report.cancelled
    );
    for rule in &report.rules {
        if rule.removed_files == 0
            && rule.removed_dirs == 0
            && rule.failed == 0
            && rule.skipped == 0
        {
            continue;
        }
        println!(
            "  {:<24} removed {} files / {} dirs, freed {}, failed {}, skipped {}",
            rule.rule_id,
            rule.removed_files,
            rule.removed_dirs,
            fmt_bytes(rule.freed_bytes),
            rule.failed,
            rule.skipped
        );
    }
    if !report.skips.is_empty() {
        println!("skip reasons:");
        for skip in &report.skips {
            println!(
                "  {:<18} count={} bytes={}",
                skip.code.as_str(),
                skip.count,
                fmt_bytes(skip.bytes)
            );
        }
    }
    if !report.samples.is_empty() {
        println!("samples:");
        for sample in report.samples.iter().take(20) {
            match &sample.detail {
                Some(detail) => {
                    println!("  [{}] {} ({})", sample.code.as_str(), sample.path, detail)
                }
                None => println!("  [{}] {}", sample.code.as_str(), sample.path),
            }
        }
    }
}

fn fmt_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut value = bytes as f64;
    let mut unit = 0usize;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

fn state_label(state: RuleState) -> &'static str {
    match state {
        RuleState::Hit => "hit",
        RuleState::Empty => "empty",
        RuleState::Unscanned => "unscanned",
        RuleState::Absent => "absent",
        RuleState::Error => "error",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_rules_trims_deduplicates_and_drops_empties() {
        assert_eq!(
            parse_rules("SYS-TEMP-USER, BR-CHROME-CACHE, SYS-TEMP-USER,"),
            vec!["SYS-TEMP-USER".to_string(), "BR-CHROME-CACHE".to_string()]
        );
        assert!(parse_rules("  ,  ").is_empty());
        assert!(parse_rules("").is_empty());
    }

    #[test]
    fn byte_formatting_is_human_readable() {
        assert_eq!(fmt_bytes(0), "0 B");
        assert_eq!(fmt_bytes(1023), "1023 B");
        assert_eq!(fmt_bytes(1024), "1.0 KiB");
        assert_eq!(fmt_bytes(1536 * 1024), "1.5 MiB");
        assert_eq!(fmt_bytes(2 * 1024 * 1024 * 1024), "2.0 GiB");
    }

    #[test]
    fn run_id_is_prefixed() {
        let id = run_id("scan");
        assert!(id.starts_with("scan-"));
        assert!(id.len() > "scan-".len());
    }
}
