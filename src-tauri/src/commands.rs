//! IPC command surface.
//!
//! Every command returns `Result<T, AppError>` so the UI can localize failures
//! by `code`. Commands never accept paths: cleanup is addressed by rule id and
//! the engine re-resolves every path from the catalogue.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::Ordering;
use std::sync::Arc;

use serde::Serialize;
use space_sweeper_core::{
    AppContext, AppError, CleanProgress, CleanStarted, RuleScan, ScanHistoryEntry, ScanProgress,
    ScanReport, ScanStarted, Settings,
};
use tauri::{AppHandle, Emitter, Manager};
use uuid::Uuid;

use crate::history;
use crate::platform;
use crate::settings as settings_store;
use crate::AppState;

fn lock<T>(mutex: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn try_begin(state: &AppState) -> Result<(), AppError> {
    state
        .busy
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .map(|_| ())
        .map_err(|_| AppError::new("busy", "another scan or cleanup task is already running"))
}

fn emit_progress<S: Serialize + Clone>(app: &AppHandle, event: &str, payload: S) {
    if let Err(error) = app.emit(event, payload) {
        tracing::warn!(event, %error, "failed to emit progress event");
    }
}

fn emit_task_error(app: &AppHandle, event: &str, error: &AppError) {
    tracing::warn!(event, code = %error.code, message = %error.message, "task failed");
    if let Err(emit_error) = app.emit(event, error) {
        tracing::warn!(event, %emit_error, "failed to emit error event");
    }
}

fn panic_message(payload: Box<dyn std::any::Any + Send>) -> String {
    if let Some(message) = payload.downcast_ref::<&str>() {
        (*message).to_string()
    } else if let Some(message) = payload.downcast_ref::<String>() {
        message.clone()
    } else {
        "unknown panic payload".to_string()
    }
}

fn finish_scan(state: &AppState) {
    state.scan_cancel.store(false, Ordering::Release);
    *lock(&state.current_scan_run) = None;
    state.busy.store(false, Ordering::Release);
}

fn finish_clean(state: &AppState) {
    state.clean_cancel.store(false, Ordering::Release);
    *lock(&state.current_clean_run) = None;
    state.busy.store(false, Ordering::Release);
}

#[tauri::command]
pub fn scan_start(app: AppHandle) -> Result<ScanStarted, AppError> {
    let state = app.state::<AppState>();
    try_begin(&state)?;

    let run_id = Uuid::new_v4().to_string();
    state.scan_cancel.store(false, Ordering::Release);
    *lock(&state.current_scan_run) = Some(run_id.clone());

    let engine = Arc::clone(&state.engine);
    let cancel = Arc::clone(&state.scan_cancel);
    let progress_app = app.clone();
    let task_run = run_id.clone();
    let worker_app = app.clone();

    let spawn_result = std::thread::Builder::new()
        .name("sweeper-scan".into())
        .spawn(move || {
            let progress = move |progress: ScanProgress| {
                emit_progress(&progress_app, "scan-progress", &progress);
            };
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                engine.scan(&task_run, &progress, &cancel)
            }));

            let state = worker_app.state::<AppState>();
            match outcome {
                Ok(Ok(report)) => {
                    tracing::info!(
                        run_id = %report.run_id,
                        bytes = report.totals.bytes,
                        files = report.totals.files,
                        cancelled = report.cancelled,
                        duration_ms = report.duration_ms,
                        "scan finished"
                    );
                    let keep_history = lock(&state.settings).keep_history;
                    *lock(&state.last_report) = Some(report.clone());
                    if keep_history && !report.cancelled {
                        history::record(&state.paths.history_dir, &report);
                    }
                    finish_scan(&state);
                    if let Err(error) = worker_app.emit("scan-done", &report) {
                        tracing::warn!(%error, "failed to emit scan-done");
                    }
                }
                Ok(Err(error)) => {
                    finish_scan(&state);
                    emit_task_error(&worker_app, "scan-error", &error);
                }
                Err(payload) => {
                    finish_scan(&state);
                    let error = AppError::new(
                        "internal",
                        format!("scan worker panicked: {}", panic_message(payload)),
                    );
                    emit_task_error(&worker_app, "scan-error", &error);
                }
            }
        });

    if let Err(error) = spawn_result {
        finish_scan(&state);
        return Err(AppError::io("spawn scan worker", &error));
    }

    Ok(ScanStarted { run_id })
}

