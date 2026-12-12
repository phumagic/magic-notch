//! One-off cleanups for things older versions left on the user's machine.

pub mod claude_hook;

/// `magic-notch --remove-claude-hook`: used by `install.sh --uninstall`, so the hook is
/// removed even when the app is deleted without being opened again. Returns the exit code.
pub fn remove_claude_hook_cli() -> i32 {
    let Some(path) = claude_hook::default_settings_path() else {
        println!("HOME not set; nothing to do");
        return 0;
    };
    match claude_hook::uninstall(&path) {
        Ok(n) => {
            println!("removed {n} Magic Notch hook entries from {}", path.display());
            0
        }
        Err(e) => {
            eprintln!("could not clean {}: {e:#}", path.display());
            1
        }
    }
}
