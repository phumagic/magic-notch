// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if std::env::args().any(|a| a == "--remove-claude-hook") {
        std::process::exit(magic_notch_lib::remove_claude_hook_cli());
    }
    magic_notch_lib::run()
}
