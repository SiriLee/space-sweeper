//! File logging with daily rotation.
//!
//! The file appender is synchronous on purpose: scan/clean progress is low
//! volume (one event per rule), and a panic hook must be able to flush its line
//! before a `panic = "abort"` release build terminates the process.

use std::path::Path;

use tracing_appender::rolling::{Builder, Rotation};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::EnvFilter;

const MAX_LOG_FILES: usize = 14;
const DEFAULT_FILTER: &str = "info,space_sweeper_lib=debug,space_sweeper_core=debug";

/// Install the global tracing subscriber.
pub fn init(logs_dir: &Path) {
    let file_appender = match Builder::new()
        .rotation(Rotation::DAILY)
        .filename_prefix("app")
        .filename_suffix("log")
        .max_log_files(MAX_LOG_FILES)
        .build(logs_dir)
    {
        Ok(appender) => appender,
        Err(error) => {
            eprintln!(
                "Space Sweeper: cannot open log directory {}: {error}",
                logs_dir.display()
            );
            return;
        }
    };

    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(DEFAULT_FILTER));
    let file_layer = tracing_subscriber::fmt::layer()
        .with_writer(file_appender)
        .with_ansi(false)
        .with_target(true);

    let registry = tracing_subscriber::registry().with(filter).with(file_layer);

    // Debug builds also mirror records to stderr so a console-launched build
    // is diagnosable without opening the log file.
    #[cfg(debug_assertions)]
    let registry = registry.with(
        tracing_subscriber::fmt::layer()
            .with_writer(std::io::stderr)
            .with_ansi(false),
    );

    if registry.try_init().is_err() {
        eprintln!("Space Sweeper: tracing subscriber was already initialized");
    }
}

/// Record panics in the log before delegating to the default hook.
pub fn install_panic_hook() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        tracing::error!(panic = %info, "application panicked");
        default_hook(info);
    }));
}
