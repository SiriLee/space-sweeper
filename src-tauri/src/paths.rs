//! Application directories.
//!
//! Roaming data (`settings.json`) lives under `%APPDATA%`; logs and scan
//! history live under `%LOCALAPPDATA%` because they are machine-local. No user
//! name is hard-coded anywhere.

use std::path::{Path, PathBuf};

use space_sweeper_core::{AppError, AppResult};

/// Resolved on-disk locations returned to the UI through `AppContext`.
#[derive(Debug, Clone)]
pub struct AppPaths {
    pub data_dir: PathBuf,
    pub logs_dir: PathBuf,
    pub history_dir: PathBuf,
}

impl AppPaths {
    pub fn discover() -> AppResult<Self> {
        let roaming = env_dir("APPDATA")?;
        let local = env_dir("LOCALAPPDATA")?;

        let data_dir = roaming.join("SpaceSweeper");
        let local_root = local.join("SpaceSweeper");
        let logs_dir = local_root.join("logs");
        let history_dir = local_root.join("history");

        for directory in [&data_dir, &logs_dir, &history_dir] {
            create_dir(directory)?;
        }

        Ok(Self {
            data_dir,
            logs_dir,
            history_dir,
        })
    }
}

fn env_dir(name: &str) -> AppResult<PathBuf> {
    match std::env::var_os(name) {
        Some(value) if !value.is_empty() => Ok(PathBuf::from(value)),
        _ => Err(AppError::new(
            "paths_unavailable",
            format!("environment variable {name} is not set"),
        )),
    }
}

fn create_dir(path: &Path) -> AppResult<()> {
    std::fs::create_dir_all(path)
        .map_err(|error| AppError::io(format!("create directory {}", path.display()), &error))
}
