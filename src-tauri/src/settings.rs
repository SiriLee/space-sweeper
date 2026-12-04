//! `%APPDATA%\SpaceSweeper\settings.json` persistence.
//!
//! Writes are atomic: a sibling temporary file is flushed to disk, then renamed
//! over the target. Reads fall back to defaults instead of blocking startup.

use std::io::Write;
use std::path::Path;

use space_sweeper_core::{AppError, AppResult, Settings};

pub const LANGUAGES: [&str; 3] = ["system", "zh-CN", "en-US"];
pub const THEMES: [&str; 3] = ["system", "light", "dark"];

pub fn load(data_dir: &Path) -> Settings {
    let path = data_dir.join("settings.json");
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Settings::default();
        }
        Err(error) => {
            tracing::warn!(
                path = %path.display(),
                %error,
                "cannot read settings; using defaults"
            );
            return Settings::default();
        }
    };

    let settings: Settings = match serde_json::from_str(&text) {
        Ok(settings) => settings,
        Err(error) => {
            tracing::warn!(
                path = %path.display(),
                %error,
                "invalid settings JSON; using defaults"
            );
            return Settings::default();
        }
    };

    if let Err(error) = validate(&settings) {
        tracing::warn!(
            path = %path.display(),
            %error,
            "invalid settings values; using defaults"
        );
        return Settings::default();
    }

    settings
}

pub fn validate(settings: &Settings) -> AppResult<()> {
    if !LANGUAGES.contains(&settings.language.as_str()) {
        return Err(AppError::new(
            "settings_invalid",
            format!("unsupported language `{}`", settings.language),
        ));
    }
    if !THEMES.contains(&settings.theme.as_str()) {
        return Err(AppError::new(
            "settings_invalid",
            format!("unsupported theme `{}`", settings.theme),
        ));
    }
    Ok(())
}

pub fn save(data_dir: &Path, settings: &Settings) -> AppResult<()> {
    validate(settings)?;

    let json = serde_json::to_vec_pretty(settings)
        .map_err(|error| AppError::internal(format!("serialize settings: {error}")))?;
    std::fs::create_dir_all(data_dir).map_err(|error| {
        AppError::io(format!("create directory {}", data_dir.display()), &error)
    })?;

    let final_path = data_dir.join("settings.json");
    let temp_path = data_dir.join(format!(
        "settings.json.tmp-{}-{}",
        std::process::id(),
        uuid::Uuid::new_v4()
    ));

    let write_result = (|| -> std::io::Result<()> {
        let mut file = std::fs::File::create(&temp_path)?;
        file.write_all(&json)?;
        file.sync_all()?;
        Ok(())
    })();
    if let Err(error) = write_result {
        let _ = std::fs::remove_file(&temp_path);
        return Err(AppError::io("write temporary settings file", &error));
    }

    // `std::fs::rename` replaces the destination atomically on Windows
    // (MoveFileExW with MOVEFILE_REPLACE_EXISTING).
    if let Err(error) = std::fs::rename(&temp_path, &final_path) {
        let _ = std::fs::remove_file(&temp_path);
        return Err(AppError::io("replace settings.json", &error));
    }

    Ok(())
}
