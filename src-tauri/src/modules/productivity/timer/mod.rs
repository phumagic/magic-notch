//! Module `timer`: Pomodoro / countdown / stopwatch. State lives in Rust; the UI only renders.

pub mod engine;

use super::super::{Module, ModuleCtx, activity::{ActivityInput, Priority}};
use async_trait::async_trait;
use engine::{Config, Engine, Finished, Mode, Phase, Status, fmt_clock};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::sync::Notify;

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn config_from(settings: &Value) -> Config {
    let d = Config::default();
    let g = |k: &str, def: u32| settings.get(k).and_then(Value::as_u64).map(|v| (v as u32).clamp(1, 600)).unwrap_or(def);
    Config {
        work_min: g("work_min", d.work_min),
        break_min: g("break_min", d.break_min),
        long_break_min: g("long_break_min", d.long_break_min),
        cycles_before_long: g("cycles_before_long", d.cycles_before_long),
    }
}

fn snapshot(e: &Engine, now: u64) -> Value {
    let value = e.value(now);
    let stopwatch = e.mode == Mode::Stopwatch;
    json!({
        "mode": e.mode,
        "phase": e.phase,
        "status": e.status,
        "value_ms": value,
        "total_ms": e.total_ms,
        "text": fmt_clock(value, !stopwatch),
        "completed_work": e.completed_work,
        "cfg": { "work_min": e.cfg.work_min, "break_min": e.cfg.break_min, "long_break_min": e.cfg.long_break_min },
    })
}

#[derive(Default)]
struct Shared {
    engine: Mutex<Option<Engine>>,
    ctx: Mutex<Option<ModuleCtx>>,
    wake: Notify,
}

#[derive(Default)]
pub struct Timer {
    shared: Arc<Shared>,
}

/// Emit state to the UI and sync the compact activity.
fn publish(ctx: &ModuleCtx, snap: &Value) {
    ctx.emit(snap.clone());
    if snap["status"] == "idle" {
        ctx.clear_activity("timer");
    } else {
        ctx.push_activity(ActivityInput {
            key: "timer".into(),
            priority: Priority::High,
            ttl_ms: None,
            peek: false,
            compact: snap.clone(),
        });
    }
}

fn finish_title(f: Finished) -> (&'static str, &'static str) {
    match (f.mode, f.phase) {
        (Mode::Pomodoro, Phase::Work) => ("Hết phiên tập trung", "Nghỉ một chút nào!"),
        (Mode::Pomodoro, _) => ("Hết giờ nghỉ", "Sẵn sàng cho phiên tiếp theo."),
        _ => ("Hết giờ", "Bộ đếm đã kết thúc."),
    }
}

fn on_finished(ctx: &ModuleCtx, f: Finished) {
    use tauri_plugin_notification::NotificationExt;
    let (title, body) = finish_title(f);
    ctx.push_activity(ActivityInput {
        key: "timer-done".into(),
        priority: Priority::High,
        ttl_ms: Some(6_000),
        peek: true,
        compact: json!({ "done": true, "title": title }),
    });
    let _ = ctx.app.notification().builder().title(title).body(body).show();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("afplay").arg("/System/Library/Sounds/Glass.aiff").spawn();
}

#[async_trait]
impl Module for Timer {
    fn id(&self) -> &'static str {
        "timer"
    }
    fn label(&self) -> &'static str {
        "Hẹn giờ"
    }

    async fn start(&self, ctx: ModuleCtx) -> anyhow::Result<()> {
        let sh = self.shared.clone();
        {
            let mut g = sh.engine.lock().unwrap();
            // Keep a running/paused engine across restarts, only refresh config when idle.
            let cfg = config_from(&ctx.settings);
            match g.as_mut() {
                Some(e) if e.status != Status::Idle => {}
                _ => *g = Some(Engine::new(cfg)),
            }
        }
        *sh.ctx.lock().unwrap() = Some(ctx.clone());
        let snap = snapshot(sh.engine.lock().unwrap().as_ref().unwrap(), now_ms());
        publish(&ctx, &snap);
        let owner = ctx.clone();
        owner.spawn(async move {
            loop {
                let running = sh.engine.lock().unwrap().as_ref().is_some_and(|e| e.is_running());
                if !running {
                    sh.wake.notified().await;
                    continue;
                }
                tokio::time::sleep(Duration::from_secs(1)).await;
                let now = now_ms();
                let (fin, snap) = {
                    let mut g = sh.engine.lock().unwrap();
                    let e = g.as_mut().unwrap();
                    let fin = e.tick(now);
                    (fin, snapshot(e, now))
                };
                publish(&ctx, &snap);
                if let Some(f) = fin {
                    on_finished(&ctx, f);
                }
            }
        });
        Ok(())
    }

    async fn command(&self, name: &str, args: Value) -> anyhow::Result<Value> {
        let sh = &self.shared;
        let now = now_ms();
        let snap = {
            let mut g = sh.engine.lock().unwrap();
            let e = g.as_mut().ok_or_else(|| anyhow::anyhow!("timer not started"))?;
            match name {
                "state" => {}
                "start" => e.start(now),
                "pause" => e.pause(now),
                "toggle" => {
                    if e.is_running() { e.pause(now) } else { e.start(now) }
                }
                "reset" => e.reset(),
                "skip" => e.skip(),
                "set_mode" => {
                    let mode = match args["mode"].as_str() {
                        Some("pomodoro") => Mode::Pomodoro,
                        Some("countdown") => Mode::Countdown,
                        Some("stopwatch") => Mode::Stopwatch,
                        other => anyhow::bail!("invalid mode: {other:?}"),
                    };
                    e.set_mode(mode, args["minutes"].as_u64().map(|m| m as u32));
                }
                _ => anyhow::bail!("unknown command: {name}"),
            }
            snapshot(e, now)
        };
        if name != "state" {
            if let Some(ctx) = sh.ctx.lock().unwrap().as_ref() {
                publish(ctx, &snap);
            }
            sh.wake.notify_one();
        }
        Ok(snap)
    }
}
