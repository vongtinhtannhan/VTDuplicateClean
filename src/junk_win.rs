//! The parts of junk cleaning that go through Windows itself.

use crate::junk_rules::{Base, Special};
use std::ffi::OsString;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;

#[repr(C)]
struct RecycleInfo {
    size: u32,
    bytes: i64,
    items: i64,
}

#[link(name = "shell32")]
extern "system" {
    fn SHQueryRecycleBinW(root: *const u16, info: *mut RecycleInfo) -> i32;
    fn SHEmptyRecycleBinW(window: *mut std::ffi::c_void, root: *const u16, flags: u32) -> i32;
    fn IsUserAnAdmin() -> i32;
    fn ShellExecuteW(window: *mut std::ffi::c_void, verb: *const u16, file: *const u16, args: *const u16, dir: *const u16, show: i32) -> isize;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetSystemWindowsDirectoryW(buffer: *mut u16, size: u32) -> u32;
}

fn wide(text: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    text.as_ref().encode_wide().chain(Some(0)).collect()
}

/// Asked from Windows itself: environment variables can be set by anyone.
fn windows_dir() -> Option<PathBuf> {
    let mut buffer = [0u16; 300];
    let len = unsafe { GetSystemWindowsDirectoryW(buffer.as_mut_ptr(), buffer.len() as u32) } as usize;
    (len > 0 && len < buffer.len()).then(|| PathBuf::from(OsString::from_wide(&buffer[..len])))
}

pub fn base_dir(base: Base) -> Option<PathBuf> {
    match base {
        Base::Local => dirs::data_local_dir(),
        Base::Roaming => dirs::data_dir(),
        Base::Home => dirs::home_dir(),
        Base::Windows => windows_dir(),
        Base::SystemDrive => windows_dir()?.parent().map(PathBuf::from),
    }
}

pub fn is_admin() -> bool {
    unsafe { IsUserAnAdmin() != 0 }
}

/// Start this program again elevated, opened on the cleaner. False if the user said no.
pub fn relaunch_elevated() -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    let (verb, file, args) = (wide("runas"), wide(exe), wide("--junk"));
    unsafe { ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), file.as_ptr(), args.as_ptr(), std::ptr::null(), 1) > 32 }
}

/// Bytes and number of items in the recycle bins of all drives.
pub fn recycle_bin() -> Option<(u64, u64)> {
    let mut info = RecycleInfo { size: std::mem::size_of::<RecycleInfo>() as u32, bytes: 0, items: 0 };
    let status = unsafe { SHQueryRecycleBinW(std::ptr::null(), &mut info) };
    (status == 0).then_some((info.bytes.max(0) as u64, info.items.max(0) as u64))
}

/// Size of what a special item would free, when Windows can say. `None` means unknown.
pub fn special_size(what: Special) -> Option<u64> {
    let drive = base_dir(Base::SystemDrive)?;
    match what {
        Special::RecycleBin => recycle_bin().map(|(bytes, _)| bytes),
        Special::Hibernation => Some(entry_size(&drive, "hiberfil.sys").unwrap_or(0)),
        Special::WindowsOld if !drive.join("Windows.old").exists() => Some(0),
        _ => None,
    }
}

/// The size from the folder listing, which works for files that cannot be opened.
fn entry_size(dir: &std::path::Path, name: &str) -> Option<u64> {
    let entry = std::fs::read_dir(dir).ok()?.flatten().find(|e| e.file_name().eq_ignore_ascii_case(name))?;
    entry.metadata().ok().map(|m| m.len())
}

fn run(program: &str, args: &[&str]) -> Result<(), String> {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let path = windows_dir().ok_or("Windows folder not found")?.join("System32").join(program);
    let out = Command::new(path).args(args).creation_flags(CREATE_NO_WINDOW).output().map_err(|e| e.to_string())?;
    // 3010: done, takes effect after a restart.
    match out.status.code() {
        Some(0 | 3010) => Ok(()),
        code => Err(format!("{program}: {}", code.map_or("stopped".into(), |c| c.to_string()))),
    }
}

/// Run one special cleaning. Everything but the recycle bin needs an elevated process.
pub fn run_special(what: Special) -> Result<(), String> {
    match what {
        Special::RecycleBin => {
            if recycle_bin().is_some_and(|(_, items)| items == 0) {
                return Ok(());
            }
            // No confirmation, progress window or sound: the app asked already.
            let status = unsafe { SHEmptyRecycleBinW(std::ptr::null_mut(), std::ptr::null(), 7) };
            (status == 0).then_some(()).ok_or_else(|| format!("recycle bin: {status:#x}"))
        }
        Special::ComponentStore => run("Dism.exe", &["/Online", "/Cleanup-Image", "/StartComponentCleanup", "/NoRestart"]),
        Special::WindowsOld => {
            // Disk Cleanup owns these folders properly; it runs the categories flagged 777.
            for category in ["Previous Installations", "Temporary Setup Files"] {
                let key = format!(r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\VolumeCaches\{category}");
                run("reg.exe", &["add", &key, "/v", "StateFlags0777", "/t", "REG_DWORD", "/d", "2", "/f"])?;
            }
            run("cleanmgr.exe", &["/sagerun:777"])
        }
        // The newest restore point of each drive is kept.
        Special::RestorePoints => run(
            r"WindowsPowerShell\v1.0\powershell.exe",
            &["-NoProfile", "-NonInteractive", "-Command", "$ErrorActionPreference='Stop'; Get-CimInstance Win32_ShadowCopy | Group-Object VolumeName | ForEach-Object { $_.Group | Sort-Object InstallDate -Descending | Select-Object -Skip 1 } | Remove-CimInstance"],
        ),
        Special::Hibernation => run("powercfg.exe", &["/hibernate", "off"]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Only queries are tested: everything else here changes the machine.
    #[test]
    fn windows_answers_the_queries() {
        for base in [Base::Local, Base::Roaming, Base::Home, Base::Windows, Base::SystemDrive] {
            assert!(base_dir(base).is_some_and(|d| d.is_dir()), "{base:?}");
        }
        assert!(recycle_bin().is_some());
        assert_eq!(std::mem::size_of::<RecycleInfo>(), 24);
    }
}
