//! Module `indicators`: keyboard input source, Caps Lock, mic/camera in use, downloads.
//! Each indicator has its own setting and only runs while it is on. No TCC permission is
//! needed, except the one-time "Downloads folder" prompt when the downloads indicator starts.

mod av_usage;
mod downloads;
mod input_source;

use super::{Module, ModuleCtx, activity::{ActivityInput, Priority}};
use async_trait::async_trait;
use serde::Serialize;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

const CAPS_POLL: Duration = Duration::from_millis(250);
const AV_POLL: Duration = Duration::from_secs(1);
const DL_TICK: Duration = Duration::from_secs(1);
const DL_DEBOUNCE: Duration = Duration::from_millis(300);
const DONE_FLASH: Duration = Duration::from_secs(3);
/// Temp files untouched this long are leftovers (browser crashed, paused download).
const STALE: Duration = Duration::from_secs(600);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub input_source: bool,
    pub caps_lock: bool,
    pub mic_camera: bool,
    pub downloads: bool,
}

impl Settings {
    pub fn from_value(v: &Value) -> Self {
        let on = |k: &str| v.get(k).and_then(Value::as_bool).unwrap_or(true);
        Self { input_source: on("inputSource"), caps_lock: on("capsLock"), mic_camera: on("micCamera"), downloads: on("downloads") }
    }
}

#[derive(Clone, Debug, Default, Serialize)]
struct State {
    input: Option<input_source::Source>,
    caps: bool,
    mic: bool,
    cam: bool,
    downloads: Vec<downloads::Progress>,
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    app: Mutex<Option<AppHandle>>,
    download_dir: Mutex<Option<PathBuf>>,
}

fn shared() -> &'static Shared {
    static S: OnceLock<Shared> = OnceLock::new();
    S.get_or_init(Shared::default)
}

fn publish(ctx: &ModuleCtx, f: impl FnOnce(&mut State)) {
    let snap = {
        let mut s = shared().state.lock().unwrap();
        f(&mut s);
        s.clone()
    };
    ctx.emit(&snap);
}

fn activity(key: &str, priority: Priority, ttl_ms: Option<u64>, peek: bool, compact: Value) -> ActivityInput {
    ActivityInput { key: key.into(), priority, ttl_ms, peek, compact }
}

#[derive(Default)]
pub struct Indicators;

#[async_trait]
impl Module for Indicators {
    fn id(&self) -> &'static str {
        "indicators"
    }
    fn label(&self) -> &'static str {
        "Chỉ báo"
    }

    async fn start(&self, ctx: ModuleCtx) -> anyhow::Result<()> {
        let st = Settings::from_value(&ctx.settings);
        *shared().state.lock().unwrap() = State::default();
        *shared().app.lock().unwrap() = Some(ctx.app.clone());
        #[cfg(target_os = "macos")]
        {
            if st.input_source {
                start_input_source(&ctx);
            }
            if st.caps_lock {
                start_caps(&ctx);
            }
            if st.mic_camera {
                start_av(&ctx);
            }
        }
        if st.downloads {
            start_downloads(&ctx);
        }
        Ok(())
    }

    async fn stop(&self) {
        // Tasks are already aborted; the notification observer lives on the main thread.
        #[cfg(target_os = "macos")]
        if let Some(app) = shared().app.lock().unwrap().take() {
            let _ = app.run_on_main_thread(input_source::sys::stop);
        }
        *shared().state.lock().unwrap() = State::default();
        *shared().download_dir.lock().unwrap() = None;
    }

    async fn command(&self, name: &str, args: Value) -> anyhow::Result<Value> {
        match name {
            "state" => Ok(json!(*shared().state.lock().unwrap())),
            "reveal" => {
                // Only plain file names inside the watched Downloads folder.
                let n = args.get("name").and_then(Value::as_str).unwrap_or("");
                anyhow::ensure!(!n.is_empty() && !n.contains('/') && n != "..", "invalid name");
                let dir = shared().download_dir.lock().unwrap().clone().ok_or_else(|| anyhow::anyhow!("downloads off"))?;
                crate::platform::reveal(&dir.join(n))?;
                Ok(Value::Null)
            }
            _ => anyhow::bail!("unknown command: {name}"),
        }
    }
}

#[cfg(target_os = "macos")]
fn start_input_source(ctx: &ModuleCtx) {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<(input_source::Source, bool)>();
    let _ = ctx.app.run_on_main_thread(move || {
        if let Some(s) = input_source::sys::current() {
            let _ = tx.send((s, true));
        }
        input_source::sys::observe(move |s| {
            let _ = tx.send((s, false));
        });
    });
    let c = ctx.clone();
    ctx.spawn(async move {
        let mut last: Option<String> = None;
        while let Some((src, initial)) = rx.recv().await {
            // Several notifications can arrive for one switch; only real changes count.
            if last.as_deref() == Some(src.id.as_str()) {
                continue;
            }
            last = Some(src.id.clone());
            if !initial {
                c.push_activity(activity("input", Priority::High, Some(1500), false, json!({ "kind": "input", "label": src.label, "name": src.name })));
            }
            publish(&c, |s| s.input = Some(src));
        }
    });
}

