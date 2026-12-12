//! Module `dev`: Claude Code session monitor (HTTP hooks) + git status of session cwds.

mod git;
mod hooks_install;
mod server;
mod sessions;

use super::{Module, ModuleCtx, registry::Registry};
use async_trait::async_trait;
use serde_json::{Value, json};
use sessions::{Applied, GC_TTL, HookPayload, Sessions};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::Manager;
use tokio::sync::mpsc::UnboundedReceiver;

pub const DEFAULT_PORT: u16 = 47821;
const DEFAULT_TERMINAL: &str = "com.apple.Terminal";

struct Cfg {
    port: u16,
    terminal: String,
    token: Option<String>,
}

impl Cfg {
    fn from(v: &Value) -> Self {
        let port = v.get("port").and_then(Value::as_u64).and_then(|p| u16::try_from(p).ok()).filter(|p| *p >= 1024).unwrap_or(DEFAULT_PORT);
        let terminal = v.get("terminal_bundle_id").and_then(Value::as_str).filter(|s| valid_bundle_id(s)).unwrap_or(DEFAULT_TERMINAL).to_string();
        let token = v.get("token").and_then(Value::as_str).filter(|s| s.len() >= 16).map(str::to_string);
        Self { port, terminal, token }
    }
}

fn valid_bundle_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 128 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-') && !s.starts_with('-')
}

fn gen_token() -> String {
    format!("{:032x}", rand::random::<u128>())
}

#[derive(Default)]
struct Info {
    port: u16,
    token: String,
    terminal: String,
    running: bool,
}

#[derive(Default)]
struct Shared {
    sessions: Mutex<Sessions>,
    info: Mutex<Info>,
    /// Tests inject a temp path; production uses `~/.claude/settings.json`.
    settings_path: Option<PathBuf>,
}

#[derive(Default)]
pub struct Dev {
    shared: Arc<Shared>,
}

impl Dev {
    #[cfg(test)]
    fn with_settings_path(p: PathBuf) -> Self {
        Self { shared: Arc::new(Shared { settings_path: Some(p), ..Default::default() }) }
    }

    fn settings_path(&self) -> anyhow::Result<PathBuf> {
        self.shared
            .settings_path
            .clone()
            .or_else(hooks_install::default_settings_path)
            .ok_or_else(|| anyhow::anyhow!("cannot locate home directory"))
    }

    /// (url, token) for the running server.
    fn hook_target(&self) -> anyhow::Result<(String, String)> {
        let i = self.shared.info.lock().unwrap();
        if !i.running {
            anyhow::bail!("server is not running");
        }
        Ok((hooks_install::hook_url(i.port), i.token.clone()))
    }
}

fn views_json(shared: &Shared) -> Value {
    json!({ "sessions": shared.sessions.lock().unwrap().views(Instant::now()) })
}

async fn consume(ctx: ModuleCtx, shared: Arc<Shared>, mut rx: UnboundedReceiver<HookPayload>) {
    while let Some(p) = rx.recv().await {
        let applied = shared.sessions.lock().unwrap().apply(&p, Instant::now());
        match applied {
            Applied::Updated(v) => match sessions::activity_for(&v) {
                Some(a) => ctx.push_activity(a),
                None => ctx.clear_activity(&sessions::activity_key(&v.id)),
            },
            Applied::Removed(id) => ctx.clear_activity(&sessions::activity_key(&id)),
            Applied::Ignored => continue,
        }
        ctx.emit(views_json(&shared));
    }
}

async fn gc_loop(ctx: ModuleCtx, shared: Arc<Shared>) {
    loop {
        tokio::time::sleep(Duration::from_secs(60)).await;
        let dead = shared.sessions.lock().unwrap().gc(Instant::now(), GC_TTL);
        if !dead.is_empty() {
            for id in dead {
                ctx.clear_activity(&sessions::activity_key(&id));
            }
            ctx.emit(views_json(&shared));
        }
    }
}

