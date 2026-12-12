mod commands;
mod fswatch;
mod island;
mod legacy;
mod modules;
mod platform;
mod tray;
mod updater;

use island::{Island, IslandHandle};
use modules::{activity::ActivityHub, registry::Registry};
use std::sync::Arc;
use tauri::{Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

pub use legacy::remove_claude_hook_cli;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    #[cfg(target_os = "macos")]
    let builder = builder.plugin(tauri_nspanel::init());
    builder
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_store::Builder::new().build())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(
            tauri_plugin_log::Builder::new()
                .clear_targets()
                .target(tauri_plugin_log::Target::new(tauri_plugin_log::TargetKind::LogDir { file_name: Some("magic-notch".into()) }))
                .max_file_size(5_000_000)
                .rotation_strategy(tauri_plugin_log::RotationStrategy::KeepOne)
                .level(log::LevelFilter::Info)
                .build(),
        )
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
            *island.hide_in_fullscreen.lock().unwrap() = cfg.island.hide_in_fullscreen;
            if cfg.island.dnd {
                let h = app.state::<ActivityHub>();
                h.set_dnd(true);
                island::mutate(&handle, &island, |s, _| s.set_dnd(true));
            }
            if let Err(e) = app.global_shortcut().register(cfg.island.shortcut.as_str()) {
                eprintln!("shortcut register failed: {e}");
            }

            tray::setup(&handle)?;
            updater::start_background(handle.clone());
            if !cfg.onboarded {
                open_onboarding(&handle);
            }
            island::start(&handle, island);

            tauri::async_runtime::spawn(async move {
                registry.migrate_legacy().await;
                registry.start_enabled().await
            });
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
            commands::appearance_set,
            commands::config_export,
            commands::config_export_file,
            commands::config_import,
            commands::config_reset,
            commands::app_info,
            commands::onboarding_done,
            updater::check_update,
            updater::install_update,
            commands::open_logs_dir,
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
        .title("Magic Notch — Cài đặt")
        .inner_size(760.0, 540.0)
        .min_inner_size(640.0, 440.0)
        .center()
        .build();
}

/// First-run onboarding window (welcome → modules → permissions → autostart).
pub fn open_onboarding(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("onboarding") {
        let _ = w.set_focus();
        return;
    }
    let _ = tauri::WebviewWindowBuilder::new(app, "onboarding", tauri::WebviewUrl::App("onboarding".into()))
        .title("Magic Notch")
        .inner_size(560.0, 520.0)
        .resizable(false)
        .center()
        .build();
}
