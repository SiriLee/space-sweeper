//! Space Sweeper Tauri shell.
//!
//! Responsibilities: process lifetime, the IPC command surface, event
//! emission, elevation, settings/history persistence, and file logging. All
//! filesystem knowledge (which paths may be scanned or deleted) stays in
//! `space-sweeper-core`; the shell never accepts a path from the UI.

mod commands;
mod history;
mod logging;
mod paths;
mod platform;
mod settings;

use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use space_sweeper_core::{Engine, ScanReport, Settings};

use paths::AppPaths;

/// Shared shell state managed by Tauri.
pub struct AppState {
    /// Only one scan or clean task may run at a time.
    pub busy: AtomicBool,
    /// Last successful scan, used to validate cleanup selections by rule id.
    pub last_report: Mutex<Option<ScanReport>>,
    pub scan_cancel: Arc<AtomicBool>,
    pub clean_cancel: Arc<AtomicBool>,
    pub current_scan_run: Mutex<Option<String>>,
    pub current_clean_run: Mutex<Option<String>>,
    pub settings: Mutex<Settings>,
    pub paths: AppPaths,
    pub engine: Arc<Engine>,
    /// Whether this executable is the registered per-user installation.
    /// Copies started from elsewhere must not self-update.
    pub installed: bool,
}

pub fn run() {
    let paths = match AppPaths::discover() {
        Ok(paths) => paths,
        Err(error) => {
            eprintln!("Space Sweeper: {error}");
            platform::show_fatal(
                "Space Sweeper",
                &format!("Cannot determine the application data directories.\n\n{error}"),
            );
            std::process::exit(1);
        }
    };

    logging::init(&paths.logs_dir);
    logging::install_panic_hook();

    tracing::info!(
        version = env!("CARGO_PKG_VERSION"),
        data_dir = %paths.data_dir.display(),
        logs_dir = %paths.logs_dir.display(),
        history_dir = %paths.history_dir.display(),
        launched_with_elevated_marker = std::env::args().any(|arg| arg == "--elevated"),
        "starting Space Sweeper"
    );

    // A build that cannot validate its own rule catalogue must not start: an
    // empty or partially parsed catalogue would silently under-report.
    let engine = match Engine::load_builtin() {
        Ok(engine) => Arc::new(engine),
        Err(error) => {
            tracing::error!(
                code = %error.code,
                message = %error.message,
                "built-in ruleset failed validation"
            );
            platform::show_fatal(
                "Space Sweeper",
                &format!(
                    "The built-in rule catalogue failed validation, so Space Sweeper cannot start.\n\n{}: {}",
                    error.code, error.message
                ),
            );
            std::process::exit(1);
        }
    };

    let settings = settings::load(&paths.data_dir);
    let installed = platform::is_installed_copy();
    if installed {
        tracing::info!("running from the registered installation; in-app updates enabled");
    } else {
        tracing::warn!("running outside the registered installation; in-app updates are disabled");
    }
    tracing::info!(
        language = %settings.language,
        theme = %settings.theme,
        keep_history = settings.keep_history,
        show_skipped = settings.show_skipped,
        "settings loaded"
    );

    let state = AppState {
        busy: AtomicBool::new(false),
        last_report: Mutex::new(None),
        scan_cancel: Arc::new(AtomicBool::new(false)),
        clean_cancel: Arc::new(AtomicBool::new(false)),
        current_scan_run: Mutex::new(None),
        current_clean_run: Mutex::new(None),
        settings: Mutex::new(settings),
        paths,
        engine,
        installed,
    };

    let result = tauri::Builder::default()
        .manage(state)
        // In-app updates. The manifest URL is a GitHub Releases asset
        // (`latest.json`), never `api.github.com`: no token, no rate limit, and
        // nothing device-specific is sent. Signature verification is mandatory
        // and happens in the plugin before the installer is spawned.
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            commands::scan_start,
            commands::scan_cancel,
            commands::clean_start,
            commands::clean_cancel,
            commands::get_app_context,
            commands::get_settings,
            commands::set_settings,
            commands::open_logs_dir,
            commands::relaunch_elevated,
            commands::get_scan_history,
            commands::scan_history,
        ])
        .run(tauri::generate_context!());

    if let Err(error) = result {
        tracing::error!(error = %error, "tauri runtime exited with an error");
        platform::show_fatal(
            "Space Sweeper",
            &format!("Space Sweeper failed to start.\n\n{error}"),
        );
        std::process::exit(1);
    }
}
