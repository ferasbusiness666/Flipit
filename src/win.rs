//! Small Windows shell helpers.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW, SW_SHOWNORMAL};

/// AppUserModelID for toasts; `menu::register` gives it a display name and icon.
pub const APP_ID: &str = "Flipit";
/// Window and toast icon. The exe icon is embedded separately by build.rs.
pub const ICON_PNG: &[u8] = include_bytes!("../assets/flipit.png");

/// NUL-terminated UTF-16 for Win32 calls.
pub fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain(Some(0)).collect()
}

pub fn toast(title: &str, body: &str) {
    let mut toast = tauri_winrt_notification::Toast::new(APP_ID).title(title);
    if !body.is_empty() {
        toast = toast.text1(body);
    }
    let _ = toast.show(); // nowhere left to report a failed notification
}

/// Moves files to the Recycle Bin in one shell call. Paths must be absolute.
/// Asks before deleting anything permanently (e.g. on drives without a Recycle Bin).
pub fn recycle(paths: &[PathBuf]) -> bool {
    if paths.is_empty() {
        return true;
    }
    // pFrom is a list of NUL-terminated paths ended by an extra NUL.
    let mut from: Vec<u16> = paths.iter().flat_map(wide).collect();
    from.push(0);
    let mut op = SHFILEOPSTRUCTW {
        hwnd: null_mut(),
        wFunc: FO_DELETE,
        pFrom: from.as_ptr(),
        pTo: null(),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI | FOF_WANTNUKEWARNING) as u16,
        fAnyOperationsAborted: 0,
        hNameMappings: null_mut(),
        lpszProgressTitle: null(),
    };
    unsafe { SHFileOperationW(&mut op) == 0 && op.fAnyOperationsAborted == 0 }
}

pub fn open_url(url: &str) {
    unsafe { ShellExecuteW(null_mut(), wide("open").as_ptr(), wide(url).as_ptr(), null(), null(), SW_SHOWNORMAL) };
}

pub fn error_box(text: &str) {
    unsafe { MessageBoxW(null_mut(), wide(text).as_ptr(), wide("Flipit").as_ptr(), MB_ICONERROR) };
}

/// Lets `println!` reach the terminal that started us (we're a GUI-subsystem exe).
pub fn attach_console() {
    unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
}
