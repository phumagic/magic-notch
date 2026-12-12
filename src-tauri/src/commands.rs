//! Generic commands shared by every module (no per-module Tauri command declarations).

use crate::island::IslandHandle;
use crate::modules::{config::{Config, IslandConfig}, registry::{ModuleInfo, Registry}};
use serde_json::Value;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_global_shortcut::GlobalShortcutExt;

type Reg<'a> = State<'a, Arc<Registry>>;

fn err(e: anyhow::Error) -> String {
    format!("{e:#}")
}

#[tauri::command]
pub async fn module_list(reg: Reg<'_>) -> Result<Vec<ModuleInfo>, String> {
    Ok(reg.list().await)
}

#[tauri::command]
pub async fn module_command(reg: Reg<'_>, id: String, name: String, args: Option<Value>) -> Result<Value, String> {
    reg.command(&id, &name, args.unwrap_or(Value::Null)).await.map_err(err)
}

#[tauri::command]
pub async fn module_set_enabled(app: AppHandle, reg: Reg<'_>, id: String, enabled: bool) -> Result<(), String> {
    reg.set_enabled(&id, enabled).await.map_err(err)?;
    let _ = app.emit("modules://changed", ());
    Ok(())
}

#[tauri::command]
pub async fn module_set_settings(reg: Reg<'_>, id: String, settings: Value) -> Result<(), String> {
    reg.set_settings(&id, settings).await.map_err(err)
}

#[tauri::command]
pub async fn module_reorder(app: AppHandle, reg: Reg<'_>, ids: Vec<String>) -> Result<(), String> {
    reg.reorder(ids).await;
    let _ = app.emit("modules://changed", ());
    Ok(())
}

#[tauri::command]
pub async fn config_get(reg: Reg<'_>) -> Result<Config, String> {
    Ok(reg.config().await)
}

/// Replace the island-level config and apply it live (shortcut, screen mode, hover).
#[tauri::command]
pub async fn island_config_set(
    app: AppHandle,
    reg: Reg<'_>,
    island: State<'_, IslandHandle>,
    cfg: IslandConfig,
) -> Result<(), String> {
    let old = reg.config().await.island;
    if old.shortcut != cfg.shortcut {
        let gs = app.global_shortcut();
        let _ = gs.unregister(old.shortcut.as_str());
        gs.register(cfg.shortcut.as_str()).map_err(|e| e.to_string())?;
    }
    *island.screen_mode.lock().unwrap() = cfg.screen.clone();
    *island.hover_open.lock().unwrap() = cfg.hover_open;
    *island.geo.lock().unwrap() = None; // force reposition on next check
    reg.update_island_config(|c| *c = cfg).await;
    Ok(())
}
