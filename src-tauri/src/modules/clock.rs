//! Sample module: time/date as an ambient activity. Exercises the whole module flow.

use super::{Module, ModuleCtx, activity::{ActivityInput, Priority}};
use async_trait::async_trait;
use serde_json::json;
use std::time::Duration;

pub struct Clock;

fn now_parts() -> (String, String) {
    let n = chrono::Local::now();
    (n.format("%H:%M").to_string(), n.format("%a %d/%m").to_string())
}

#[async_trait]
impl Module for Clock {
    fn id(&self) -> &'static str {
        "clock"
    }
    fn label(&self) -> &'static str {
        "Đồng hồ"
    }
    fn default_enabled(&self) -> bool {
        false
    }

    async fn start(&self, ctx: ModuleCtx) -> anyhow::Result<()> {
        let c = ctx.clone();
        ctx.spawn(async move {
            loop {
                let (time, date) = now_parts();
                c.emit(json!({ "time": time, "date": date }));
                c.push_activity(ActivityInput {
                    key: "clock".into(),
                    priority: Priority::Ambient,
                    ttl_ms: None,
                    peek: false,
                    compact: json!({ "time": time }),
                });
                tokio::time::sleep(Duration::from_secs(10)).await;
            }
        });
        Ok(())
    }

    async fn command(&self, name: &str, _args: serde_json::Value) -> anyhow::Result<serde_json::Value> {
        match name {
            "now" => {
                let (time, date) = now_parts();
                Ok(json!({ "time": time, "date": date }))
            }
            _ => anyhow::bail!("unknown command: {name}"),
        }
    }
}
