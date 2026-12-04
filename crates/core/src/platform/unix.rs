//! Unix platform implementation.
//!
//! This exists so the engine, the CLI, and the whole test suite run on Linux.
//! It intentionally reports no volumes and no allocation-size support: the
//! product targets Windows and the real measurements only happen there.

use std::io;
use std::path::{Path, PathBuf};

use crate::model::{SkipCode, VolumeInfo};

use super::Platform;

#[derive(Debug, Clone, Copy, Default)]
pub struct UnixPlatform;

impl Platform for UnixPlatform {
    fn volumes(&self) -> Vec<VolumeInfo> {
        Vec::new()
    }

    fn is_elevated(&self) -> bool {
        false
    }

    fn process_running(&self, names: &[String]) -> Option<String> {
        let entries = std::fs::read_dir("/proc").ok()?;
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(pid) = name
                .to_str()
                .filter(|pid| pid.bytes().all(|b| b.is_ascii_digit()))
            else {
                continue;
            };
            let Ok(comm) = std::fs::read_to_string(format!("/proc/{pid}/comm")) else {
                continue;
            };
            let comm = comm.trim();
            if let Some(matched) = names
                .iter()
                .find(|wanted| wanted.eq_ignore_ascii_case(comm))
            {
                return Some(matched.clone());
            }
        }
        None
    }

    fn known_folders(&self) -> Vec<PathBuf> {
        let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
            return Vec::new();
        };
        ["Documents", "Desktop"]
            .iter()
            .map(|name| home.join(name))
            .filter(|path| path.is_dir())
            .collect()
    }

    fn steam_libraries(&self) -> Vec<PathBuf> {
        Vec::new()
    }

    fn allocation_size(&self, _path: &Path, _meta: &std::fs::Metadata) -> Option<u64> {
        None
    }

    fn delete_file(&self, path: &Path) -> io::Result<()> {
        std::fs::remove_file(path)
    }

    fn remove_dir(&self, path: &Path) -> io::Result<()> {
        std::fs::remove_dir(path)
    }

    fn metadata_skip_code(&self, meta: &std::fs::Metadata) -> Option<SkipCode> {
        if meta.file_type().is_symlink() {
            Some(SkipCode::ReparsePoint)
        } else {
            None
        }
    }
}
