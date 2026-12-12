mod commands;
mod island;
mod modules;
mod tray;

use island::{Island, IslandHandle};
use modules::{activity::ActivityHub, registry::Registry};
use std::sync::Arc;
use tauri::{Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_nspanel::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_store::Builder::new().build())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state == ShortcutState::Pressed {
                        if let Some(i) = app.try_state::<IslandHandle>() {
                            island::mutate(app, &i, |s, now| s.toggle(now));
                        }
                    }
                })
                .build(),
        )
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let handle = app.handle().clone();
            let island: IslandHandle = Arc::new(Island::default());

            // Hub → island glue: update activity snapshot + state machine, notify frontend.
            let hub = {
                let (h, i) = (handle.clone(), island.clone());
                ActivityHub::new(move |top, peek| {
                    let has = top.is_some();
                    *i.activity.lock().unwrap() = top.clone();
                    let _ = h.emit("island://activity", top);
                    island::mutate(&h, &i, |s, now| {
                        s.set_activity(has);
                        if peek {
                            s.peek(now);
                        }
                    });
                })
            };

            let registry = Arc::new(Registry::new(handle.clone(), hub.clone()));
            app.manage(island.clone());
            app.manage(hub);
            app.manage(registry.clone());

            island::panel::setup(&handle)?;

            // Apply config (screen mode, shortcut) before the pointer loop starts.
            let cfg = tauri::async_runtime::block_on(registry.config());
            *island.screen_mode.lock().unwrap() = cfg.island.screen.clone();
            *island.hover_open.lock().unwrap() = cfg.island.hover_open;
            if let Err(e) = app.global_shortcut().register(cfg.island.shortcut.as_str()) {
                eprintln!("shortcut register failed: {e}");
            }

            tray::setup(&handle)?;
            island::start(&handle, island);

            tauri::async_runtime::spawn(async move { registry.start_enabled().await });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            island::island_snapshot,
            island::island_set_rect,
            island::island_toggle,
            island::island_click,
            island::island_collapse,
            island::island_set_dnd,
            island::island_set_paused,
            commands::module_list,
            commands::module_command,
            commands::module_set_enabled,
            commands::module_set_settings,
            commands::module_reorder,
            commands::config_get,
            commands::island_config_set,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

/// Open (or focus) the Settings window. Regular window, shown in front of the accessory app.
pub fn open_settings(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("settings") {
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }
    let _ = tauri::WebviewWindowBuilder::new(app, "settings", tauri::WebviewUrl::App("settings".into()))
        .title("Dynamic Island — Cài đặt")
        .inner_size(760.0, 540.0)
        .min_inner_size(640.0, 440.0)
        .center()
        .build();
}
