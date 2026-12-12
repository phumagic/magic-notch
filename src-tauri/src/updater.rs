//! Auto-update (Tauri updater, minisign-verified). Always asks before installing:
//! background checks only surface "update available"; install happens on user action.

use std::time::Duration;
use tauri::{AppHandle, Emitter};
use tauri_plugin_updater::UpdaterExt;

pub async fn check(app: &AppHandle) -> Result<Option<String>, String> {
    let updater = app.updater().map_err(|e| e.to_string())?;
    updater.check().await.map(|u| u.map(|u| u.version)).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn check_update(app: AppHandle) -> Result<Option<String>, String> {
    check(&app).await
}

/// Download + install the pending update, then relaunch.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    let updater = app.updater().map_err(|e| e.to_string())?;
    let Some(update) = updater.check().await.map_err(|e| e.to_string())? else {
        return Err("Không có bản cập nhật".into());
    };
    update.download_and_install(|_, _| {}, || {}).await.map_err(|e| e.to_string())?;
    app.restart()
}

/// Check at startup and every 24h; emits `update://available` with the version.
pub fn start_background(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(20)).await;
        let mut notified = String::new();
        loop {
            match check(&app).await {
                Ok(Some(v)) => {
                    log::info!("update available: {v}");
                    let _ = app.emit("update://available", v.clone());
                    if v != notified {
                        // Surface it: Settings → About shows the version and asks before installing.
                        notified = v;
                        crate::open_settings(&app);
                    }
                }
                Ok(None) => log::info!("no update"),
                Err(e) => log::warn!("update check failed: {e}"),
            }
            tokio::time::sleep(Duration::from_secs(24 * 3600)).await;
        }
    });
}