#[cfg(target_os = "macos")]
fn start_caps(ctx: &ModuleCtx) {
    let c = ctx.clone();
    ctx.spawn(async move {
        let mut last = false;
        loop {
            let on = av_usage::caps_on();
            if on != last {
                last = on;
                if on {
                    c.push_activity(activity("caps", Priority::Ambient, None, false, json!({ "kind": "caps" })));
                } else {
                    c.clear_activity("caps");
                }
                publish(&c, |s| s.caps = on);
            }
            tokio::time::sleep(CAPS_POLL).await;
        }
    });
}

#[cfg(target_os = "macos")]
fn start_av(ctx: &ModuleCtx) {
    let c = ctx.clone();
    ctx.spawn(async move {
        let mut last = (false, false);
        loop {
            let (mic, cam) = tokio::task::spawn_blocking(|| (av_usage::mic_in_use(), av_usage::camera_in_use())).await.unwrap_or_default();
            let cur = (mic, cam);
            if cur != last {
                last = cur;
                if cur.0 || cur.1 {
                    c.push_activity(activity("av", Priority::High, None, false, json!({ "kind": "av", "mic": cur.0, "cam": cur.1 })));
                } else {
                    c.clear_activity("av");
                }
                publish(&c, |s| (s.mic, s.cam) = cur);
            }
            tokio::time::sleep(AV_POLL).await;
        }
    });
}

fn start_downloads(ctx: &ModuleCtx) {
    let Ok(dir) = ctx.app.path().download_dir() else { return };
    *shared().download_dir.lock().unwrap() = Some(dir.clone());
    let c = ctx.clone();
    ctx.spawn(async move {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        // Owned by the task: dropped (stops watching) when the module stops.
        let _watcher = match crate::fswatch::watch_dir(&dir, tx) {
            Ok(w) => w,
            Err(e) => {
                log::warn!("downloads watcher failed: {e}");
                return;
            }
        };
        let scan = |dir: PathBuf| async move {
            tokio::task::spawn_blocking(move || downloads::active_temps(&dir, downloads::list(&dir).iter().map(String::as_str), STALE)).await.unwrap_or_default()
        };
        let mut prev = scan(dir.clone()).await;
        let mut flash_until: Option<Instant> = None;
        let mut last_view = Value::Null;
        loop {
            let ticking = !prev.is_empty();
            tokio::select! {
                ev = rx.recv() => {
                    if ev.is_none() { return; }
                    tokio::time::sleep(DL_DEBOUNCE).await;
                    while rx.try_recv().is_ok() {}
                }
                _ = tokio::time::sleep(DL_TICK), if ticking => {}
            }
            let now = scan(dir.clone()).await;
            let d = {
                let dir = dir.clone();
                downloads::diff(&prev, &now, move |n| dir.join(n).exists())
            };
            prev = now;
            if let Some(name) = d.finished.last() {
                flash_until = Some(Instant::now() + DONE_FLASH);
                last_view = Value::Null;
                c.push_activity(activity("dl", Priority::Normal, Some(DONE_FLASH.as_millis() as u64), true, json!({ "kind": "download-done", "name": name })));
            }
            let progress: Vec<downloads::Progress> = {
                let (dir, names) = (dir.clone(), prev.clone());
                tokio::task::spawn_blocking(move || names.iter().map(|n| downloads::progress(&dir, n)).collect()).await.unwrap_or_default()
            };
            let flashing = flash_until.is_some_and(|t| Instant::now() < t);
            if !flashing {
                match progress.first() {
                    Some(p) => {
                        let view = json!({ "kind": "download", "name": p.name, "bytes": p.bytes, "percent": p.percent, "count": progress.len() });
                        if view != last_view {
                            c.push_activity(activity("dl", Priority::Normal, None, false, view.clone()));
                            last_view = view;
                        }
                    }
                    None if !last_view.is_null() => {
                        c.clear_activity("dl");
                        last_view = Value::Null;
                    }
                    None => {}
                }
            }
            if shared().state.lock().unwrap().downloads != progress {
                publish(&c, |s| s.downloads = progress);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_default_on_and_respect_false() {
        assert_eq!(Settings::from_value(&Value::Null), Settings { input_source: true, caps_lock: true, mic_camera: true, downloads: true });
        let s = Settings::from_value(&json!({ "capsLock": false, "downloads": false }));
        assert!(s.input_source && !s.caps_lock && s.mic_camera && !s.downloads);
    }
}
