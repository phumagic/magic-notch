//! Small OS shims: opening URLs/folders and the OS version string.

use std::path::Path;
use std::process::Command;

pub fn open_url(url: &str) -> std::io::Result<()> {
    #[cfg(target_os = "macos")]
    let mut c = Command::new("/usr/bin/open");
    #[cfg(target_os = "windows")]
    let mut c = {
        // `start` treats the first quoted arg as a window title; empty title keeps the URL intact.
        let mut c = Command::new("cmd");
        c.args(["/C", "start", ""]);
        c
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut c = Command::new("xdg-open");
    c.arg(url).spawn().map(|_| ())
}

pub fn open_dir(dir: &Path) -> std::io::Result<()> {
    #[cfg(target_os = "windows")]
    let mut c = Command::new("explorer");
    #[cfg(target_os = "macos")]
    let mut c = Command::new("/usr/bin/open");
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut c = Command::new("xdg-open");
    c.arg(dir).spawn().map(|_| ())
}

/// Show `path` selected in the file manager (Finder / Explorer); Linux just opens the parent dir.
pub fn reveal(path: &Path) -> std::io::Result<()> {
    #[cfg(target_os = "macos")]
    return Command::new("/usr/bin/open").arg("-R").arg(path).spawn().map(|_| ());
    #[cfg(target_os = "windows")]
    return Command::new("explorer").arg(format!("/select,{}", path.display())).spawn().map(|_| ());
    #[cfg(all(unix, not(target_os = "macos")))]
    return open_dir(path.parent().unwrap_or(path));
}

/// OS version for the About/diagnostics panel (empty when unknown).
pub fn os_version() -> String {
    #[cfg(target_os = "macos")]
    {
        Command::new("/usr/bin/sw_vers")
            .arg("-productVersion")
            .output()
            .ok()
            .and_then(|o| String::from_utf8(o.stdout).ok())
            .map(|s| s.trim().to_string())
            .unwrap_or_default()
    }
    #[cfg(not(target_os = "macos"))]
    {
        sysinfo::System::long_os_version().unwrap_or_default()
    }
}
