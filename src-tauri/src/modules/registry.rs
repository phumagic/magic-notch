//! Registry: owns modules, enable/disable at runtime, config persistence.

use super::{Module, ModuleCtx, Permission, activity::ActivityHub, clipboard, clock, config::Config, indicators, media, productivity, system};
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;
use tauri::AppHandle;
use tokio::sync::Mutex;

/// One line per module. Order here = default tab order.
pub fn all_modules() -> Vec<Arc<dyn Module>> {
    let mut modules: Vec<Arc<dyn Module>> = vec![
        Arc::new(media::Media::new()),
        Arc::new(system::System),
        Arc::new(indicators::Indicators),
        Arc::new(clipboard::Clipboard::default()),
        Arc::new(productivity::Timer::default()),
    ];
    // EventKit only exists on macOS: the calendar module is hidden elsewhere.
    #[cfg(target_os = "macos")]
    modules.push(Arc::new(productivity::Calendar::default()));
    modules.push(Arc::new(clock::Clock));
    modules
}

#[derive(Serialize, Clone)]
pub struct ModuleInfo {
    pub id: &'static str,
    pub label: &'static str,
    pub enabled: bool,
    pub order: u32,
    pub permissions: &'static [Permission],
    pub settings: Value,
}

pub struct Registry {
    app: AppHandle,
    hub: ActivityHub,
    modules: Vec<Arc<dyn Module>>,
    config: Mutex<Config>,
    running: Mutex<HashMap<&'static str, ModuleCtx>>,
}

impl Registry {
    pub fn new(app: AppHandle, hub: ActivityHub) -> Self {
        let modules = all_modules();
        let mut config = Config::load(&app);
        for m in &modules {
            config.module(m.id(), m.default_enabled());
        }
        Self { app, hub, modules, config: Mutex::new(config), running: Mutex::default() }
    }

