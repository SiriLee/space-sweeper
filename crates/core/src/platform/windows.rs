//! Windows platform implementation.
//!
//! Every `unsafe` block here is a thin, commented wrapper around one Win32
//! call. The rest of the crate never touches raw handles or UTF-16 buffers.

use std::ffi::c_void;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};

use windows_sys::Win32::Foundation::{CloseHandle, SetLastError, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Security::{
    GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
};
use windows_sys::Win32::Storage::FileSystem::{
    DeleteFileW, GetCompressedFileSizeW, GetDiskFreeSpaceExW, GetDriveTypeW,
    GetLogicalDriveStringsW, GetVolumeInformationW, RemoveDirectoryW,
    FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS, FILE_ATTRIBUTE_REPARSE_POINT,
};
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows_sys::Win32::System::WindowsProgramming::{DRIVE_FIXED, DRIVE_REMOTE, DRIVE_REMOVABLE};
use windows_sys::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_Documents, SHGetKnownFolderPath};

use crate::model::{SkipCode, VolumeInfo};

use super::{native_separators, parse_library_folders_vdf, path_key, to_long_path, Platform};

#[derive(Debug, Clone, Copy, Default)]
pub struct WindowsPlatform;

impl Platform for WindowsPlatform {
    fn volumes(&self) -> Vec<VolumeInfo> {
        let mut volumes = Vec::new();
        let system_drive = std::env::var("SystemDrive")
            .unwrap_or_default()
            .to_ascii_lowercase();

        // First call asks for the required buffer length (including the final
        // double NUL). A zero result means "no drives".
        let needed = unsafe { GetLogicalDriveStringsW(0, std::ptr::null_mut()) };
        if needed == 0 {
            return volumes;
        }
        let mut buffer = vec![0u16; needed as usize + 1];
        let written = unsafe { GetLogicalDriveStringsW(buffer.len() as u32, buffer.as_mut_ptr()) };
        if written == 0 {
            return volumes;
        }

        let mut start = 0usize;
        while start < buffer.len() {
            let Some(relative_end) = buffer[start..].iter().position(|&unit| unit == 0) else {
                break;
            };
            let end = start + relative_end;
            if end == start {
                break;
            }
            let mount_point = String::from_utf16_lossy(&buffer[start..end]);
            start = end + 1;

            let root: Vec<u16> = mount_point
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            let drive_type = unsafe { GetDriveTypeW(root.as_ptr()) };
            let kind = match drive_type {
                DRIVE_FIXED => "fixed",
                DRIVE_REMOVABLE => "removable",
                DRIVE_REMOTE => "network",
                _ => "unknown",
            };

            let mut free_bytes_available = 0u64;
            let mut total_bytes = 0u64;
            let mut free_bytes = 0u64;
            let space_ok = unsafe {
                GetDiskFreeSpaceExW(
                    root.as_ptr(),
                    &mut free_bytes_available,
                    &mut total_bytes,
                    &mut free_bytes,
                )
            } != 0;

            let mut label_buffer = [0u16; 128];
            let label_ok = unsafe {
                GetVolumeInformationW(
                    root.as_ptr(),
                    label_buffer.as_mut_ptr(),
                    label_buffer.len() as u32,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    0,
                )
            } != 0;
            let label = if label_ok {
                let end = label_buffer
                    .iter()
                    .position(|&unit| unit == 0)
                    .unwrap_or(label_buffer.len());
                let text = String::from_utf16_lossy(&label_buffer[..end]);
                if text.is_empty() {
                    None
                } else {
                    Some(text)
                }
            } else {
                None
            };

            let id = mount_point.trim_end_matches('\\').to_string();
            volumes.push(VolumeInfo {
                is_system: !system_drive.is_empty() && id.to_ascii_lowercase() == system_drive,
                id,
                label,
                mount_point,
                total_bytes: if space_ok { total_bytes } else { 0 },
                free_bytes: if space_ok { free_bytes } else { 0 },
                kind: kind.to_string(),
            });
        }
        volumes
    }