#[tauri::command]
pub fn scan_cancel(run_id: String, app: AppHandle) -> Result<(), AppError> {
    let state = app.state::<AppState>();
    let active = lock(&state.current_scan_run).as_deref() == Some(run_id.as_str());
    if active {
        state.scan_cancel.store(true, Ordering::Release);
        tracing::info!(%run_id, "scan cancellation requested");
    } else {
        tracing::debug!(%run_id, "ignoring scan_cancel for a run that is not active");
    }
    Ok(())
}

struct CleanSelection {
    report: ScanReport,
    rule_ids: Vec<String>,
    bytes: u64,
    files: u64,
}

fn prepare_clean(state: &AppState, requested: Vec<String>) -> Result<CleanSelection, AppError> {
    if requested.is_empty() {
        return Err(AppError::new(
            "no_selection",
            "clean_start requires at least one rule id",
        ));
    }

    let report = lock(&state.last_report)
        .clone()
        .ok_or_else(|| AppError::new("no_scan", "run a scan before cleaning"))?;

    // Deduplicate while preserving request order so a duplicated id cannot be
    // counted twice in `CleanStarted`.
    let mut seen = HashSet::new();
    let rule_ids: Vec<String> = requested
        .into_iter()
        .filter(|rule_id| seen.insert(rule_id.clone()))
        .collect();

    let scans: HashMap<&str, &RuleScan> = report
        .rules
        .iter()
        .map(|rule| (rule.rule_id.as_str(), rule))
        .collect();
    let ruleset = state.engine.rules();

    let missing: Vec<&str> = rule_ids
        .iter()
        .filter(|rule_id| {
            ruleset.get(rule_id.as_str()).is_none() || !scans.contains_key(rule_id.as_str())
        })
        .map(String::as_str)
        .collect();
    if !missing.is_empty() {
        return Err(AppError::new(
            "unknown_rule",
            format!(
                "rule ids are not part of the last scan: {}",
                missing.join(", ")
            ),
        ));
    }

    let bytes: u64 = rule_ids
        .iter()
        .map(|rule_id| scans[rule_id.as_str()].bytes)
        .sum();
    let files: u64 = rule_ids
        .iter()
        .map(|rule_id| scans[rule_id.as_str()].files)
        .sum();

    Ok(CleanSelection {
        report,
        rule_ids,
        bytes,
        files,
    })
}

#[tauri::command]
pub fn clean_start(rule_ids: Vec<String>, app: AppHandle) -> Result<CleanStarted, AppError> {
    let state = app.state::<AppState>();
    try_begin(&state)?;

    let selection = match prepare_clean(&state, rule_ids) {
        Ok(selection) => selection,
        Err(error) => {
            state.busy.store(false, Ordering::Release);
            return Err(error);
        }
    };

    let run_id = Uuid::new_v4().to_string();
    state.clean_cancel.store(false, Ordering::Release);
    *lock(&state.current_clean_run) = Some(run_id.clone());

    let started = CleanStarted {
        run_id: run_id.clone(),
        rule_ids: selection.rule_ids.clone(),
        bytes: selection.bytes,
        files: selection.files,
    };

    let engine = Arc::clone(&state.engine);
    let cancel = Arc::clone(&state.clean_cancel);
    let progress_app = app.clone();
    let task_run = run_id.clone();
    let worker_app = app.clone();

    let spawn_result = std::thread::Builder::new()
        .name("sweeper-clean".into())
        .spawn(move || {
            let progress = move |progress: CleanProgress| {
                emit_progress(&progress_app, "clean-progress", &progress);
            };
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                engine.clean(
                    &task_run,
                    &selection.report,
                    &selection.rule_ids,
                    &progress,
                    &cancel,
                )
            }));

            let state = worker_app.state::<AppState>();
            match outcome {
                Ok(Ok(report)) => {
                    tracing::info!(
                        run_id = %report.run_id,
                        freed_bytes = report.totals.freed_bytes,
                        removed_files = report.totals.removed_files,
                        cancelled = report.cancelled,
                        "cleanup finished"
                    );
                    finish_clean(&state);
                    if let Err(error) = worker_app.emit("clean-done", &report) {
                        tracing::warn!(%error, "failed to emit clean-done");
                    }
                }
                Ok(Err(error)) => {
                    finish_clean(&state);
                    emit_task_error(&worker_app, "clean-error", &error);
                }
                Err(payload) => {
                    finish_clean(&state);
                    let error = AppError::new(
                        "internal",
                        format!("clean worker panicked: {}", panic_message(payload)),
                    );
                    emit_task_error(&worker_app, "clean-error", &error);
                }
            }
        });

    if let Err(error) = spawn_result {
        finish_clean(&state);
        return Err(AppError::io("spawn clean worker", &error));
    }

    Ok(started)
}

