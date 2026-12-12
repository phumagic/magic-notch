//! NSPanel setup: transparent, non-activating, above the menu bar, on every Space.

use tauri::{AppHandle, Manager, WebviewWindow};
use tauri_nspanel::{
    CollectionBehavior, ManagerExt, PanelLevel, StyleMask, WebviewWindowExt, tauri_panel,
};

tauri_panel! {
    panel!(IslandPanel {
        config: {
            can_become_key_window: false,
            can_become_main_window: false,
            is_floating_panel: true
        }
    })
}

pub const LABEL: &str = "main";

/// Convert the `main` window (declared in tauri.conf.json) into the island panel.
pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    let window: WebviewWindow = app.get_webview_window(LABEL).expect("main window");
    let panel = window.to_panel::<IslandPanel>()?;
    // mainMenu(24) + 3, like other notch apps → above the menu bar
    panel.set_level(PanelLevel::Custom(27).value());
    panel.set_has_shadow(false);
    panel.set_opaque(false);
    panel.set_hides_on_deactivate(false);
    // add_style_mask (never set_style_mask: breaks on macOS 27, tauri-nspanel #123)
    let _ = panel.add_style_mask(StyleMask::empty().nonactivating_panel().value());
    panel.set_collection_behavior(
        CollectionBehavior::new()
            .full_screen_auxiliary()
            .stationary()
            .can_join_all_spaces()
            .ignores_cycle()
            .value(),
    );
    panel.show();
    Ok(())
}

pub fn show(app: &AppHandle, visible: bool) {
    if let Ok(p) = app.get_webview_panel(LABEL) {
        if visible { p.show() } else { p.hide() }
    }
}
