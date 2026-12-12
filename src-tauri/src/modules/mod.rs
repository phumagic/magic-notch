//! Module system: trait, context, registry. Adding a module = new folder here +
//! new folder in `src/modules` (frontend) + one line in `registry::all_modules`.

pub mod activity;
pub mod clock;
pub mod config;
pub mod registry;

// Phase 3-7 modules
pub mod clipboard;
pub mod indicators;
pub mod media;
pub mod productivity;
pub mod system;

use activity::{ActivityHub, ActivityInput};
use async_trait::async_trait;
use serde::Serialize;
use serde_json::Value;
use std::future::Future;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter};
use tauri::async_runtime::JoinHandle;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Permission {
    Calendar,
    Automation,
    Accessibility,
    Network,
}

#[async_trait]
pub trait Module: Send + Sync {
    fn id(&self) -> &'static str;
    fn label(&self) -> &'static str;
    fn permissions(&self) -> &'static [Permission] {
        &[]
    }
    /// Whether the module is on the first time the app runs.
    fn default_enabled(&self) -> bool {
        true
    }
    /// Spawn tasks with `ctx.spawn` (they are aborted automatically on stop).
    async fn start(&self, ctx: ModuleCtx) -> anyhow::Result<()>;
    /// Extra cleanup (kill child processes, ...). Tasks are already aborted by the registry.
    async fn stop(&self) {}
    async fn command(&self, name: &str, _args: Value) -> anyhow::Result<Value> {
        anyhow::bail!("unknown command: {name}")
    }
}

#[derive(Clone)]
pub struct ModuleCtx {
    pub app: AppHandle,
    pub hub: ActivityHub,
    pub id: &'static str,
    pub settings: Value,
    tasks: Arc<Mutex<Vec<JoinHandle<()>>>>,
    /// Cleared on stop so a task mid-poll cannot push an activity after its module is gone.
    alive: Arc<std::sync::atomic::AtomicBool>,
}

impl ModuleCtx {
    pub fn new(app: AppHandle, hub: ActivityHub, id: &'static str, settings: Value) -> Self {
        Self { app, hub, id, settings, tasks: Arc::default(), alive: Arc::new(true.into()) }
    }

    /// Emit `module://{id}` to the frontend.
    pub fn emit(&self, payload: impl Serialize + Clone) {
        let _ = self.app.emit(&format!("module://{}", self.id), payload);
    }

    pub fn push_activity(&self, a: ActivityInput) {
        if !self.alive.load(std::sync::atomic::Ordering::Acquire) {
            return;
        }
        self.hub.push(self.id, a);
    }

    pub fn clear_activity(&self, key: &str) {
        self.hub.remove(self.id, key);
    }

    /// Spawn a task tied to the module lifetime.
    pub fn spawn(&self, fut: impl Future<Output = ()> + Send + 'static) {
        let h = tauri::async_runtime::spawn(fut);
        self.tasks.lock().unwrap().push(h);
    }

    pub fn abort_all(&self) {
        self.alive.store(false, std::sync::atomic::Ordering::Release);
        for h in self.tasks.lock().unwrap().drain(..) {
            h.abort();
        }
        self.hub.remove_module(self.id);
    }

    pub fn task_count(&self) -> usize {
        self.tasks.lock().unwrap().len()
    }
}
