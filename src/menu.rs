//! Classic right-click menu under HKCU (no admin rights):
//! `Software\Classes\SystemFileAssociations\.<ext>\shell\Flipit` with a cascading submenu.
//! On Windows 11 it appears under "Show more options".

use crate::config::Config;
use crate::convert::Format;
use crate::win::{APP_ID, ICON_PNG, wide};
use std::{fs, io};
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::ERROR_FILE_NOT_FOUND;
use windows_sys::Win32::System::Registry::*;

const ROOT: &str = r"Software\Classes\SystemFileAssociations";
/// Lets toasts show "Flipit" as their source without an installed package.
const AUMID_KEY: &str = r"Software\Classes\AppUserModelId\Flipit";
/// Explorer flag: draw a separator above this entry.
const SEPARATOR_BEFORE: u32 = 0x20;

fn extensions() -> Vec<&'static str> {
    let mut exts: Vec<_> = Format::ALL.iter().flat_map(|f| f.input_exts()).copied().collect();
    exts.sort();
    exts.dedup();
    exts
}

fn menu_key(ext: &str) -> String {
    format!(r"{ROOT}\.{ext}\shell\Flipit")
}

pub fn register(config: &Config) -> io::Result<()> {
    unregister()?; // start clean so removed formats disappear
    let exe = std::env::current_exe()?.display().to_string();
    for ext in extensions() {
        let base = menu_key(ext);
        set_str(&base, "MUIVerb", "Flipit")?;
        set_str(&base, "SubCommands", "")?; // "" = submenu entries live in the nested `shell` key
        set_str(&base, "Icon", &exe)?;
        set_str(&base, "MultiSelectModel", "Player")?;
        // Explorer sorts entries by key name, so number them to keep the configured order.
        // Same key name on every extension, so a mixed selection runs the same verb for all files.
        for (i, f) in config.menu.iter().enumerate() {
            if f.input_exts().contains(&ext) {
                continue;
            }
            let key = format!(r"{base}\shell\{i:02}-{}", f.id());
            verb(&key, &format!("to {}", f.label()), &format!(r#""{exe}" --to {} "%1""#, f.id()))?;
        }
        let key = format!(r"{base}\shell\99-more");
        verb(&key, "More options…", &format!(r#""{exe}" --more "%1""#))?;
        set(&key, "CommandFlags", REG_DWORD, &SEPARATOR_BEFORE.to_le_bytes())?;
    }
    // Toasts take their icon from an image file, so put one next to the settings.
    let icon = Config::dir().join("icon.png");
    fs::create_dir_all(Config::dir())?;
    fs::write(&icon, ICON_PNG)?;
    set_str(AUMID_KEY, "IconUri", &icon.display().to_string())?;
    set_str(AUMID_KEY, "DisplayName", APP_ID)
}

pub fn unregister() -> io::Result<()> {
    for key in extensions().into_iter().map(menu_key).chain([AUMID_KEY.to_string()]) {
        match unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide(&key).as_ptr()) } {
            0 | ERROR_FILE_NOT_FOUND => {}
            code => return Err(io::Error::from_raw_os_error(code as i32)),
        }
    }
    Ok(())
}

pub fn is_registered() -> bool {
    let key = wide(menu_key("png"));
    let name = wide("MUIVerb");
    let code = unsafe { RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, null_mut(), null_mut(), null_mut()) };
    code == 0
}

fn verb(key: &str, label: &str, command: &str) -> io::Result<()> {
    set_str(key, "MUIVerb", label)?;
    // Without this Explorer hides the entry when more than 15 files are selected.
    set_str(key, "MultiSelectModel", "Player")?;
    set_str(&format!(r"{key}\command"), "", command)
}

fn set_str(key: &str, name: &str, value: &str) -> io::Result<()> {
    let data: Vec<u8> = wide(value).iter().flat_map(|u| u.to_le_bytes()).collect();
    set(key, name, REG_SZ, &data)
}

/// Creates `HKCU\key` if needed and sets one value.
fn set(key: &str, name: &str, kind: REG_VALUE_TYPE, data: &[u8]) -> io::Result<()> {
    let code = unsafe {
        RegSetKeyValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(name).as_ptr(), kind, data.as_ptr().cast(), data.len() as u32)
    };
    if code == 0 { Ok(()) } else { Err(io::Error::from_raw_os_error(code as i32)) }
}