    fn module_ids(&self) -> Vec<&'static str> {
        self.modules.iter().map(|m| m.id()).collect()
    }

    /// One-time cleanup of what the removed Dev module left behind: its Claude Code hook
    /// (retried on the next launch if it fails) and its config entry.
    pub async fn migrate_legacy(&self) {
        let pending = !self.config.lock().await.legacy_dev_hook_removed;
        let removed_hook = if pending {
            let res = tokio::task::spawn_blocking(|| {
                crate::legacy::claude_hook::default_settings_path().map(|p| crate::legacy::claude_hook::uninstall(&p))
            })
            .await;
            match res {
                Ok(Some(Ok(n))) => {
                    log::info!("removed {n} legacy Claude hook entries");
                    true
                }
                Ok(None) => true,
                Ok(Some(Err(e))) => {
                    log::warn!("legacy hook cleanup failed: {e:#}");
                    false
                }
                Err(e) => {
                    log::warn!("legacy hook cleanup panicked: {e}");
                    false
                }
            }
        } else {
            false
        };
        let ids = self.module_ids();
        let mut cfg = self.config.lock().await;
        let dropped = cfg.retain_known(&ids);
        if removed_hook {
            cfg.legacy_dev_hook_removed = true;
        }
        if removed_hook || dropped {
            cfg.save(&self.app);
        }
    }

    fn find(&self, id: &str) -> anyhow::Result<&Arc<dyn Module>> {
        self.modules.iter().find(|m| m.id() == id).ok_or_else(|| anyhow::anyhow!("unknown module: {id}"))
    }

    pub async fn config(&self) -> Config {
        self.config.lock().await.clone()
    }

    pub async fn set_onboarded(&self) {
        let mut cfg = self.config.lock().await;
        cfg.onboarded = true;
        cfg.save(&self.app);
    }

    pub async fn update_appearance(&self, a: super::config::AppearanceConfig) {
        let mut cfg = self.config.lock().await;
        cfg.appearance = a;
        cfg.save(&self.app);
    }

    /// Replace the whole config (import/reset). Keeps machine-local migration state.
    pub async fn replace_config(&self, mut new: Config) {
        new.legacy_dev_hook_removed = self.config.lock().await.legacy_dev_hook_removed;
        new.retain_known(&self.module_ids());
        for m in &self.modules {
            new.module(m.id(), m.default_enabled());
        }
        let ids: Vec<&'static str> = self.running.lock().await.keys().copied().collect();
        for id in ids {
            let _ = self.stop(id).await;
        }
        new.save(&self.app);
        *self.config.lock().await = new;
        self.start_enabled().await;
    }

    pub async fn update_island_config(&self, f: impl FnOnce(&mut super::config::IslandConfig)) {
        let mut cfg = self.config.lock().await;
        f(&mut cfg.island);
        cfg.save(&self.app);
    }

    /// Start every enabled module (called at app startup).
    pub async fn start_enabled(&self) {
        let ids: Vec<&'static str> = {
            let cfg = self.config.lock().await;
            self.modules.iter().filter(|m| cfg.modules[m.id()].enabled).map(|m| m.id()).collect()
        };
        for id in ids {
            if let Err(e) = self.start(id).await {
                eprintln!("[module:{id}] start failed: {e:#}");
            }
        }
    }

    async fn start(&self, id: &str) -> anyhow::Result<()> {
        let m = self.find(id)?.clone();
        if self.running.lock().await.contains_key(m.id()) {
            return Ok(());
        }
        let (enabled, settings) = {
            let cfg = self.config.lock().await;
            let c = &cfg.modules[m.id()];
            (c.enabled, c.settings.clone())
        };
        if !enabled {
            return Ok(());
        }
        let ctx = ModuleCtx::new(self.app.clone(), self.hub.clone(), m.id(), settings);
        m.start(ctx.clone()).await?;
        self.running.lock().await.insert(m.id(), ctx);
        Ok(())
    }

    async fn stop(&self, id: &str) -> anyhow::Result<()> {
        let m = self.find(id)?.clone();
        let ctx = self.running.lock().await.remove(m.id());
        if let Some(ctx) = ctx {
            ctx.abort_all();
            m.stop().await;
        }
        Ok(())
    }

    pub async fn set_enabled(&self, id: &str, enabled: bool) -> anyhow::Result<()> {
        let m = self.find(id)?.clone();
        {
            let mut cfg = self.config.lock().await;
            cfg.module(m.id(), m.default_enabled()).enabled = enabled;
            cfg.save(&self.app);
        }
        if enabled { self.start(id).await } else { self.stop(id).await }
    }

    pub async fn set_settings(&self, id: &str, settings: Value) -> anyhow::Result<()> {
        let m = self.find(id)?.clone();
        {
            let mut cfg = self.config.lock().await;
            cfg.module(m.id(), m.default_enabled()).settings = settings;
            cfg.save(&self.app);
        }
        // Restart so the module re-reads its settings.
        if self.running.lock().await.contains_key(m.id()) {
            self.stop(id).await?;
            self.start(id).await?;
        }
        Ok(())
    }

    pub async fn reorder(&self, ids: Vec<String>) {
        let mut cfg = self.config.lock().await;
        for (i, id) in ids.iter().enumerate() {
            if let Some(m) = cfg.modules.get_mut(id) {
                m.order = i as u32;
            }
        }
        cfg.save(&self.app);
    }

    pub async fn list(&self) -> Vec<ModuleInfo> {
        let cfg = self.config.lock().await;
        let mut v: Vec<ModuleInfo> = self
            .modules
            .iter()
            .map(|m| {
                let c = &cfg.modules[m.id()];
                ModuleInfo {
                    id: m.id(),
                    label: m.label(),
                    enabled: c.enabled,
                    order: c.order,
                    permissions: m.permissions(),
                    settings: {
                        let mut s = c.settings.clone();
                        super::config::strip_secrets(&mut s);
                        s
                    },
                }
            })
            .collect();
        v.sort_by_key(|m| m.order);
        v
    }

    pub async fn command(&self, id: &str, name: &str, args: Value) -> anyhow::Result<Value> {
        let m = self.find(id)?.clone();
        if !self.running.lock().await.contains_key(m.id()) {
            anyhow::bail!("module {id} is disabled");
        }
        m.command(name, args).await
    }

    pub async fn running_tasks(&self, id: &str) -> usize {
        self.running.lock().await.get(id).map(|c| c.task_count()).unwrap_or(0)
    }
}