    fn is_elevated(&self) -> bool {
        unsafe {
            let mut token = std::ptr::null_mut();
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
                return false;
            }
            let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
            let mut returned = 0u32;
            let ok = GetTokenInformation(
                token,
                TokenElevation,
                &mut elevation as *mut _ as *mut c_void,
                std::mem::size_of::<TOKEN_ELEVATION>() as u32,
                &mut returned,
            );
            CloseHandle(token);
            ok != 0 && elevation.TokenIsElevated != 0
        }
    }

    fn process_running(&self, names: &[String]) -> Option<String> {
        if names.is_empty() {
            return None;
        }
        unsafe {
            let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snapshot == INVALID_HANDLE_VALUE || snapshot.is_null() {
                return None;
            }
            let mut entry: PROCESSENTRY32W = std::mem::zeroed();
            entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            let mut has_entry = Process32FirstW(snapshot, &mut entry);
            while has_entry != 0 {
                let end = entry
                    .szExeFile
                    .iter()
                    .position(|&unit| unit == 0)
                    .unwrap_or(entry.szExeFile.len());
                let name = String::from_utf16_lossy(&entry.szExeFile[..end]);
                if names
                    .iter()
                    .any(|wanted| wanted.eq_ignore_ascii_case(&name))
                {
                    CloseHandle(snapshot);
                    return Some(name);
                }
                has_entry = Process32NextW(snapshot, &mut entry);
            }
            CloseHandle(snapshot);
            None
        }
    }

    fn known_folders(&self) -> Vec<PathBuf> {
        let mut folders = Vec::new();
        for folder_id in [&FOLDERID_Documents, &FOLDERID_Desktop] {
            let mut raw: *mut u16 = std::ptr::null_mut();
            // SHGetKnownFolderPath handles redirected folders (OneDrive etc.);
            // never build these paths from environment strings.
            let hresult =
                unsafe { SHGetKnownFolderPath(folder_id, 0, std::ptr::null_mut(), &mut raw) };
            if hresult != 0 || raw.is_null() {
                continue;
            }
            let mut length = 0usize;
            // Bounded scan: known-folder paths are far shorter than this cap.
            while length < 32_768 && unsafe { *raw.add(length) } != 0 {
                length += 1;
            }
            let text = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(raw, length) });
            unsafe { CoTaskMemFree(raw as *const c_void) };
            folders.push(PathBuf::from(text));
        }
        folders.sort_by_key(|path| path_key(path));
        folders.dedup_by_key(|path| path_key(path));
        folders
    }

    fn steam_libraries(&self) -> Vec<PathBuf> {
        use winreg::enums::HKEY_CURRENT_USER;
        use winreg::RegKey;

        let mut libraries = Vec::new();
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let steam_path: Option<String> = hkcu
            .open_subkey("Software\\Valve\\Steam")
            .ok()
            .and_then(|key| key.get_value("SteamPath").ok());
        let Some(steam_path) = steam_path else {
            return libraries;
        };
        let steam_root = PathBuf::from(native_separators(&steam_path));
        if steam_root.is_dir() {
            libraries.push(steam_root.clone());
        }
        let vdf_path = steam_root.join("steamapps").join("libraryfolders.vdf");
        if let Ok(contents) = std::fs::read_to_string(&vdf_path) {
            for path in parse_library_folders_vdf(&contents) {
                libraries.push(path);
            }
        }
        libraries.sort_by_key(|path| path_key(path));
        libraries.dedup_by_key(|path| path_key(path));
        libraries.into_iter().filter(|path| path.is_dir()).collect()
    }

    fn allocation_size(&self, path: &Path, _meta: &std::fs::Metadata) -> Option<u64> {
        let long = to_long_path(path);
        let wide: Vec<u16> = long
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let mut high = 0u32;
        unsafe {
            SetLastError(0);
            let low = GetCompressedFileSizeW(wide.as_ptr(), &mut high);
            if low == u32::MAX {
                // INVALID_FILE_SIZE with NO_ERROR still means the real low word
                // is 0xFFFFFFFF, so only treat it as failure on a real error.
                let error = io::Error::last_os_error();
                if error.raw_os_error().unwrap_or(0) != 0 {
                    return None;
                }
            }
            Some(((high as u64) << 32) | low as u64)
        }
    }

    fn supports_allocation(&self) -> bool {
        true
    }

    fn delete_file(&self, path: &Path) -> io::Result<()> {
        let long = to_long_path(path);
        let wide: Vec<u16> = long
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let ok = unsafe { DeleteFileW(wide.as_ptr()) };
        if ok == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }

    fn remove_dir(&self, path: &Path) -> io::Result<()> {
        let long = to_long_path(path);
        let wide: Vec<u16> = long
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let ok = unsafe { RemoveDirectoryW(wide.as_ptr()) };
        if ok == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }

    fn metadata_skip_code(&self, meta: &std::fs::Metadata) -> Option<SkipCode> {
        let attributes = meta.file_attributes();
        // Treat every "data may not be local" attribute conservatively. Some
        // providers use RECALL_ON_OPEN or OFFLINE without a cloud reparse tag;
        // deleting such a file could remove the only local handle to it.
        const RECALL_ON_OPEN: u32 = 0x0004_0000;
        const OFFLINE: u32 = 0x0000_1000;
        if attributes & (FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS | RECALL_ON_OPEN | OFFLINE) != 0 {
            Some(SkipCode::CloudPlaceholder)
        } else if attributes & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            Some(SkipCode::ReparsePoint)
        } else {
            None
        }
    }
}