#[tauri::command]
pub fn clean_cancel(run_id: String, app: AppHandle) -> Result<(), AppError> {
    let state = app.state::<AppState>();
    let active = lock(&state.current_clean_run).as_deref() == Some(run_id.as_str());
    if active {
        state.clean_cancel.store(true, Ordering::Release);
        tracing::info!(%run_id, "cleanup cancellation requested");
    } else {
        tracing::debug!(%run_id, "ignoring clean_cancel for a run that is not active");
    }
    Ok(())
}

#[tauri::command]
pub fn get_app_context(app: AppHandle) -> Result<AppContext, AppError> {
    let state = app.state::<AppState>();
    let settings = lock(&state.settings).clone();
    let rules = state.engine.rules();

    Ok(AppContext {
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        ruleset_version: rules.version(),
        rule_count: u32::try_from(rules.len()).unwrap_or(u32::MAX),
        elevated: state.engine.elevated(),
        platform: platform::PLATFORM.to_string(),
        volumes: state.engine.volumes(),
        logs_dir: state.paths.logs_dir.to_string_lossy().into_owned(),
        data_dir: state.paths.data_dir.to_string_lossy().into_owned(),
        settings,
        installed: state.installed,
    })
}

#[tauri::command]
pub fn get_settings(app: AppHandle) -> Result<Settings, AppError> {
    let state = app.state::<AppState>();
    let settings = lock(&state.settings).clone();
    Ok(settings)
}

#[tauri::command]
pub fn set_settings(settings: Settings, app: AppHandle) -> Result<Settings, AppError> {
    settings_store::validate(&settings)?;

    let state = app.state::<AppState>();
    settings_store::save(&state.paths.data_dir, &settings)?;
    *lock(&state.settings) = settings.clone();

    tracing::info!(
        language = %settings.language,
        theme = %settings.theme,
        keep_history = settings.keep_history,
        show_skipped = settings.show_skipped,
        "settings updated"
    );
    Ok(settings)
}

/// Open only the app's own log directory. This command takes no path argument;
/// the frontend cannot ask the shell to launch Explorer anywhere else.
#[tauri::command]
pub fn open_logs_dir(app: AppHandle) -> Result<(), AppError> {
    let state = app.state::<AppState>();
    std::fs::create_dir_all(&state.paths.logs_dir).map_err(|error| {
        AppError::io(
            format!("create directory {}", state.paths.logs_dir.display()),
            &error,
        )
    })?;
    platform::open_directory(&state.paths.logs_dir)
}

#[tauri::command]
pub fn relaunch_elevated(app: AppHandle) -> Result<(), AppError> {
    tracing::info!("elevated relaunch requested by the user");
    platform::relaunch_elevated()?;

    // The elevated instance owns the UI from here; this process must exit so
    // the user does not end up with two windows.
    app.exit(0);
    std::process::exit(0);
}

#[tauri::command]
pub fn get_scan_history(
    limit: Option<usize>,
    app: AppHandle,
) -> Result<Vec<ScanHistoryEntry>, AppError> {
    let state = app.state::<AppState>();
    let limit = limit.unwrap_or(30).clamp(1, 100);
    Ok(history::recent(&state.paths.history_dir, limit))
}

/// v1 frontend alias for history without an explicit limit.
#[tauri::command]
pub fn scan_history(app: AppHandle) -> Result<Vec<ScanHistoryEntry>, AppError> {
    let state = app.state::<AppState>();
    Ok(history::recent(&state.paths.history_dir, 30))
}
