//! Module `system`: battery live activity + CPU/RAM/network/disk stats.
//! Two cadences: fast (2s, only while the System tab is visible) and slow (5s, battery only).

mod battery;
mod stats;

use super::{Module, ModuleCtx, activity::{ActivityInput, Priority}};
use async_trait::async_trait;
use battery::{BatterySnap, Event, Level};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::Notify;

const FAST: Duration = Duration::from_secs(2);
const SLOW: Duration = Duration::from_secs(5);

pub struct System;

/// Shared between the poll loop and `command`. Module is a unit struct, so state lives here.
struct Shared {
    visible: AtomicBool,
    wake: Notify,
    last: Mutex<Option<stats::Stats>>,
}

static SHARED: std::sync::OnceLock<Arc<Shared>> = std::sync::OnceLock::new();

fn shared() -> &'static Arc<Shared> {
    SHARED.get_or_init(|| Arc::new(Shared { visible: AtomicBool::new(false), wake: Notify::new(), last: Mutex::new(None) }))
}

fn activity(key: &str, priority: Priority, ttl_ms: Option<u64>, peek: bool, compact: Value) -> ActivityInput {
    ActivityInput { key: key.into(), priority, ttl_ms, peek, compact }
}

fn apply_events(ctx: &ModuleCtx, events: &[Event], cur: &BatterySnap) {
    let p = cur.percent;
    for e in events {
        match e {
            Event::PluggedIn => {
                ctx.clear_activity("battery-low");
                ctx.push_activity(activity("battery", Priority::High, Some(4000), true, json!({ "kind": "charging", "percent": p })));
            }
            Event::Unplugged => {
                ctx.push_activity(activity("battery", Priority::Normal, Some(3000), true, json!({ "kind": "unplugged", "percent": p })));
            }
            Event::Low => {
                ctx.push_activity(activity("battery-low", Priority::High, None, true, json!({ "kind": "low", "percent": p })));
            }
            Event::Critical => {
                ctx.push_activity(activity("battery-low", Priority::Critical, None, true, json!({ "kind": "critical", "percent": p })));
            }
        }
    }
    // Keep the low-battery activity's percent fresh; drop it once recovered.
    if cur.plugged || battery::level(p) == Level::Ok {
        ctx.clear_activity("battery-low");
    }
}

#[async_trait]
impl Module for System {
    fn id(&self) -> &'static str {
        "system"
    }
    fn label(&self) -> &'static str {
        "Hệ thống"
    }

    async fn start(&self, ctx: ModuleCtx) -> anyhow::Result<()> {
        let sh = shared().clone();
        sh.visible.store(false, Ordering::Relaxed);
        let c = ctx.clone();
        ctx.spawn(async move {
            let mut sampler: Option<stats::Sampler> = None;
            let mut prev: Option<BatterySnap> = None;
            loop {
                let visible = sh.visible.load(Ordering::Relaxed);
                let bat = tokio::task::spawn_blocking(battery::read).await.ok().flatten();
                if let Some(cur) = &bat {
                    apply_events(&c, &battery::detect(prev.as_ref(), cur), cur);
                }
                prev = bat;
                if visible {
                    let Some(mut s) = sampler.take().or_else(|| stats::Sampler::new().ok()) else {
                        tokio::time::sleep(FAST).await;
                        continue;
                    };
                    let (s, st) = tokio::task::spawn_blocking(move || {
                        let st = s.sample();
                        (s, st)
                    })
                    .await
                    .expect("sample task");
                    sampler = Some(s);
                    *sh.last.lock().unwrap() = Some(st.clone());
                    c.emit(json!({ "stats": st, "battery": prev }));
                } else {
                    sampler = None; // drop so net deltas restart fresh when reopened
                }
                let wait = if visible { FAST } else { SLOW };
                tokio::select! {
                    _ = tokio::time::sleep(wait) => {}
                    _ = sh.wake.notified() => {}
                }
            }
        });
        Ok(())
    }

    async fn command(&self, name: &str, args: Value) -> anyhow::Result<Value> {
        let sh = shared();
        match name {
            "visibility" => {
                let v = args.get("visible").and_then(Value::as_bool).unwrap_or(false);
                sh.visible.store(v, Ordering::Relaxed);
                sh.wake.notify_one();
                Ok(Value::Null)
            }
            "snapshot" => Ok(json!({
                "stats": *sh.last.lock().unwrap(),
                "battery": tokio::task::spawn_blocking(battery::read).await?,
            })),
            _ => anyhow::bail!("unknown command: {name}"),
        }
    }
}