#[async_trait]
impl Module for Dev {
    fn id(&self) -> &'static str {
        "dev"
    }
    fn label(&self) -> &'static str {
        "Dev"
    }
    fn default_enabled(&self) -> bool {
        false
    }

    async fn start(&self, ctx: ModuleCtx) -> anyhow::Result<()> {
        let cfg = Cfg::from(&ctx.settings);
        let token = match cfg.token {
            Some(t) => t,
            None => {
                // Persist a fresh token in module settings. Registry::set_settings restarts the
                // module (and needs the lock we are inside), so do it detached, after start.
                let t = gen_token();
                let mut s = if ctx.settings.is_object() { ctx.settings.clone() } else { json!({}) };
                s["token"] = json!(t);
                let app = ctx.app.clone();
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(Duration::from_millis(300)).await;
                    if let Some(reg) = app.try_state::<Arc<Registry>>() {
                        let _ = reg.set_settings("dev", s).await;
                    }
                });
                t
            }
        };

        let listener = server::bind(cfg.port, 9).await?;
        let port = listener.local_addr()?.port();
        *self.shared.info.lock().unwrap() = Info { port, token: token.clone(), terminal: cfg.terminal, running: true };

        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        ctx.spawn(server::serve(listener, token, tx));
        ctx.spawn(consume(ctx.clone(), self.shared.clone(), rx));
        ctx.spawn(gc_loop(ctx.clone(), self.shared.clone()));

        // Restart keeps sessions; the registry cleared our activities, so re-push them.
        for v in self.shared.sessions.lock().unwrap().views(Instant::now()) {
            if let Some(a) = sessions::activity_for(&v) {
                ctx.push_activity(a);
            }
        }
        Ok(())
    }

    async fn stop(&self) {
        self.shared.info.lock().unwrap().running = false;
    }

    async fn command(&self, name: &str, args: Value) -> anyhow::Result<Value> {
        match name {
            "sessions" => Ok(views_json(&self.shared)),
            "status" => {
                let path = self.settings_path()?;
                let (url, token, terminal) = {
                    let i = self.shared.info.lock().unwrap();
                    (hooks_install::hook_url(i.port), i.token.clone(), i.terminal.clone())
                };
                let port = self.shared.info.lock().unwrap().port;
                Ok(json!({ "port": port, "terminal": terminal, "hooks": hooks_install::status(&path, &url, &token) }))
            }
            "hooks_preview" => {
                let (url, token) = self.hook_target()?;
                hooks_install::preview(&self.settings_path()?, &url, &token)
            }
            "hooks_install" => {
                let confirm = args.get("confirm").and_then(Value::as_bool).unwrap_or(false);
                let (url, token) = self.hook_target()?;
                let r = hooks_install::install(&self.settings_path()?, &url, &token, confirm)?;
                Ok(serde_json::to_value(r)?)
            }
            "hooks_uninstall" => {
                let n = hooks_install::uninstall(&self.settings_path()?)?;
                Ok(json!({ "removed": n }))
            }
            "git" => {
                let cwd = args.get("cwd").and_then(Value::as_str).unwrap_or("");
                // Only directories of known sessions; never an arbitrary path from the frontend.
                if !self.shared.sessions.lock().unwrap().has_cwd(cwd) {
                    return Ok(Value::Null);
                }
                Ok(serde_json::to_value(git::status(cwd).await)?)
            }
            "focus" => {
                let id = self.shared.info.lock().unwrap().terminal.clone();
                let id = if valid_bundle_id(&id) { id } else { DEFAULT_TERMINAL.to_string() };
                #[cfg(target_os = "macos")]
                std::process::Command::new("open").args(["-b", &id]).spawn()?;
                #[cfg(not(target_os = "macos"))]
                let _ = id; // TODO(phase 3): focus the terminal window on Windows/Linux
                Ok(Value::Null)
            }
            _ => anyhow::bail!("unknown command: {name}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cfg_defaults_and_validation() {
        let c = Cfg::from(&json!({}));
        assert_eq!((c.port, c.terminal.as_str(), c.token), (DEFAULT_PORT, DEFAULT_TERMINAL, None));
        let c = Cfg::from(&json!({"port": 80, "terminal_bundle_id": "-x; rm", "token": "short"}));
        assert_eq!((c.port, c.terminal.as_str(), c.token), (DEFAULT_PORT, DEFAULT_TERMINAL, None));
        let c = Cfg::from(&json!({"port": 50000, "terminal_bundle_id": "com.googlecode.iterm2"}));
        assert_eq!((c.port, c.terminal.as_str()), (50000, "com.googlecode.iterm2"));
    }

    #[test]
    fn token_is_random_hex() {
        let (a, b) = (gen_token(), gen_token());
        assert_eq!(a.len(), 32);
        assert_ne!(a, b);
    }

    #[tokio::test]
    async fn install_command_uses_injected_path_and_confirm() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("settings.json");
        let dev = Dev::with_settings_path(p.clone());
        *dev.shared.info.lock().unwrap() = Info { port: 47821, token: "tok".into(), terminal: "x".into(), running: true };
        assert!(dev.command("hooks_install", json!({})).await.is_err());
        assert!(!p.exists());
        dev.command("hooks_install", json!({"confirm": true})).await.unwrap();
        let st = dev.command("status", Value::Null).await.unwrap();
        assert_eq!(st["hooks"]["stale"], false);
        assert_eq!(dev.command("hooks_uninstall", Value::Null).await.unwrap()["removed"], hooks_install::EVENTS.len());
    }
}
