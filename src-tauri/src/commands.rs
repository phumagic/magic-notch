//! Generic commands shared by every module (no per-module Tauri command declarations).

use crate::island::IslandHandle;
use crate::modules::{config::{AppearanceConfig, Config, IslandConfig}, registry::{ModuleInfo, Registry}};
use serde_json::Value;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State};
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
    Ok(reg.config().await.exportable())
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
        gs.register(cfg.shortcut.as_str()).map_err(|e| e.to_string())?;
        let _ = gs.unregister(old.shortcut.as_str());
    }
    *island.screen_mode.lock().unwrap() = cfg.screen.clone();
    *island.hover_open.lock().unwrap() = cfg.hover_open;
    *island.hide_in_fullscreen.lock().unwrap() = cfg.hide_in_fullscreen;
    if old.dnd != cfg.dnd {
        let hub = app.state::<crate::modules::activity::ActivityHub>();
        hub.set_dnd(cfg.dnd);
        crate::island::mutate(&app, &island, |s, _| s.set_dnd(cfg.dnd));
    }
    *island.geo.lock().unwrap() = None; // force reposition on next check
    reg.update_island_config(|c| *c = cfg).await;
    Ok(())
}

#[tauri::command]
pub async fn appearance_set(app: AppHandle, reg: Reg<'_>, cfg: AppearanceConfig) -> Result<(), String> {
    reg.update_appearance(cfg.clone()).await;
    let _ = app.emit("appearance://changed", cfg);
    Ok(())
}

/// Config as pretty JSON, secrets (hook token) removed.
#[tauri::command]
pub async fn config_export(reg: Reg<'_>) -> Result<String, String> {
    serde_json::to_string_pretty(&reg.config().await.exportable()).map_err(|e| e.to_string())
}

async fn apply_whole_config(app: &AppHandle, reg: &Registry, island: &IslandHandle, cfg: Config) {
    let cur = reg.config().await.island;
    reg.replace_config(cfg).await;
    let new = reg.config().await;
    if island_config_set_inner(app, island, &cur, &new.island).is_err() {
        log::warn!("imported shortcut invalid, keeping previous");
    }
    {
        let hub = app.state::<crate::modules::activity::ActivityHub>();
        hub.set_dnd(new.island.dnd);
        crate::island::mutate(app, island, |s, _| s.set_dnd(new.island.dnd));
    }
    let _ = app.emit("appearance://changed", new.appearance.clone());
    let _ = app.emit("modules://changed", ());
}

fn island_config_set_inner(app: &AppHandle, island: &IslandHandle, old: &IslandConfig, cfg: &IslandConfig) -> Result<(), String> {
    if old.shortcut != cfg.shortcut {
        let gs = app.global_shortcut();
        gs.register(cfg.shortcut.as_str()).map_err(|e| e.to_string())?;
        let _ = gs.unregister(old.shortcut.as_str());
    }
    *island.screen_mode.lock().unwrap() = cfg.screen.clone();
    *island.hover_open.lock().unwrap() = cfg.hover_open;
    *island.hide_in_fullscreen.lock().unwrap() = cfg.hide_in_fullscreen;
    *island.geo.lock().unwrap() = None;
    Ok(())
}

#[tauri::command]
pub async fn config_import(app: AppHandle, reg: Reg<'_>, island: State<'_, IslandHandle>, json: String) -> Result<(), String> {
    let cfg = Config::from_import(&json)?;
    apply_whole_config(&app, &reg, &island, cfg).await;
    Ok(())
}

#[tauri::command]
pub async fn config_reset(app: AppHandle, reg: Reg<'_>, island: State<'_, IslandHandle>) -> Result<(), String> {
    apply_whole_config(&app, &reg, &island, Config::default()).await;
    Ok(())
}

#[derive(serde::Serialize)]
pub struct AppInfo {
    version: String,
    macos: String,
    log_dir: Option<String>,
}

#[tauri::command]
pub fn app_info(app: AppHandle) -> AppInfo {
    let macos = std::process::Command::new("/usr/bin/sw_vers")
        .arg("-productVersion")
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    AppInfo {
        version: app.package_info().version.to_string(),
        macos,
        log_dir: app.path().app_log_dir().ok().map(|p| p.to_string_lossy().into_owned()),
    }
}

#[tauri::command]
pub fn open_logs_dir(app: AppHandle) -> Result<(), String> {
    let dir = app.path().app_log_dir().map_err(|e| e.to_string())?;
    let _ = std::fs::create_dir_all(&dir);
    std::process::Command::new("/usr/bin/open").arg(dir).spawn().map_err(|e| e.to_string())?;
    Ok(())
}

/// Write the exportable config to ~/Downloads and reveal it in Finder. Returns the path.
#[tauri::command]
pub async fn config_export_file(app: AppHandle, reg: Reg<'_>) -> Result<String, String> {
    let json = serde_json::to_string_pretty(&reg.config().await.exportable()).map_err(|e| e.to_string())?;
    let dir = app.path().download_dir().map_err(|e| e.to_string())?;
    let path = dir.join("dynamic-island-config.json");
    std::fs::write(&path, json).map_err(|e| e.to_string())?;
    let _ = std::process::Command::new("/usr/bin/open").arg("-R").arg(&path).spawn();
    Ok(path.to_string_lossy().into_owned())
}

#[tauri::command]
pub async fn onboarding_done(app: AppHandle, reg: Reg<'_>) -> Result<(), String> {
    reg.set_onboarded().await;
    if let Some(w) = app.get_webview_window("onboarding") {
        let _ = w.close();
    }
    Ok(())
}
