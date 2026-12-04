//! Windows integration points that Tauri core plugins deliberately do not
//! cover: opening our own log directory and requesting elevation.

use std::path::Path;

use space_sweeper_core::AppError;

pub const PLATFORM: &str = std::env::consts::OS;

/// Show a native fatal error. Used before the webview exists (for example when
/// the rule catalogue fails validation), so it cannot use an IPC dialog.
pub fn show_fatal(title: &str, message: &str) {
    tracing::error!(title, message, "fatal error");

    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};

        let text = wide_str(message);
        let caption = wide_str(title);
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            caption.as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }

    #[cfg(not(windows))]
    eprintln!("{title}: {message}");
}

/// Open exactly the directory the caller passes; the command layer always
/// passes `AppPaths.logs_dir`, never a path supplied by the UI.
pub fn open_directory(path: &Path) -> Result<(), AppError> {
    #[cfg(windows)]
    {
        std::process::Command::new("explorer.exe")
            .arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|error| AppError::io(format!("open directory {}", path.display()), &error))
    }

    #[cfg(not(windows))]
    {
        let _ = path;
        Err(AppError::new(
            "not_windows",
            "opening the log directory is only supported on Windows",
        ))
    }
}

/// Relaunch the current executable with the `runas` verb.
///
/// Only `current_exe()` is launched; the UI can never inject a path or an
/// arbitrary command line through this call. `--elevated` is a harmless marker
/// for logs and support.
pub fn relaunch_elevated() -> Result<(), AppError> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

        let executable = std::env::current_exe()
            .map_err(|error| AppError::io("resolve current executable", &error))?;
        let file = wide_os(executable.as_os_str());
        let verb = wide_str("runas");
        let parameters = wide_str("--elevated");

        let result = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                file.as_ptr(),
                parameters.as_ptr(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        };

        let code = result as isize;
        if code > 32 {
            tracing::info!(executable = %executable.display(), "elevated instance launched");
            Ok(())
        } else {
            Err(AppError::new(
                "elevate_failed",
                format!("ShellExecuteW(runas) failed with code {code}"),
            ))
        }
    }

    #[cfg(not(windows))]
    {
        Err(AppError::new(
            "not_windows",
            "elevation is only supported on Windows",
        ))
    }
}

/// Whether this process runs from the per-user installation recorded by the
/// NSIS uninstaller.
///
/// The updater installs wherever the installer resolves the target, and the
/// installer only has two inputs: `/D` (never passed by the updater) and the
/// `InstallLocation` registry anchor. A copy started from anywhere else — a
/// moved folder, a portable executable — would therefore update into the
/// default `%LOCALAPPDATA%` directory and leave a second installation behind.
/// Such copies must not offer in-app updates.
pub fn is_installed_copy() -> bool {
    #[cfg(windows)]
    {
        let Some(registered) = registered_install_dir() else {
            return false;
        };
        let Ok(executable) = std::env::current_exe() else {
            return false;
        };
        let Some(current) = executable.parent() else {
            return false;
        };
        normalize_path(registered.as_os_str()) == normalize_path(current.as_os_str())
    }

    #[cfg(not(windows))]
    {
        false
    }
}

/// Compare paths the way Windows does: case-insensitive, separator-agnostic,
/// without the `\\?\` prefix or a trailing separator.
#[cfg(windows)]
fn normalize_path(path: &std::ffi::OsStr) -> String {
    let mut text = path
        .to_string_lossy()
        .replace('/', "\\")
        .to_ascii_lowercase();
    if let Some(rest) = text.strip_prefix(r"\\?\") {
        text = rest.to_string();
    }
    while text.len() > 3 && text.ends_with('\\') {
        text.truncate(text.len() - 1);
    }
    text
}

/// Install directory written by the NSIS installer under
/// `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Space Sweeper`.
#[cfg(windows)]
fn registered_install_dir() -> Option<std::path::PathBuf> {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};

    let subkey = wide_str(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Space Sweeper");
    let value = wide_str("InstallLocation");
    let mut buffer = [0u16; 512];
    let mut bytes = std::mem::size_of_val(&buffer) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    // A missing key or a value that does not fit is treated as "not installed":
    // refusing updates is the safe outcome.
    if status != 0 {
        return None;
    }

    let units = (bytes as usize / 2).min(buffer.len());
    let end = buffer[..units]
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(units);
    let rendered = String::from_utf16_lossy(&buffer[..end]);
    let trimmed = rendered.trim().trim_matches('"').trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(std::path::PathBuf::from(trimmed))
    }
}

#[cfg(windows)]
fn wide_str(value: &str) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    std::ffi::OsStr::new(value)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

#[cfg(windows)]
fn wide_os(value: &std::ffi::OsStr) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    value.encode_wide().chain(std::iter::once(0)).collect()
}
