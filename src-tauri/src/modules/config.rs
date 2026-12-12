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
#[serde(default)]
pub struct IslandConfig {
    /// "main" | "notch" | "follow"
    pub screen: String,
    pub hover_open: bool,
    pub shortcut: String,
    pub hide_in_fullscreen: bool,
    pub launch_at_login: bool,
    /// Manual Do Not Disturb (only critical activities show).
    pub dnd: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AppearanceConfig {
    /// "dark" | "light" | "auto"
    pub theme: String,
    pub accent: String,
    /// "s" | "m" | "l"
    pub size: String,
    pub reduced_motion: bool,
    /// "vi" | "en"
    pub language: String,
}

impl Default for AppearanceConfig {
    fn default() -> Self {
        Self {
            theme: "dark".into(),
            accent: "#3b82f6".into(),
            size: "m".into(),
            reduced_motion: false,
            language: "vi".into(),
        }
    }
}

impl Default for IslandConfig {
    fn default() -> Self {
        Self {
            screen: "notch".into(),
            hover_open: true,
            shortcut: "Alt+Space".into(),
            hide_in_fullscreen: false,
            launch_at_login: false,
            dnd: false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Config {
    pub version: u32,
    /// First-run onboarding finished.
    #[serde(default)]
    pub onboarded: bool,
    #[serde(default)]
    pub island: IslandConfig,
    #[serde(default)]
    pub appearance: AppearanceConfig,
    #[serde(default)]
    pub modules: BTreeMap<String, ModuleConfig>,
    /// The removed Dev module's Claude Code hook has been cleaned from `~/.claude/settings.json`.
    #[serde(default)]
    pub legacy_dev_hook_removed: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            version: CONFIG_VERSION,
            onboarded: false,
            island: IslandConfig::default(),
            appearance: AppearanceConfig::default(),
            modules: BTreeMap::new(),
            legacy_dev_hook_removed: false,
        }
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

    /// Drop entries for modules that no longer exist (e.g. "dev"). Returns true if any were dropped.
    pub fn retain_known(&mut self, ids: &[&str]) -> bool {
        let before = self.modules.len();
        self.modules.retain(|k, _| ids.contains(&k.as_str()));
        before != self.modules.len()
    }

    pub fn module(&mut self, id: &str, default_enabled: bool) -> &mut ModuleConfig {
        let next = self.modules.values().map(|m| m.order + 1).max().unwrap_or(0);
        self.modules.entry(id.to_string()).or_insert(ModuleConfig {
            enabled: default_enabled,
            order: next,
            settings: Value::Null,
        })
    }
}

impl Config {
    /// Parse + sanitize an imported config: unknown fields are dropped by serde, newer schema
    /// versions are refused, and secrets (`token` keys) are removed from module settings.
    pub fn from_import(json: &str) -> Result<Config, String> {
        let mut cfg: Config = serde_json::from_str(json).map_err(|e| format!("File cấu hình không hợp lệ: {e}"))?;
        if cfg.version > CONFIG_VERSION {
            return Err(format!("Phiên bản cấu hình {} mới hơn bản app hỗ trợ ({CONFIG_VERSION})", cfg.version));
        }
        for m in cfg.modules.values_mut() {
            strip_secrets(&mut m.settings);
        }
        Ok(cfg)
    }

    /// Export copy without secrets.
    pub fn exportable(&self) -> Config {
        let mut c = self.clone();
        for m in c.modules.values_mut() {
            strip_secrets(&mut m.settings);
        }
        c
    }
}

pub fn strip_secrets(v: &mut Value) {
    if let Value::Object(map) = v {
        map.remove("token");
        for x in map.values_mut() {
            strip_secrets(x);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn import_drops_tokens_and_rejects_newer_versions() {
        let j = r#"{"version":1,"modules":{"legacy":{"enabled":true,"order":0,"settings":{"port":1,"token":"s3cret"}}},"junk":1}"#;
        let c = Config::from_import(j).unwrap();
        assert!(c.modules["legacy"].settings.get("token").is_none());
        assert_eq!(c.modules["legacy"].settings["port"], 1);
        assert!(Config::from_import(r#"{"version":99}"#).is_err());
        assert!(Config::from_import("not json").is_err());
    }

    #[test]
    fn old_config_without_new_fields_loads() {
        let c: Config = serde_json::from_str(r#"{"version":1,"island":{"screen":"main"}}"#).unwrap();
        assert_eq!(c.island.screen, "main");
        assert_eq!(c.appearance.language, "vi");
        assert!(!c.legacy_dev_hook_removed);
    }

    #[test]
    fn retain_known_drops_removed_modules() {
        let mut c: Config = serde_json::from_str(
            r#"{"version":1,"modules":{"dev":{"enabled":true,"order":5},"media":{"enabled":true,"order":0}}}"#,
        ).unwrap();
        assert!(c.retain_known(&["media", "clock"]));
        assert_eq!(c.modules.keys().collect::<Vec<_>>(), ["media"]);
        assert!(!c.retain_known(&["media"]));
        assert_eq!(c.module("clock", true).order, 1, "new module goes after the highest order");
    }
}
