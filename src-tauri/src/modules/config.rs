//! Persistent config (tauri-plugin-store, `config.json`). Versioned for migrations.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use tauri::{AppHandle, Runtime};
use tauri_plugin_store::StoreExt;

pub const CONFIG_VERSION: u32 = 1;
const FILE: &str = "config.json";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ModuleConfig {
    pub enabled: bool,
    pub order: u32,
    #[serde(default)]
    pub settings: Value,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct IslandConfig {
    /// "main" | "notch" | "follow"
    pub screen: String,
    pub hover_open: bool,
    pub shortcut: String,
    pub hide_in_fullscreen: bool,
    pub launch_at_login: bool,
}

impl Default for IslandConfig {
    fn default() -> Self {
        Self {
            screen: "notch".into(),
            hover_open: true,
            shortcut: "Alt+Space".into(),
            hide_in_fullscreen: false,
            launch_at_login: false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Config {
    pub version: u32,
    #[serde(default)]
    pub island: IslandConfig,
    #[serde(default)]
    pub modules: BTreeMap<String, ModuleConfig>,
}

impl Default for Config {
    fn default() -> Self {
        Self { version: CONFIG_VERSION, island: IslandConfig::default(), modules: BTreeMap::new() }
    }
}

impl Config {
    pub fn load<R: Runtime>(app: &AppHandle<R>) -> Self {
        let Ok(store) = app.store(FILE) else { return Self::default() };
        let mut cfg: Config = store
            .get("config")
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_default();
        cfg.migrate();
        cfg
    }

    pub fn save<R: Runtime>(&self, app: &AppHandle<R>) {
        if let Ok(store) = app.store(FILE) {
            store.set("config", json!(self));
            let _ = store.save();
        }
    }

    fn migrate(&mut self) {
        // v1 is the first version; future migrations go here, keyed on self.version.
        self.version = CONFIG_VERSION;
    }

    pub fn module(&mut self, id: &str, default_enabled: bool) -> &mut ModuleConfig {
        let next = self.modules.len() as u32;
        self.modules.entry(id.to_string()).or_insert(ModuleConfig {
            enabled: default_enabled,
            order: next,
            settings: Value::Null,
        })
    }
}
